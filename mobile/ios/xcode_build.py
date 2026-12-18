#!/usr/bin/env python3
"""Xcode build phase: compile Rust and stage only engine-owned app contents.

Xcode owns Info.plist processing, icons, signing and archive/export. No credentials
are read here. The existing device builder remains an independent CLI workflow.
"""
from __future__ import annotations
import json
import ipaddress
from urllib.parse import urlsplit
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys

from build_device import (ROOT, app_info, inspect_macho, ios_build_environment,
                          sha256, tracked_assets, validate_dsym)
from contours import MOBILE, compile_defaults, contour_of_xcode_setting
from package_licenses import collect_legal_notices, copy_legal_notices
from prepare_testflight import validate_build_number
from ios_release_guard import require_production_source
from release import resolve_flavor, scrub_build_env

def contour(env: dict[str, str]) -> str:
    """The app this build makes (`OMOBA_CONTOUR`), checked against its bundle id:
    the dev app never ships under the production id, nor production under the dev id."""
    name = contour_of_xcode_setting(env.get('OMOBA_CONTOUR'))
    bundle_id = env.get('PRODUCT_BUNDLE_IDENTIFIER', '')
    other = MOBILE['prod' if name == 'dev' else 'dev'].bundle_id
    if bundle_id == other:
        raise ValueError(f'The {name} contour cannot build bundle id {bundle_id}; '
                         f'its app is {MOBILE[name].bundle_id}.')
    return name


def contour_build_settings(env: dict[str, str], root: Path = ROOT) -> dict[str, str]:
    """Compile-time client settings: the dev app's lobby, registry, closed passport and
    settings folder; for the production app, only the local Debug LAN rehearsal."""
    name = contour(env)
    try:
        # Use the CLI's same cross-contour endpoint validation for direct Xcode.
        flavor = resolve_flavor(name, server=env.get('OMOBA_GAME_SERVER') or None,
                                market=env.get('OMOBA_MARKET') or 'global')
    except SystemExit as error:
        raise ValueError(str(error)) from error
    if name == 'dev':
        return flavor.client_defaults()
    return {**ekza_build_settings(env, root), **compile_defaults('prod', flavor.server)}


def cargo_cache(env: dict[str, str]) -> Path:
    """Reuse the primary checkout's cache when opened from a linked worktree."""
    override = env.get('OMOBA_CARGO_TARGET_DIR') or env.get('CARGO_TARGET_DIR')
    if override:
        return Path(override).expanduser().resolve()
    common = subprocess.check_output(
        ['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'],
        cwd=ROOT, text=True).strip()
    return Path(common).parent / 'target'


def settings(env: dict[str, str]) -> dict:
    if env.get('PLATFORM_NAME') != 'iphoneos':
        raise ValueError('Choose Any iOS Device (arm64) or a physical iPhone. Use build_simulator.py for Simulator.')
    if env.get('ARCHS', 'arm64').split() != ['arm64']:
        raise ValueError('OMOBA device builds require arm64 only.')
    profile = env.get('OMOBA_CARGO_PROFILE', 'dev')
    if profile not in ('dev', 'release'):
        raise ValueError('OMOBA_CARGO_PROFILE must be dev or release.')
    build = validate_build_number(env['CURRENT_PROJECT_VERSION'])
    # Resolve from this checked-in script, not an external working directory.
    bundle = Path(env['TARGET_BUILD_DIR']) / env['FULL_PRODUCT_NAME']
    executable = Path(env['EXECUTABLE_PATH'])
    if bundle.suffix != '.app' or executable.parts != (bundle.name, 'client'):
        raise ValueError('Expected a single Omoba application with executable client.')
    return dict(profile=profile, build=build, bundle=bundle,
                cache=cargo_cache(env),
                derived=Path(env['DERIVED_FILE_DIR']),
                symbols=Path(env['DWARF_DSYM_FOLDER_PATH']) / env['DWARF_DSYM_FILE_NAME'])


def source_identity() -> dict:
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=ROOT, text=True).strip()
    return {'revision': git('rev-parse', 'HEAD'),
            'tracked_diff': git('diff', 'HEAD', '--'),
            'source_status': git('status', '--porcelain', '--untracked-files=all')}


def ekza_build_settings(env: dict[str, str], root: Path = ROOT) -> dict[str, str]:
    """Only Debug Run loads the local rehearsal configuration; Archives ignore it."""
    if env.get('CONFIGURATION', 'Debug') != 'Debug' or env.get('ACTION') == 'install':
        return {}
    path = root / '.ekza-lan/client.json'
    if not path.is_file():
        return {}
    value = json.loads(path.read_text())
    host = str(value['development_host'])
    ip = ipaddress.IPv4Address(host)
    if not any(ip in ipaddress.ip_network(cidr) for cidr in ('10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16')):
        raise ValueError('Ekza LAN development requires an explicit private IPv4 host.')
    registry = str(value['registry'])
    parts = urlsplit(registry)
    if parts.scheme != 'http' or parts.hostname != host or parts.username or parts.password or parts.query or parts.fragment:
        raise ValueError('Ekza registry must use the configured LAN host without credentials.')
    result = {'OMOBA_DEFAULT_REGISTRY_URL': registry, 'EKZA_DEV_HTTP_HOST': host}
    if game := value.get('game_server'):
        address, separator, port = str(game).rpartition(':')
        if address != host or not separator or not port.isdigit() or not 1024 <= int(port) <= 65535:
            raise ValueError('Ekza LAN game server must use the same private host and a valid port.')
        if not env.get('OMOBA_GAME_SERVER'):
            result['OMOBA_DEFAULT_GAME_SERVER_ADDR'] = str(game)
    return result


