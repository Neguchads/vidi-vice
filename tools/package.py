# worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
"""Build an embedded package from external catalogue inputs.

`complete` requires every table the core embeds. `installed-runtime` requires the four catalogues
present in the current installed data directory, gives absent optional tables empty compile-time
slots, and marks the resulting package local-only in DATA-MANIFEST.txt and README.txt.
Catalogue data are never added to Git. Do not distribute a package until its data provenance and
distribution rights have been reviewed.

usage: python tools/package.py --data <external lists folder> [--profile complete|installed-runtime]
Writes a package folder and ZIP under target/packages by default.
"""
import argparse, datetime, hashlib, os, pathlib, re, shutil, subprocess, sys, zipfile

ws = pathlib.Path(__file__).resolve().parents[1]
CORE_PROPS = ws / 'core' / 'src' / 'props.rs'
match = re.search(r'files!\(\s*(.*?)\s*\)', CORE_PROPS.read_text(encoding='utf-8'), re.S)
if not match:
    sys.exit(f'cannot find the embedded data list in {CORE_PROPS}')
LISTS = re.findall(r'"([^"\r\n]+\.(?:txt|tsv))"', match.group(1))
if not LISTS:
    sys.exit(f'no embedded data files found in {CORE_PROPS}')
RUNTIME_REQUIRED = ['vehicles.txt', 'vehicle-names.txt', 'ped-models.tsv', 'animations.tsv']
if not set(RUNTIME_REQUIRED).issubset(LISTS):
    sys.exit(f'installed-runtime profile is out of sync with {CORE_PROPS}')
SOURCE_COMMIT = subprocess.run(['git', 'rev-parse', '--short', 'HEAD'], cwd=ws, capture_output=True, text=True).stdout.strip() or 'unknown'
SOURCE_DIRTY = bool(subprocess.run(['git', 'status', '--porcelain'], cwd=ws, capture_output=True, text=True).stdout.strip())
ap = argparse.ArgumentParser(description='Build an embedded worldsmith package.')
ap.add_argument('--data', type=pathlib.Path, required=True, help='folder holding the data lists (never in this repo)')
ap.add_argument('--profile', choices=('complete', 'installed-runtime'), default='complete',
                help='complete requires every embedded catalogue; installed-runtime allows absent optional catalogues and marks the ZIP local-only')
ap.add_argument('--validate-only', action='store_true', help='check catalogue inputs and print the manifest without building')
ap.add_argument('out', nargs='?', type=pathlib.Path, default=ws / 'target' / 'packages')
a = ap.parse_args()
data_dir = a.data.resolve()
present = {}
invalid = []
for name in LISTS:
    path = data_dir / name
    if not path.is_file():
        continue
    try:
        payload = path.read_bytes()
        payload.decode('utf-8')
    except (OSError, UnicodeDecodeError):
        invalid.append(name)
        continue
    if payload:
        present[name] = payload

missing = [name for name in LISTS if name not in present]
missing_required = [name for name in RUNTIME_REQUIRED if name not in present]
missing_optional = [name for name in missing if name not in RUNTIME_REQUIRED]
if invalid:
    sys.exit(f'{data_dir}: data files must be readable UTF-8 text: {", ".join(invalid)}')
if a.profile == 'complete' and missing:
    sys.exit(f'{data_dir}: complete profile requires all {len(LISTS)} embedded catalogues; missing or empty: {", ".join(missing)}')
if a.profile == 'installed-runtime' and missing_required:
    sys.exit(f'{data_dir}: installed-runtime profile is missing required catalogues: {", ".join(missing_required)}')

def sha256_bytes(payload):
    return hashlib.sha256(payload).hexdigest()

def manifest_text():
    lines = [
        'Vidi Vice embedded data manifest',
        f'Profile: {a.profile}',
        f'Source commit: {SOURCE_COMMIT}',
        f'Source worktree dirty: {"yes" if SOURCE_DIRTY else "no"}',
        f'Embedded catalogue slots: {len(LISTS)}',
        f'Available input catalogues: {len(present)}',
        f'Unavailable catalogues: {len(missing_optional)}',
        '',
    ]
    if a.profile == 'installed-runtime':
        lines.extend([
            'LOCAL ONLY: this profile matches the catalogues available for the current installed runtime.',
            'Do not publish or redistribute this DLL until every embedded input has documented provenance and distribution rights.',
            'Unavailable catalogues are embedded as empty text and their data-driven rows will remain unavailable.',
            '',
        ])
    for name in LISTS:
        payload = present.get(name)
        if payload is None:
            lines.append(f'MISSING (empty compile-time slot)  {name}')
        else:
            lines.append(f'{sha256_bytes(payload)}  {name}')
    return '\n'.join(lines) + '\n'

if a.validate_only:
    print(manifest_text(), end='')
    raise SystemExit(0)

out = a.out.resolve()
if out != ws and ws not in out.parents:
    sys.exit('package output must stay inside this project; use target/packages or another project-local directory')
for required in ('tools/install.cmd', 'tools/uninstall.cmd', 'tools/install.ps1', 'NOTICE.md', 'LICENSE'):
    if not (ws / required).is_file():
        sys.exit(f'required package source is missing: {ws / required}')
source_suffix = f'{SOURCE_COMMIT}-dirty' if SOURCE_DIRTY else SOURCE_COMMIT
name = f'worldsmith-{a.profile}-{datetime.date.today()}-{source_suffix}'
d = out / name
zip_path = out / f'{name}.zip'
if d.exists() or zip_path.exists():
    sys.exit(f'package output already exists; inspect it and choose a new output folder: {out}')
