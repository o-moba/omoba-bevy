//! Bounded native account enrollment transport. HTTPS policy matches web pairing.
use crate::web_account::WebAccountApi;
use shared::device_account::{
    AccountProtection, DeviceAction, DeviceEnrollmentStatus, SignedDeviceEnrollment,
    SignedNativeRecoveryRequest, SignedSocialLink,
};
use shared::region::{SignInMethod, SignInOptions};

pub struct DeviceAccountApi {
    inner: WebAccountApi,
}
impl DeviceAccountApi {
    pub fn from_env() -> Result<Self, String> {
        Ok(Self {
            inner: WebAccountApi::from_env()?,
        })
    }
    pub fn origin(&self) -> &str {
        &self.inner.origin
    }
    pub fn sign_in_methods(&self) -> Result<Vec<SignInMethod>, String> {
        let region = shared::region::active()
            .ok_or("No account region selected.")?
            .id;
        // The portal checks the Account API and its own provider configuration.
        let body = self.inner.portal_bytes("api/auth/methods", 1024)?;
        let mut methods = methods_in_region(&body, region)?;
        // A saved Global account is not evidence of the device's current location.
        if methods.contains(&SignInMethod::Google) {
            let current = self.inner.get_bytes("v1/auth/region", 256).ok();
            restrict_google(&mut methods, region, current.as_deref());
        }
        Ok(methods)
    }
    pub fn send(&self, proof: &SignedDeviceEnrollment) -> Result<DeviceEnrollmentStatus, String> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "Invalid system clock.")?
            .as_secs();
        proof
            .enrollment
            .validate(self.origin(), &proof.enrollment.public_key, now)
            .map_err(str::to_owned)?;
        let path = match proof.action {
            DeviceAction::Create => "v1/auth/devices/create",
            DeviceAction::Status => "v1/auth/devices/status",
            DeviceAction::Recover => "v1/auth/devices/recover",
            DeviceAction::Complete => "v1/auth/devices/complete",
        };
        let reply: DeviceEnrollmentStatus = self.inner.request(
            path,
            serde_json::to_value(proof).map_err(|_| "Invalid device request.")?,
        )?;
        self.inner.validate_account_region(reply.account_region)?;
        Ok(reply)
    }
    /// Only the status proof for this enrollment is used. No portal session
    /// token or provider credentials are issued to a native game device.
    pub fn email(
        &self,
        proof: &SignedDeviceEnrollment,
        nonce: &str,
        intent: &str,
        terms: &str,
        input: &str,
        verify: bool,
    ) -> Result<DeviceEnrollmentStatus, String> {
        let region = shared::region::active()
            .ok_or("Missing account region.")?
            .id;
        let (path, key) = if verify {
            ("v1/auth/devices/email/verify", "code")
        } else {
            ("v1/auth/devices/email/send", "email")
        };
        let reply: DeviceEnrollmentStatus = self.inner.request(
            path,
            serde_json::json!({
                "proof":proof,"nonce":nonce,"intent":intent,"terms":terms,(key):input
            }),
        )?;
        if reply.account_region != Some(region)
            || !matches!(
                (verify, reply.state.as_str()),
                (false, "sent") | (true, "approved" | "social_pending")
            )
        {
            return Err("Unexpected email confirmation.".into());
        }
        Ok(reply)
    }

    /// Link the website sign-in waiting on an enrollment to this game's profile.
    pub fn link_social(&self, proof: &SignedSocialLink) -> Result<DeviceEnrollmentStatus, String> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "Invalid system clock.")?
            .as_secs();
        proof
            .link
            .validate(self.origin(), now)
            .map_err(str::to_owned)?;
        let reply: DeviceEnrollmentStatus = self.inner.request(
            "v1/auth/social/link",
            serde_json::to_value(proof).map_err(|_| "Invalid sign-in link.")?,
        )?;
        self.inner.validate_account_region(reply.account_region)?;
        Ok(reply)
    }
    /// This game's account protection, or a new set of recovery codes (LR-18),
    /// signed by its active key.
    pub fn recovery(
        &self,
        proof: &SignedNativeRecoveryRequest,
    ) -> Result<AccountProtection, String> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "Invalid system clock.")?
            .as_secs();
        proof
            .request
            .validate(self.origin(), &proof.request.public_key, now)
            .map_err(str::to_owned)?;
        self.inner.request(
            "v1/auth/devices/recovery-codes",
            serde_json::to_value(proof).map_err(|_| "Invalid account request.")?,
        )
    }
    /// The portal page that signs the player in for an enrollment code (`/connect`).
    pub fn sign_in_url(&self, code: &str) -> Result<String, String> {
        sign_in_url(self.origin(), code)
    }
    /// Open the agreement and VK sign-in for this device enrollment.
    pub fn vk_sign_in_url(&self, code: &str) -> Result<String, String> {
        provider_sign_in_url(self.origin(), code, SignInMethod::Vk)
    }
}

