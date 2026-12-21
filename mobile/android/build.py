#!/usr/bin/env python3
"""Build the existing Bevy NativeActivity client without Gradle or cargo-apk.

Requires Python 3.9+, Rust Android std, JDK17+, Android SDK35/build-tools35,
NDK r27+ and (on Apple Silicon) Rosetta for Google's macOS x86_64 SDK binaries.
Toolchains are supplied by the caller: this script never installs or upgrades them.

`--contour dev` builds the separate OMOBA Dev app (scripts/contours.py): package
space.ekza.omoba.dev, label "OMOBA Dev", the DEV-ribbon launcher icons in res-dev/
and the dev lobby, registry, closed passport and settings folder compiled in, so it
installs beside the production app (space.ekza.omoba.beta) on one phone.

`--market ru` builds a market's own app (scripts/markets.py): space.ekza.omoba.ru,
label "OMOBA", the market's lobby, Account API and portal and `OMOBA_MARKET` compiled
in. With `--contour dev` the market's features go into the OMOBA Dev app.
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import shlex
import subprocess
import sys
import re
import zipfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from contours import ACCOUNT_API_ENV, CONTOURS, MOBILE, PORTAL_ORIGIN_ENV, SERVER_DEFAULT_ENV, compile_defaults
from markets import MARKET_ENV, MARKETS, market as market_preset, registration_defaults
from package_licenses import add_legal_notices_to_zip, collect_legal_notices

PRODUCTION_PACKAGE = 'package="space.ekza.omoba.beta"'
PRODUCTION_LABEL = 'android:label="Omoba Beta"'

TARGET = "aarch64-linux-android"
API = 26

# ABI name -> (Rust target triple, NDK clang triple). armeabi-v7a and x86_64
# are optional extra slices for --universal. Check ro.product.cpu.abilist:
# a 64-bit processor can still run a 32-bit Android userspace.
ABIS = {
    "arm64-v8a": ("aarch64-linux-android", "aarch64-linux-android"),
    "armeabi-v7a": ("armv7-linux-androideabi", "armv7a-linux-androideabi"),
    "x86_64": ("x86_64-linux-android", "x86_64-linux-android"),
}
DEFAULT_ABI = "arm64-v8a"


def identity_for(contour: str = "prod", market: str = "global") -> tuple[str, str]:
    """(package, label) of one app: the contour's, or a market's own production app."""
    preset = market_preset(market)
    if contour == "prod" and preset.android:
        return preset.android["bundle_id"], preset.android["display_name"]
    return MOBILE[contour].bundle_id, MOBILE[contour].display_name


def manifest_for(template: str, version: str, version_code: int, contour: str = "prod",
                 market: str = "global", channel: str = "direct") -> str:
    """The manifest of one app: the version, and the contour's (or market's) package and label."""
    package, label = identity_for(contour, distribution_market(contour, None, market, channel))
    if channel == "rustore":
        if template.count("</application>") != 1:
            raise RuntimeError("Cannot mark the RuStore application in AndroidManifest.xml")
        template = template.replace("</application>",
                                    '<meta-data android:name="space.ekza.omoba.channel" android:value="rustore" />\n    </application>')
    for needle in ("__VERSION__", 'android:versionCode="1"', PRODUCTION_PACKAGE, PRODUCTION_LABEL):
        if needle not in template:
            raise RuntimeError(f"AndroidManifest.xml no longer contains {needle}")
    return (template.replace("__VERSION__", version)
            .replace('android:versionCode="1"', f'android:versionCode="{version_code}"')
            .replace(PRODUCTION_PACKAGE, f'package="{package}"')
            .replace(PRODUCTION_LABEL, f'android:label="{label}"'))


def resource_dir(contour: str = "prod") -> Path:
    """The launcher-icon resources of one app (res/ or the DEV-ribbon res-dev/)."""
    return Path(__file__).with_name(MOBILE[contour].android_res)


def apk_name(version: str, abi_tag: str, contour: str = "prod", market: str = "global",
             channel: str = "direct") -> str:
    """The signed APK; a dev or market APK never overwrites a production one in --output."""
    label = version + market_preset(market).label + ("-dev" if contour == "dev" else "")
    distribution = "-rustore" if channel == "rustore" else ""
    return f"omoba-{label}{distribution}-android-{abi_tag}-debug.apk"


def distribution_market(contour: str, server: str | None, market: str | None, channel: str) -> str:
    if channel != "rustore":
        return market or "global"
    if contour != "prod" or server is not None or market not in (None, "ru"):
        raise ValueError("RuStore requires the production Russian market and its standard lobby")
    return "ru"


def contour_env(env: dict, contour: str, server: str | None, market: str = "global",
                channel: str = "direct") -> dict:
    """Cargo's environment: no compile-time default from the shell, then the
    contour's (production: only --server; dev: its lobby, registry, passport, folder)
    and the market's (OMOBA_MARKET; production: its lobby, Account API and portal).
    Feature overrides (OMOBA_FEATURE_*) come only from scripts/release.py."""
    market = distribution_market(contour, server, market, channel)
    preset = market_preset(market)
    env.pop("OMOBA_CHANNEL", None)
    if channel == "rustore":
        env["OMOBA_CHANNEL"] = channel
    if env.get(MARKET_ENV, "") not in ("", market if market != "global" else ""):
        raise RuntimeError(f"{MARKET_ENV}={env[MARKET_ENV]} does not match --market {market}")
    if contour == "dev" or channel == "rustore":
        for key in [key for key in env if key.startswith("OMOBA_DEFAULT_") or key == "EKZA_DEV_HTTP_HOST"]:
            del env[key]
    else:
        # The production app never takes a contour's settings folder from the shell
        # (scripts/release.py already hands it a scrubbed environment).
        env.pop("OMOBA_DEFAULT_CONFIG_DIR_SUFFIX", None)
    env.update(compile_defaults(contour, server, market))
    if market != "global":
        env[MARKET_ENV] = market
        if contour == "prod":
            env[SERVER_DEFAULT_ENV] = server or preset.lobby
            env.setdefault(ACCOUNT_API_ENV, preset.account_api)
            env.setdefault(PORTAL_ORIGIN_ENV, preset.portal)
            if channel == "rustore":
                env[ACCOUNT_API_ENV] = preset.account_api
                env[PORTAL_ORIGIN_ENV] = preset.portal
                env["OMOBA_FEATURE_SUPPORTER"] = "off"
                env["OMOBA_FEATURE_VK_SIGN_IN"] = "on"
                env["OMOBA_FEATURE_EKZA"] = "off"
    return registration_defaults(env, market, contour == "dev")


def run(command, *, env=None):
    print("+ " + " ".join(map(str, command)), flush=True)
    subprocess.run([str(item) for item in command], check=True, cwd=ROOT, env=env)


def build_activity(out: Path, javac: str, d8: Path, android_jar: Path) -> Path:
    """Compile the native activity's document-picker bridge with the existing Android tools."""
    source = Path(__file__).parent / "src/space/ekza/omoba/OmobaActivity.java"
    classes = out / "activity-classes"
    dex = out / "activity-dex"
    classes.mkdir(exist_ok=True)
    dex.mkdir(exist_ok=True)
    run([javac, "--release", "8", "-classpath", android_jar, "-d", classes, source])
    run([d8, "--min-api", str(API), "--lib", android_jar, "--output", dex,
         classes / "space/ekza/omoba/OmobaActivity.class"])
    return dex / "classes.dex"


