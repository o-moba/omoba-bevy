//! Anonymous account-region suggestion. Only an overwriting, loopback ingress
//! may supply the client IP. The reply never contains the address or a credential.
use axum::{
    Router,
    extract::ConnectInfo,
    http::{HeaderMap, StatusCode},
    routing::get,
};
use maxminddb::{Reader, path};
use shared::region::RegionId;
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
};

#[derive(Clone, Default)]
pub struct RegionDiscovery {
    reader: Option<Arc<Reader<Vec<u8>>>>,
    countries: Arc<Vec<String>>,
}

fn countries(value: &str) -> Result<Vec<String>, String> {
    let mut list = Vec::new();
    if value.is_empty() {
        return Ok(list);
    }
    for country in value.split(',').map(str::trim) {
        if region_for_country(country) != Some(RegionId::Global) || country == "CN" {
            return Err(
                "Invalid OMOBA_AUTH_GLOBAL_COUNTRIES: expected supported non-RU country codes"
                    .into(),
            );
        }
        list.push(country.to_owned());
    }
    Ok(list)
}

impl RegionDiscovery {
    pub fn from_env() -> Result<Self, String> {
        let Some(file) = std::env::var_os("OMOBA_AUTH_GEOIP_DB").filter(|p| !p.is_empty()) else {
            return Ok(Self::default());
        };
        let db = Reader::open_readfile(file)
            .map_err(|_| "Cannot open the OMOBA_AUTH_GEOIP_DB country database")?;
        if !matches!(
            db.metadata().database_type.as_str(),
            "GeoIP2-Country" | "GeoLite2-Country" | "DBIP-Country-Lite"
        ) {
            return Err(
                "OMOBA_AUTH_GEOIP_DB must contain a GeoIP2 Country, GeoLite2 Country, or DB-IP Country Lite database"
                    .into(),
            );
        }
        Ok(Self {
            reader: Some(Arc::new(db)),
            countries: Arc::new(countries(
                &std::env::var("OMOBA_AUTH_GLOBAL_COUNTRIES").unwrap_or_default(),
            )?),
        })
    }

    pub fn configured(&self) -> bool {
        self.reader.is_some()
    }

    pub(crate) fn lookup(&self, ip: IpAddr) -> Option<RegionId> {
        let lookup = self.reader.as_ref()?.lookup(ip.to_canonical()).ok()?;
        let country = lookup
            .decode_path::<&str>(&path!["country", "iso_code"])
            .ok()??;
        region_for_country(country)
            .filter(|r| *r == RegionId::Ru || self.countries.iter().any(|c| c == country))
    }

    pub(crate) fn routes(self, trust_loopback_proxy: bool) -> Router<crate::App> {
        Router::new().route(
            "/v1/auth/region",
            get(move |ConnectInfo(peer): ConnectInfo<SocketAddr>, headers: HeaderMap| {
                let region = request_ip(trust_loopback_proxy, peer, &headers)
                    .and_then(|ip| self.lookup(ip));
                async move { crate::reply(StatusCode::OK, serde_json::json!({"region":region})) }
            }),
        )
    }
}

pub(crate) fn restricts_new_sign_in(
    path: &str,
    geo: impl FnOnce() -> Option<RegionId>,
    configured: bool,
    market: shared::market::Market,
) -> bool {
    configured
        && market == shared::market::Market::Global
        && matches!(
            path,
            "auth/methods"
                | "auth/devices/email/send"
                | "auth/devices/email/verify"
                | "auth/social/google"
                | "auth/social/email/send"
                | "auth/social/email/verify"
                | "auth/social/register"
        )
        && geo() != Some(RegionId::Global)
}

pub(crate) fn request_ip(
    trust_loopback_proxy: bool,
    peer: SocketAddr,
    headers: &HeaderMap,
) -> Option<IpAddr> {
    if !trust_loopback_proxy || !peer.ip().is_loopback() {
        return Some(peer.ip());
    }
    let mut supplied = headers.get_all("x-real-ip").iter();
    let ip = supplied.next()?.to_str().ok()?.parse().ok()?;
    supplied.next().is_none().then_some(ip)
}

fn region_for_country(country: &str) -> Option<RegionId> {
    match country {
        "RU" => Some(RegionId::Ru),
        "XX" | "ZZ" => None,
        _ if country.len() == 2 && country.bytes().all(|c| c.is_ascii_uppercase()) => {
            Some(RegionId::Global)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn international_list_is_explicit() {
        assert_eq!(countries("DE, FR,US").unwrap(), ["DE", "FR", "US"]);
        assert!(countries("").unwrap().is_empty());
        for v in ["RU", "XX", "CN", "*", "DE,", "de"] {
            assert!(countries(v).is_err());
        }
    }

    #[test]
    fn region_is_suggested_only_for_a_known_country() {
        assert_eq!(region_for_country("RU"), Some(RegionId::Ru));
        for country in ["DE", "US", "CN"] {
            assert_eq!(region_for_country(country), Some(RegionId::Global));
        }
        for missing in ["XX", "ZZ", "", "ru", "RU,DE"] {
            assert_eq!(region_for_country(missing), None);
        }
    }

    #[test]
    fn international_enrollment_requires_a_non_russian_ip_when_geo_is_configured() {
        use shared::market::Market::{Global, Ru};
        for path in [
            "auth/methods",
            "auth/social/google",
            "auth/social/email/send",
            "auth/social/email/verify",
            "auth/social/register",
        ] {
            assert!(restricts_new_sign_in(
                path,
                || Some(RegionId::Ru),
                true,
                Global
            ));
            assert!(restricts_new_sign_in(path, || None, true, Global));
            assert!(!restricts_new_sign_in(
                path,
                || Some(RegionId::Global),
                true,
                Global
            ));
            assert!(!restricts_new_sign_in(
                path,
                || Some(RegionId::Global),
                true,
                Ru
            ));
            assert!(!restricts_new_sign_in(path, || None, false, Global));
        }
        assert!(!restricts_new_sign_in(
            "me",
            || Some(RegionId::Ru),
            true,
            Global
        ));
    }

    #[test]
    fn forwarded_ip_requires_a_trusted_loopback_peer_and_one_valid_value() {
        let local: SocketAddr = "127.0.0.1:1234".parse().unwrap();
        let remote: SocketAddr = "192.0.2.1:1234".parse().unwrap();
        let reported: IpAddr = "198.51.100.1".parse().unwrap();
        let mut headers = HeaderMap::new();
        headers.append("x-real-ip", "198.51.100.1".parse().unwrap());
        assert_eq!(request_ip(true, local, &headers), Some(reported));
        assert_eq!(request_ip(false, local, &headers), Some(local.ip()));
        assert_eq!(request_ip(true, remote, &headers), Some(remote.ip()));
        headers.append("x-real-ip", "203.0.113.1".parse().unwrap());
        assert_eq!(request_ip(true, local, &headers), None);
        headers.insert("x-real-ip", "198.51.100.1, 203.0.113.1".parse().unwrap());
        assert_eq!(request_ip(true, local, &headers), None);
    }
}