fn restrict_google(
    methods: &mut Vec<SignInMethod>,
    region: shared::region::RegionId,
    reply: Option<&[u8]>,
) {
    use shared::region::RegionId;
    #[derive(serde::Deserialize)]
    struct Location {
        region: Option<RegionId>,
    }
    let location = reply
        .and_then(|data| serde_json::from_slice::<Location>(data).ok())
        .and_then(|r| r.region);
    if region != RegionId::Global || location != Some(RegionId::Global) {
        methods.retain(|method| *method != SignInMethod::Google);
    }
}

fn methods_in_region(
    body: &[u8],
    region: shared::region::RegionId,
) -> Result<Vec<SignInMethod>, String> {
    let options: SignInOptions =
        serde_json::from_slice(body).map_err(|_| "Invalid account sign-in options.")?;
    let expected = match region {
        shared::region::RegionId::Ru => shared::market::Market::Ru.legal().version,
        shared::region::RegionId::Global => {
            option_env!("OMOBA_GLOBAL_LEGAL_VERSION").filter(|v| !v.is_empty())
        }
    };
    let envelope: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| "Invalid account sign-in options.")?;
    if options.account_region != Some(region)
        || expected.is_none()
        || envelope["registration_version"].as_str() != expected
    {
        return Ok(Vec::new());
    }
    Ok(options
        .methods
        .into_iter()
        .filter(|method| method.allowed_in(region))
        .collect())
}

pub fn provider_sign_in_url(
    origin: &str,
    code: &str,
    method: SignInMethod,
) -> Result<String, String> {
    // A fresh system browser has no acceptance cookie. Start on the
    // regional portal, which asks for agreement before starting OAuth.
    let ru = shared::region::RegionId::Ru;
    if origin == ru.profile().portal && !method.allowed_in(ru) {
        return Err("Unsupported sign-in method for the Russian portal.".into());
    }
    let url = sign_in_url(origin, code)?;
    Ok(format!("{url}&method={}", method.key()))
}

/// `{portal}/connect?code=CODE` for an eight-character enrollment code.
pub fn sign_in_url(origin: &str, code: &str) -> Result<String, String> {
    if shared::region::rustore_build() && origin != shared::region::RegionId::Ru.profile().portal {
        return Err("RuStore requires the Russian portal.".into());
    }
    Ok(format!("{origin}{}", connection_path(code)?))
}