target = ws / 'target' / 'package'
staged_data = ws / 'target' / 'package-data'
staged_data.mkdir(parents=True, exist_ok=True)
for name in LISTS:
    destination = staged_data / name
    if name in present:
        destination.write_bytes(present[name])
    else:
        destination.write_bytes(b'')
env = dict(os.environ, WORLDSMITH_DATA=str(staged_data))

def cargo(*args, **extra):
    subprocess.run(['cargo', 'build', '--release', '--target-dir', str(target), *args], cwd=ws, check=True, env=dict(env, **extra))

features = 'embed'
cargo('-p', 'worldsmith-core', '--no-default-features', '--features', features)
core = target / 'release' / 'worldsmith_core.dll'
cargo('-p', 'worldsmith', '--features', 'embed', WORLDSMITH_CORE=str(core))

out.mkdir(parents=True, exist_ok=True)
d.mkdir(parents=True)
shutil.copy(target / 'release' / 'worldsmith.dll', d / 'worldsmith.dll')
(d / 'DATA-MANIFEST.txt').write_text(manifest_text(), encoding='utf-8')
(d / 'README.txt').write_text(
    ('PROFILE: installed-runtime (LOCAL ONLY)\nRead DATA-MANIFEST.txt before using or sharing this package.\n\n'
     if a.profile == 'installed-runtime' else
     'PROFILE: complete\nRead DATA-MANIFEST.txt for embedded catalogue hashes and provenance requirements.\n\n') + r'''worldsmith - in-game trainer menu. worldsmith by worldsmithh.
https://github.com/worldsmithh/WorldSmithTrainerVI (source, help, issues)

Back up your saves first (Darner: F1 > PAGE > TOOLS > EXPORT SAVE). Single player only.

WHICH LAUNCHER DO YOU START THE GAME WITH?
  Darner (darner.exe), VIctory / VIctory-NVIDIA / ReVictory and other forks (victory.exe),
  Larp (larp.exe from its own installer)  ->  Install.cmd
  1. Close the game and launcher.
  2. Double-click Install.cmd. Choose a detected launcher or paste the Vodka/custom folder.
     It backs up existing mod DLLs, copies worldsmith.dll and verifies SHA-256.
  3. Start the game and press F8 (controller: RB + D-pad left).
  Update: run Install.cmd of the new version. Remove: Uninstall.cmd.
  By hand: copy worldsmith.dll into %LOCALAPPDATA%\darner\mods\, %LOCALAPPDATA%\victory\mods\
  (ReVictory: %LOCALAPPDATA%\revictory\mods\) or %LOCALAPPDATA%\larp\mods\ (create mods if missing).

"Windows protected your PC"? The usual warning for downloaded scripts: More info > Run anyway.
Install.cmd and Install.ps1 are short text files: right-click > Edit to read them first.

KEYS
  F8 / RB + D-pad left       open / close the menu
  Up Down / D-pad            move (hold to scroll); PgUp/PgDn 10 rows, Home/End top/bottom
  Right, Enter / D-pad -> A  open, switch, run
  Left, Backspace / D-pad <- B  back; on a slider Left/Right change the value
  Tab / Y                    search every row (type: wanted, car, teleport, cash, body ...)
  F6                         do what the prompt at the screen edge suggests (menu closed)
  F5 / RB + D-pad down       first person (Menu > Keys: other keys, other combo or Off)
  While the controller drives the menu, the game ignores those buttons; a menu opened with F8
  leaves the controller to the game.

Settings, saved positions, saved people and the log (worldsmith.log) are in
%LOCALAPPDATA%\worldsmith, one set for every launcher. The mod checks the game's version and
stays off if it does not know it.

The DLL embeds the catalogue files listed by DATA-MANIFEST.txt. Optional data-driven lists that
are marked MISSING have no entries in this package. Input data is not copied as standalone files.
Before distributing the DLL, document the source and licence for every embedded catalogue.

Credits: worldsmith by worldsmithh. Banner, logo and menu art by Cavs (who also tests every build).
GCSC666 (first person hotkey, Simplified Chinese, ideas), sysrootix (Russian). Controller input gate
from Z-ROX plus5. Licence: GPL-3.0-or-later with the attribution term in NOTICE.md (LICENSE).
''')
CRLF = '\r\n'
for src, dst in (('install.cmd', 'Install.cmd'), ('uninstall.cmd', 'Uninstall.cmd')):
    lines = (ws / 'tools' / src).read_text(encoding='utf-8').splitlines()
    (d / dst).write_bytes((CRLF.join(lines) + CRLF).encode('ascii'))
shutil.copyfile(ws / 'tools' / 'install.ps1', d / 'Install.ps1')
for f in ('NOTICE.md', 'LICENSE'):
    src = ws / f
    if not src.is_file():
        sys.exit(f'required package notice is missing: {src}')
    shutil.copyfile(src, d / f)
with zipfile.ZipFile(zip_path, 'w', zipfile.ZIP_DEFLATED) as z:
    for f in sorted(d.iterdir()):
        if f.name != 'RELEASE-NOTES.md':
            z.write(f, f'worldsmith/{f.name}')
print(f'{d / "worldsmith.dll"} ({(d / "worldsmith.dll").stat().st_size // 1024} KB), {zip_path}')
