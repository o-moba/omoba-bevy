#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# Prefer the shared second cache, then use the primary checkout. Never create a worktree-local Cargo cache.
game_git_root="$(git rev-parse --path-format=absolute --git-common-dir)/.."
if [[ -z "${CARGO_TARGET_DIR:-}" ]]; then
  if [[ -d "$game_git_root/target-b" ]]; then
    export CARGO_TARGET_DIR="$game_git_root/target-b"
  else
    export CARGO_TARGET_DIR="$game_git_root/target"
  fi
fi
command -v trunk >/dev/null || { echo 'Install the existing Trunk build tool first.' >&2; exit 1; }
rustup target list --installed | rg -q '^wasm32-unknown-unknown$' || {
  echo 'Install the Rust wasm32-unknown-unknown target first.' >&2; exit 1;
}
python3 - <<'PY'
from pathlib import Path
import shutil,subprocess
assets=Path('browser-client/static/assets')
if any((assets/name).exists() for name in ['sprites','world2d']):
 raise SystemExit('Move the previous sprite build out of browser-client/static/assets before packaging 3D practice.')
for category,pattern in [('verdant','*.glb'),('avatars','set01-*.glb')]:
 target=assets/category
 target.mkdir(parents=True,exist_ok=True)
 sources=subprocess.check_output(['git','ls-files',f'client/assets/{category}/{pattern}'],text=True)
 shipped={Path(name) for name in sources.splitlines() if Path(name).name!='set01-cherry.glb'}
 stale={item.name for item in target.glob('*.glb')}-{item.name for item in shipped}
 if stale: raise SystemExit(f'Unexpected models in {target}: {sorted(stale)}')
 for source in sorted(shipped): shutil.copy2(source,target/source.name)
shutil.copy2('client/assets/verdant/surroundings.png',assets/'verdant/surroundings.png')
shutil.copy2('client/assets/verdant/LICENSE.md',assets/'verdant/LICENSE.md')
import json
library=assets/'library'
library.mkdir(exist_ok=True)
sources=subprocess.check_output(['git','ls-files','art/verdant-confluence/library/*.glb'],text=True)
presets={Path(name) for name in sources.splitlines()}
stale={item.name for item in library.glob('*.glb')}-{item.name for item in presets}
if stale: raise SystemExit(f'Unexpected draft models in {library}: {sorted(stale)}')
for model in sorted(presets): shutil.copy2(model,library/model.name)
hud=assets/'hud'
hud.mkdir(exist_ok=True)
shutil.copy2('client/assets/ui/verdant/backgrounds/living/stage/plate-720.jpg', hud/'stage.jpg')
for name in ['standard-skills.png','roster-skills.png','LICENSE.md']:
 shutil.copy2(Path('client/assets/ui/skills')/name,hud/name)
for name in ['attack','dash','haste','recall','gold']:
 shutil.copy2(Path('client/assets/ui/verdant/icons/hud')/f'{name}@2x.png',hud/f'{name}.png')
shutil.copy2('client/assets/ui/verdant/icons/LICENSES.md',hud/'icons.md')
skills=json.loads(Path('shared/assets/catalog/skills.json').read_text())['skills']
index=[]
for hero in ['dawnweaver','wildspark','cinderforge','edgeweaver','stormfist','veilstalker','emberveil']:
 shutil.copy2(Path('client/assets/avatars')/f'set01-{hero}.jpg',hud/f'{hero}.jpg')
 row=len(index)
 kit=skills[4*row:4*row+4]
 assert [a['slot'] for a in kit]==['q','w','e','r']
 index.append([{'name':a['name'],'cost':a['mana_cost']} for a in kit])
(hud/'skills.js').write_text('window.omobaSkills='+json.dumps(index)+';\n')
shutil.copy2('ATTRIBUTION.md',assets/'ATTRIBUTION.md')
shutil.copy2('LICENSE',assets/'LICENSE')
(assets/'LICENSE.txt').write_text('OMOBA 3D practice and common authority: AGPL-3.0-only. Shared types: MPL-2.0. Verdant: CC-BY-4.0, Open Moba contributors. Original Set 01 models retain their embedded terms. See ATTRIBUTION.md. Source: https://github.com/o-moba/omoba-bevy/tree/' + subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip() + '\n')
PY
# Some automation shells set NO_COLOR=1, while Trunk's clap parser expects a
# boolean spelling. Select the same behavior explicitly for the child process.
(
  cd browser-client
  env -u NO_COLOR -u RUST_LOG trunk build index.html --release --locked --color never --public-url ./ --dist ../builds/browser-practice
)
python3 - <<'PY'
from pathlib import Path
import hashlib,json,re,subprocess
root=Path('builds/browser-practice')
files=sorted(p for p in root.rglob('*') if p.is_file() and p.name!='BUILD_INFO.json')
version=re.search(r'(?m)^version = "([^"]+)"',Path('Cargo.toml').read_text()).group(1)
info={'entry':'index.html','renderer':'webgl2-3d','ekzaGame':1,'mapExplorer':1,'mapDraft':1,'mapEditor':1,'mode':'local-practice','version':version,
 'commit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),
 'dirty':bool(subprocess.check_output(['git','status','--porcelain'],text=True).strip()),
 'sha256':{str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest() for p in files},
 'bytes':sum(p.stat().st_size for p in files),'networked':False,'ranked':False}
(root/'BUILD_INFO.json').write_text(json.dumps(info,indent=2)+'\n')
print(f'Browser practice: {len(files)} files, {info["bytes"]/1024/1024:.1f} MiB at {root}')
PY