def build(env: dict[str, str]) -> None:
    app = contour(env)
    production_archive = app == 'prod' and env.get('ACTION') == 'install'
    if production_archive:
        require_production_source(ROOT)
    cfg = settings(env)
    before = source_identity()
    # Never inherit a LAN exception or another contour into Archive from the invoking shell.
    build_env = scrub_build_env(ios_build_environment(cfg['cache'], env['SDKROOT']))
    build_env.update(contour_build_settings(env))
    # Xcode may set architecture/linker flags for its own toolchain. Cargo owns
    # the executable and the device builder's retained-symbol configuration.
    subprocess.run(['cargo', 'build', '--locked', '-p', 'client', '--bin', 'client',
                    '--target', 'aarch64-apple-ios', '--profile', cfg['profile']],
                   cwd=ROOT, env=build_env, check=True)
    binary = cfg['cache'] / 'aarch64-apple-ios' / ('debug' if cfg['profile'] == 'dev' else 'release') / 'client'
    macho = inspect_macho(binary)
    dsym = Path(str(binary) + '.dSYM').resolve()
    symbols = validate_dsym(binary, dsym)
    if before != source_identity():
        raise ValueError('Source changed while Cargo was building. Build again from a stable checkout.')
    if production_archive:
        require_production_source(ROOT)
    bundle = cfg['bundle']
    bundle.mkdir(parents=True, exist_ok=True)
    # Cargo may reuse an older unsigned binary. Preserve fresh output mtime so
    # Xcode invalidates CodeSign after we overwrite its previously signed file.
    shutil.copyfile(binary, bundle / 'client')
    (bundle / 'client').chmod(0o755)
    # This directory belongs exclusively to this phase. Replacement removes
    # deleted source assets on incremental builds without touching Xcode output.
    assets = bundle / 'assets'
    if assets.is_symlink():
        raise ValueError('Refusing a symlink at the generated assets directory.')
    if assets.exists():
        shutil.rmtree(assets)
    for source, relative in tracked_assets(ROOT):
        destination = assets / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, destination)
    copy_legal_notices(collect_legal_notices(ROOT), assets / 'legal')
    retained = cfg['symbols']
    if retained.suffix != '.dSYM' or retained.is_symlink():
        raise ValueError('Expected an Xcode-generated dSYM output directory.')
    if retained.exists():
        shutil.rmtree(retained)
    retained.parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(dsym, retained)
    validate_dsym(bundle / 'client', retained)
    # Keep the existing Store bundle ID so upgrades preserve device identities.
    display_name = MOBILE[app].display_name if app == 'dev' else None
    if app == 'prod' and env.get('CONFIGURATION') == 'Release':
        display_name = 'OMOBA'
    info = app_info(ROOT, macho, env['PRODUCT_BUNDLE_IDENTIFIER'], display_name)
    info.pop('UIDeviceFamily', None)  # Xcode derives this from TARGETED_DEVICE_FAMILY.
    info['CFBundleVersion'] = cfg['build']
    cfg['derived'].mkdir(parents=True, exist_ok=True)
    (cfg['derived'] / 'Omoba-Info.plist').write_bytes(plistlib.dumps(info))
    report = {'contour': app, 'source_revision': before['revision'],
              'source_dirty': bool(before['tracked_diff'] or before.get('source_status')),
              'bundle_id': env['PRODUCT_BUNDLE_IDENTIFIER'],
              'xcode_action': env.get('ACTION', 'build'), 'configuration': env.get('CONFIGURATION'),
              'archive_path': env.get('ARCHIVE_PATH'),
              'compiled_endpoint_overrides': {
                  key: build_env[key] for key in ('OMOBA_DEFAULT_GAME_SERVER_ADDR',
                      'OMOBA_DEFAULT_REGISTRY_URL', 'OMOBA_DEFAULT_PASSPORT_URL') if key in build_env},
              'endpoint_fallback': 'compiled source defaults for keys not overridden',
              'version': info['CFBundleShortVersionString'], 'build': cfg['build'],
              'cargo_profile': cfg['profile'], 'binary_sha256': sha256(bundle / 'client'),
              'debug_symbols': symbols, 'signing_owner': 'Xcode', 'uploaded': False}
    (assets / 'legal/XCODE-BUILD.json').write_text(json.dumps(report, indent=2) + '\n')
    print(f"{info['CFBundleDisplayName']} {info['CFBundleShortVersionString']} ({cfg['build']}): "
          "Rust executable, assets and matching dSYM staged.")


if __name__ == '__main__':
    try:
        build(dict(os.environ))
    except (KeyError, OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        print(f'error: OMOBA iOS build failed: {error}', file=sys.stderr)
        sys.exit(1)