def cargo_profile(channel: str, direct_release: bool) -> tuple[str, list[str]]:
    """Build an optimized client without QA for distribution."""
    if channel == "rustore" or direct_release:
        return "release", ["--release", "--no-default-features"]
    return "debug", []


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="read-only prerequisite report")
    parser.add_argument("--sdk", type=Path, default=os.getenv("ANDROID_HOME") or os.getenv("ANDROID_SDK_ROOT"))
    parser.add_argument("--ndk", type=Path, default=os.getenv("ANDROID_NDK_HOME"))
    parser.add_argument("--output", type=Path, default=ROOT / "target/mobile/android")
    parser.add_argument("--release", action="store_true",
                        help="build an optimized unsigned APK without QA for separate signing")
    parser.add_argument("--unsigned", action="store_true", help="skip local debug signing; output is not installable")
    parser.add_argument("--server", help="optional host:port compiled as the lobby (dev: replaces lobby.dev.omoba.io:4100)")
    parser.add_argument("--contour", choices=CONTOURS, default="prod",
                        help="prod (default, space.ekza.omoba.beta) or dev (the OMOBA Dev app, space.ekza.omoba.dev)")
    parser.add_argument("--market", choices=tuple(MARKETS),
                        help="global (default) or a market's own app, e.g. ru (space.ekza.omoba.ru)")
    parser.add_argument("--channel", choices=("direct", "rustore"), default="direct",
                        help="RuStore builds an unsigned release locked to Russian production")
    parser.add_argument("--version-code", type=int)
    parser.add_argument("--universal", action="store_true",
                         help="build all supported ABIs (arm64-v8a, armeabi-v7a, x86_64) into one APK "
                              "instead of arm64-v8a only; only worth it when a device's real ABI is unknown "
                              "or confirmed non-arm64, since it multiplies build time and APK size")
    args = parser.parse_args()
    version = re.search(r'(?ms)^\[workspace\.package\]\s*\n(?:(?!^\[).)*?^version\s*=\s*"([^"\n]+)"', (ROOT / "Cargo.toml").read_text()).group(1)
    if args.release and args.contour != "prod":
        parser.error("--release requires --contour prod")
    profile, flags = cargo_profile(args.channel, args.release)
    if profile == "release":
        from release import android_version_code
        args.unsigned = True
        if args.version_code is None:
            args.version_code = android_version_code(version)
    elif args.version_code is None:
        args.version_code = 1
    if args.version_code < 1:
        parser.error("--version-code must be positive")
    try:
        args.market = distribution_market(args.contour, args.server, args.market, args.channel)
    except ValueError as error:
        parser.error(str(error))
    build_env = contour_env(os.environ.copy(), args.contour, args.server, args.market, args.channel)
    abis = list(ABIS) if args.universal else [DEFAULT_ABI]
    legal_notices = None if args.check else collect_legal_notices(ROOT)
    sdk = args.sdk.expanduser().resolve() if args.sdk else None
    ndk = args.ndk.expanduser().resolve() if args.ndk else None
    if ndk is None and sdk and (sdk / "ndk").is_dir():
        candidates = sorted((sdk / "ndk").iterdir(), key=lambda p: tuple(int(n) for n in p.name.split(".") if n.isdigit()))
        ndk = candidates[-1] if candidates else None
    if ndk is None and platform.system() == "Darwin":
        ndk = next((path.resolve() for path in (Path("/opt/homebrew/share/android-ndk"),
                                                Path("/usr/local/share/android-ndk")) if path.is_dir()), None)
    host = {"Darwin": "darwin-x86_64", "Linux": "linux-x86_64"}.get(platform.system())
    problems = []
    if not host:
        problems.append("This packaging script supports macOS and Linux hosts.")
    tools = {name: shutil.which(name) for name in ["cargo", "rustc", "java", "javac", "keytool"]}
    for name, found in tools.items():
        if not found and (name != "keytool" or not args.unsigned):
            problems.append(f"Missing executable: {name}")
    for abi in abis:
        rust_target, _ = ABIS[abi]
        if tools["rustc"]:
            result = subprocess.run([tools["rustc"], "--print", "target-libdir", "--target", rust_target], text=True, capture_output=True)
            library_dir = Path(result.stdout.strip())
            if result.returncode or not library_dir.is_dir() or not list(library_dir.glob("libstd-*.rlib")):
                problems.append(f"Rust standard library for {rust_target} ({abi}) is not installed in the selected toolchain.")
    build_tools = sdk / "build-tools/35.0.0" if sdk else Path("/__missing_sdk__")
    android_jar = sdk / "platforms/android-35/android.jar" if sdk else Path("/__missing_sdk__/android.jar")
    ndk_bin = ndk / f"toolchains/llvm/prebuilt/{host}/bin" if ndk else Path("/__missing_ndk__")
    paths = {
        "android.jar": android_jar,
        "aapt2": build_tools / "aapt2",
        "zipalign": build_tools / "zipalign",
        "d8": build_tools / "d8",
        "llvm-ar": ndk_bin / "llvm-ar",
        "llvm-strip": ndk_bin / "llvm-strip",
    }
    clang_paths = {}
    for abi in abis:
        _, clang_triple = ABIS[abi]
        clang_paths[abi] = {
            "clang": ndk_bin / f"{clang_triple}{API}-clang",
            "clang++": ndk_bin / f"{clang_triple}{API}-clang++",
        }
        paths[f"clang ({abi})"] = clang_paths[abi]["clang"]
        paths[f"clang++ ({abi})"] = clang_paths[abi]["clang++"]
    if not args.unsigned:
        paths["apksigner"] = build_tools / "apksigner"
    for name, path in paths.items():
        if not path.is_file():
            problems.append(f"Missing {name}: {path}")
    # --output may be on a different disk; inspect its closest existing parent.
    output_volume = args.output.expanduser().resolve()
    while not output_volume.exists():
        output_volume = output_volume.parent
    free = shutil.disk_usage(output_volume).free
    if free < 6 * 1024**3:
        problems.append(f"Only {free / 1024**3:.2f} GiB free; reserve at least 6 GiB for a fresh Android build (more may be needed).")
    report = {
        "target": [ABIS[abi][0] for abi in abis], "abis": abis, "min_sdk": API, "target_sdk": 35,
        "sdk": str(sdk) if sdk else None, "ndk": str(ndk) if ndk else None,
        "free_bytes": free, "ready_to_build": not problems,
        "problems": problems,
        "distribution": "unsigned APK" if args.unsigned else "local debug APK",
        "channel": args.channel, "cargo_profile": profile, "version_code": args.version_code,
        "contour": args.contour, "market": args.market,
        "package": identity_for(args.contour, args.market)[0],
    }
    print(json.dumps(report, indent=2))
    if problems:
        return 1
    if args.check:
        return 0
    out = args.output.expanduser().resolve()
    out.mkdir(parents=True, exist_ok=True)
    packaged_libs = {}
    for abi in abis:
        rust_target, _ = ABIS[abi]
        env = build_env.copy()
        target_env = rust_target.replace("-", "_")
        target_env_upper = target_env.upper()
        env.update({
            "CARGO_TARGET_DIR": str(out / "cargo"),
            f"CARGO_TARGET_{target_env_upper}_LINKER": str(clang_paths[abi]["clang"]),
            f"CC_{target_env}": str(clang_paths[abi]["clang"]),
            f"CXX_{target_env}": str(clang_paths[abi]["clang++"]),
            f"AR_{target_env}": str(paths["llvm-ar"]),
            "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_INCREMENTAL": "0",
        })
        # CARGO_ENCODED_RUSTFLAGS/RUSTFLAGS override target-specific flags in Cargo.
        # Preserve caller flags and append the 16 KiB ABI requirement at highest precedence.
        # This only matters for arm64-v8a (Android 15's page-size requirement), but is
        # harmless on the other ABIs too.
        if "CARGO_ENCODED_RUSTFLAGS" in env:
            rustflags = [flag for flag in env["CARGO_ENCODED_RUSTFLAGS"].split("\x1f") if flag]
        else:
            rustflags = shlex.split(env.get("RUSTFLAGS", env.get(f"CARGO_TARGET_{target_env_upper}_RUSTFLAGS", "")))
        # oboe-sys links libc++_static, but newer NDKs ship the C++ ABI runtime (__cxa_*,
        # operator new/delete, RTTI) separately in libc++abi.a. Without it the .so links with
        # unresolved symbols and dlopen fails on the device; --no-undefined turns any such
        # gap into a build error instead of a launch crash.
        env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(rustflags + [
            "-C", "link-arg=-Wl,-z,max-page-size=16384",
            "-C", "link-arg=-Wl,--no-undefined",
            "-C", "link-arg=-lc++abi",
        ])
        run([tools["cargo"], "rustc", "--locked", "-p", "client", "--lib", "--target", rust_target,
             "--crate-type", "cdylib", *flags], env=env)
        library = out / f"cargo/{rust_target}/{profile}/libclient.so"
        if not library.is_file():
            raise RuntimeError(f"Cargo produced no expected native library: {library}")
        packaged_lib = out / f"libclient-{abi}.so"
        shutil.copy2(library, packaged_lib)
        run([paths["llvm-strip"], "--strip-debug", packaged_lib])
        packaged_libs[abi] = packaged_lib
    manifest_text = manifest_for(Path(__file__).with_name("AndroidManifest.xml").read_text(), version,
                                 args.version_code, args.contour, args.market, args.channel)
    manifest = out / "AndroidManifest.xml"
    manifest.write_text(manifest_text)
    unaligned = out / "omoba-unaligned.apk"
    unsigned = out / ("omoba-rustore-unsigned.apk" if args.channel == "rustore" else "omoba-unsigned.apk")
    compiled_resources = out / "compiled-res.zip"
    run([paths["aapt2"], "compile", "--dir", resource_dir(args.contour), "-o", compiled_resources])
    run([paths["aapt2"], "link", "-I", android_jar, "--manifest", manifest,
         "-A", ROOT / "client/assets", compiled_resources, "-o", unaligned])
    activity_dex = build_activity(out, tools["javac"], paths["d8"], android_jar)
    with zipfile.ZipFile(unaligned, "a") as apk:
        apk.write(activity_dex, "classes.dex", compress_type=zipfile.ZIP_DEFLATED)
        for abi, packaged_lib in packaged_libs.items():
            apk.write(packaged_lib, f"lib/{abi}/libclient.so", compress_type=zipfile.ZIP_STORED)
        add_legal_notices_to_zip(legal_notices, apk)
    run([paths["zipalign"], "-P", "16", "-f", "4", unaligned, unsigned])
    artifact = unsigned
    abi_tag = "universal" if args.universal else "arm64"
    if not args.unsigned:
        keystore = out / "local-debug.keystore"
        if not keystore.exists():
            run([tools["keytool"], "-genkeypair", "-keystore", keystore,
                 "-storepass", "android", "-keypass", "android", "-alias", "androiddebugkey",
                 "-keyalg", "RSA", "-keysize", "2048", "-validity", "3650",
                 "-dname", "CN=Omoba Local Debug,O=Development,C=US"])
        artifact = out / apk_name(version, abi_tag, args.contour, args.market, args.channel)
        run([paths["apksigner"], "sign", "--ks", keystore, "--ks-key-alias", "androiddebugkey",
             "--ks-pass", "pass:android", "--key-pass", "pass:android", "--out", artifact, unsigned])
        run([paths["apksigner"], "verify", "--verbose", artifact])
    # Check the final archive as well as the pre-sign input; never modify it after signing.
    run([paths["zipalign"], "-c", "-P", "16", "4", artifact])
    print(f"Artifact: {artifact}")
    if profile == "release":
        print("Sign with the existing distribution key for this channel before installation or upload.")
        return 0
    print("Debug test artifact only. Validate startup/assets, two-thumb controls, reconnect and a full PC/phone match on a physical device.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.CalledProcessError) as error:
        print(f"Android build failed: {error}", file=sys.stderr)
        sys.exit(1)