fn connection_path(code: &str) -> Result<String, String> {
    if code.len() != 8
        || !code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return Err("Invalid device code.".into());
    }
    Ok(format!("/connect?code={code}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn google_needs_both_a_global_profile_and_an_explicit_current_global_location() {
        use super::{
            SignInMethod::{Email, Google},
            restrict_google,
        };
        use shared::region::RegionId::{Global, Ru};
        let international: &[u8] = br#"{"region":"global"}"#;
        for (region, reply, allowed) in [
            (Ru, Some(international), false),
            (Global, Some(international), true),
            (Global, Some(br#"{"region":"ru"}"#.as_slice()), false),
            (Global, Some(br#"{"region":null}"#.as_slice()), false),
            (Global, Some(b"broken".as_slice()), false),
            (Global, None, false),
        ] {
            let mut methods = vec![Google, Email];
            restrict_google(&mut methods, region, reply);
            assert_eq!(methods.contains(&Google), allowed);
            assert!(methods.contains(&Email));
        }
    }

    #[test]
    fn the_native_picker_only_offers_methods_from_its_regional_portal() {
        use super::{SignInMethod, methods_in_region};
        use shared::region::RegionId;
        let portal = br#"{"account_region":"ru","registration_version":"1","methods":["vk","email","google"]}"#;
        for old in [
            br#"{"account_region":"ru","methods":["email"]}"#.as_slice(),
            br#"{"account_region":"ru","registration_version":"0","methods":["email"]}"#.as_slice(),
        ] {
            assert!(methods_in_region(old, RegionId::Ru).unwrap().is_empty());
        }
        assert_eq!(
            methods_in_region(portal, RegionId::Ru).unwrap(),
            [SignInMethod::Vk, SignInMethod::Email]
        );
        assert!(
            methods_in_region(portal, RegionId::Global)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn global_email_and_google_require_a_matching_compiled_edition() {
        use super::{SignInMethod, methods_in_region};
        use shared::region::RegionId;
        let edition = option_env!("OMOBA_GLOBAL_LEGAL_VERSION").filter(|v| !v.is_empty());
        let supported = |version| {
            let body = serde_json::json!({
                "account_region": "global", "registration_version": version,
                "methods": ["google", "email", "vk"]
            });
            methods_in_region(body.to_string().as_bytes(), RegionId::Global).unwrap()
        };
        assert!(supported(None).is_empty());
        assert!(supported(Some("")).is_empty());
        if let Some(version) = edition {
            assert_eq!(
                supported(Some(version)),
                [SignInMethod::Google, SignInMethod::Email]
            );
        } else {
            assert!(supported(Some("1")).is_empty());
        }
    }

    #[test]
    fn russian_portal_rejects_google_even_for_an_explicit_provider_request() {
        use super::{SignInMethod, provider_sign_in_url};
        let origin = shared::region::RegionId::Ru.profile().portal;
        assert!(provider_sign_in_url(origin, "ABCD2345", SignInMethod::Google).is_err());
        for method in [SignInMethod::Email, SignInMethod::Vk] {
            assert!(provider_sign_in_url(origin, "ABCD2345", method).is_ok());
        }
    }

    #[test]
    fn new_providers_keep_the_enrollment_and_use_the_configured_portal() {
        use super::{SignInMethod, provider_sign_in_url};
        let origin = "https://app.omoba.io";
        assert_eq!(
            provider_sign_in_url(origin, "ABCD2345", SignInMethod::Google).unwrap(),
            "https://app.omoba.io/connect?code=ABCD2345&method=google"
        );
        assert_eq!(
            provider_sign_in_url(origin, "ABCD2345", SignInMethod::Email).unwrap(),
            "https://app.omoba.io/connect?code=ABCD2345&method=email"
        );
        assert!(provider_sign_in_url(origin, "ABCD&123", SignInMethod::Email).is_err());
    }
    #[test]
    fn vk_redirect_returns_to_the_same_enrollment() {
        let api = super::DeviceAccountApi {
            inner: super::WebAccountApi::new(
                "http://127.0.0.1:8000",
                "http://127.0.0.1:3000",
                true,
            )
            .unwrap(),
        };
        assert_eq!(
            api.vk_sign_in_url("ABCD2345").unwrap(),
            "http://127.0.0.1:3000/connect?code=ABCD2345&method=vk"
        );
        assert!(api.vk_sign_in_url("ABCD&123").is_err());
    }
    #[test]
    fn sign_in_urls_carry_only_a_well_formed_code() {
        assert_eq!(
            super::sign_in_url("https://omoba.ru", "ABCD2345").unwrap(),
            "https://omoba.ru/connect?code=ABCD2345"
        );
        for bad in ["abcd2345", "ABCD234", "ABCD23456", "ABCD&x=1", "ABCD 234"] {
            assert!(
                super::sign_in_url("https://omoba.ru", bad).is_err(),
                "{bad}"
            );
        }
    }
}
