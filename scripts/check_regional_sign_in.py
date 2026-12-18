#!/usr/bin/env python3
"""Read-only deployment check, run separately from Russian and international networks."""

import argparse
import json
import os
from html.parser import HTMLParser
from http.client import HTTPException
from urllib.error import HTTPError, URLError
from urllib.request import HTTPRedirectHandler, build_opener

import markets


ORIGINS = {
    "production": {
        "ru": ("https://account.omoba.ru", "https://omoba.ru"),
        "global": ("https://account.omoba.io", "https://app.omoba.io"),
    },
    "dev": {
        "ru": ("https://account.dev.omoba.ru", "https://dev.omoba.ru"),
        "global": ("https://account.dev.omoba.io", "https://app.dev.omoba.io"),
    },
}


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def get_json(opener, url):
    with opener.open(url, timeout=8) as response:
        raw = response.read(4097)
        if len(raw) > 4096:
            raise ValueError("response was too large")
        value = json.loads(raw)
        if not isinstance(value, dict):
            raise ValueError("expected a JSON object")
        return value, response.headers


def oauth_start(opener, portal, provider, allowed):
    query = "returnTo=%2Fme&method=vkid" if provider == "vk" else "returnTo=%2Fme"
    url = f"{portal}/api/auth/{provider}/start?{query}"
    try:
        with opener.open(url, timeout=8) as response:
            raise ValueError(f"expected an OAuth start response, got HTTP {response.status}")
    except HTTPError as response:
        with response:
            # This read-only probe must never accept terms for a player.
            # Provider redirects and PKCE are tested in the portal browser suite.
            if response.code == 428 and json.loads(response.read(4096)).get("code") == "terms_required":
                return
            if not allowed and response.code == 404:
                return
            raise ValueError(f"expected a terms gate before OAuth, received {response.code}") from None


class LegalPage(HTMLParser):
    def __init__(self):
        super().__init__()
        self.document = None
        self.unfinished = False

    def handle_starttag(self, tag, raw_attrs):
        attrs = dict(raw_attrs)
        if tag == "article" and "data-legal-document" in attrs:
            self.document = attrs
        if "data-legal-placeholder" in attrs or "data-legal-draft" in attrs:
            self.unfinished = True


def legal_page(opener, portal, name):
    with opener.open(f"{portal}/{name}", timeout=8) as response:
        raw = response.read(524289)
    if len(raw) > 524288:
        raise ValueError("legal page was too large")
    page = LegalPage()
    page.feed(raw.decode("utf-8"))
    document = page.document or {}
    if (document.get("data-legal-document") != name or document.get("data-legal-status") != "final"
            or not document.get("data-legal-version") or page.unfinished):
        raise ValueError("published document missing or unfinished")
    return document["data-legal-version"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--contour", default="production", choices=ORIGINS)
    parser.add_argument("--network-region", required=True, choices=("ru", "global"))
    parser.add_argument("--market", choices=("ru", "global"), help="check only this deployment")
    parser.add_argument("--client-config", action="store_true",
                        help="verify the unified production client's release settings and discovery service")
    args = parser.parse_args()
    client = {}
    if args.client_config:
        if args.contour != "production":
            parser.error("--client-config is for production builds")
        try:
            client = markets.registration_defaults(dict(os.environ), "global", False)
        except ValueError as error:
            parser.error(str(error))
        if not client.get("OMOBA_REGION_DISCOVERY_ORIGIN") or not client.get("OMOBA_GLOBAL_LEGAL_VERSION"):
            parser.error("set OMOBA_RELEASE_DISCOVERY_ORIGIN and OMOBA_RELEASE_GLOBAL_LEGAL_VERSION as for packaging")
    origins = ORIGINS[args.contour]
    methods = {"ru": {"vk", "email"}, "global": {"google", "email"} if args.network_region == "global" else set()}
    opener = build_opener(NoRedirect())
    all_ok = True

    def probe(label, action):
        nonlocal all_ok
        try:
            result = action()
            print(f"PASS {label}")
            return result
        except HTTPError as error:
            print(f"FAIL {label} (HTTP {error.code})")
            all_ok = False
        except (HTTPException, URLError, OSError, ValueError) as error:
            print(f"FAIL {label} ({type(error).__name__})")
            all_ok = False

    def check(url, validate):
        def verify():
            value, headers = get_json(opener, url)
            if not validate(value, headers):
                raise ValueError("unexpected response fields or regional configuration")
        probe(url, verify)

    if args.client_config:
        check(client["OMOBA_REGION_DISCOVERY_ORIGIN"] + "/v1/auth/region",
              lambda body, _: body.get("region") == args.network_region)

    for region, (api, portal) in origins.items():
        if args.market and args.market != region:
            continue
        check(api + "/v1/auth/region",
              lambda body, headers: body.get("region") == args.network_region
              and headers.get("X-Omoba-Account-Region") == region)
        check(api + "/health/ready", lambda body, headers: body.get("status") == "ready" and headers.get("X-Omoba-Account-Region") == region)

        versions = {}

        def lists_methods(body, source):
            if args.contour == "production":
                version = body.get("registration_version")
                if not isinstance(version, str) or not version:
                    return False
                versions[source] = version
            offered = body.get("methods")
            return (body.get("account_region") == region and isinstance(offered, list)
                    and all(isinstance(method, str) for method in offered) and set(offered) == methods[region]
                    and body.get("email_password", False) is (region == "ru"))

        def lists_portal_methods(body, _):
            expected_hint = "ru" if region == "global" and args.network_region == "ru" else None
            return lists_methods(body, "portal") and body.get("suggested_region") == expected_hint

        check(api + "/v1/auth/methods",
              lambda body, headers: headers.get("X-Omoba-Account-Region") == region
              and lists_methods(body, "api"))
        check(portal + "/api/auth/methods", lists_portal_methods)
        provider = "vk" if region == "ru" else "google"
        probe(f"{portal}/api/auth/{provider}/start",
              lambda: oauth_start(opener, portal, provider, provider in methods[region]))
        if args.contour == "production":
            privacy = probe(f"{portal}/privacy", lambda: legal_page(opener, portal, "privacy"))
            terms = probe(f"{portal}/terms", lambda: legal_page(opener, portal, "terms"))
            versions.update(privacy=privacy, terms=terms)
            if args.client_config:
                versions["client"] = (markets.market("ru").legal.version if region == "ru"
                                      else client["OMOBA_GLOBAL_LEGAL_VERSION"])
            if not terms or any(version != terms for version in versions.values()):
                print(f"FAIL {portal} (missing or inconsistent registration editions)")
                all_ok = False
    return 0 if all_ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
