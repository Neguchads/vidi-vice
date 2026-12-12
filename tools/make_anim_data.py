# worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
"""Build the animation list the menu reads (animations.tsv).

The list itself is a catalogue of the game's scenario animations, so it is
never committed here (AGENTS.md rule 2). This script only converts a public,
third-party list into the plain text format `core/src/anim.rs` reads, and is
meant to be run by the player into their own data folder.

Source
  --kerosene DIR   Kerosene (MIT) checkout; reads src/animations_data.inc, the
                   generated table of scenario hashes, group index and label.

Output (into --out, default: the folder this script is run from)
  animations.tsv   `<hash:08x>\\t<group>\\t<name>`, one line per scenario.

The technique is Kerosene's: in this build individual clips cannot be started
on their own, scenario tasks can, so the menu plays scenarios by hash.
"""
import argparse
import pathlib
import re
import sys

GROUPS_RE = re.compile(r"kGroups\[\]\s*=\s*\{(.*?)\};", re.S)
ENTRY_RE = re.compile(r'\{\s*(0x[0-9A-Fa-f]+)u?\s*,\s*(\d+)\s*,\s*"((?:[^"\\]|\\.)*)"\s*\}')


def unquote(s):
    return s.replace('\\"', '"').replace("\\\\", "\\")


def parse(path):
    text = path.read_text(encoding="utf-8", errors="replace")
    gm = GROUPS_RE.search(text)
    if not gm:
        sys.exit(f"no kGroups table in {path}")
    groups = re.findall(r'"((?:[^"\\]|\\.)*)"', gm.group(1))
    rows = []
    for hash_, group, name in ENTRY_RE.findall(text):
        gi = int(group)
        if gi >= len(groups):
            continue
        rows.append((int(hash_, 16) & 0xFFFFFFFF, unquote(groups[gi]), unquote(name)))
    return groups, rows


def build(kerosene_dir, out_dir):
    inc = kerosene_dir / "src" / "animations_data.inc"
    if not inc.exists():
        return f"no animations_data.inc in {inc}"
    groups, rows = parse(inc)
    seen = set()
    out = []
    for hash_, group, name in rows:
        if hash_ in seen or not group or not name:
            continue
        seen.add(hash_)
        out.append(f"{hash_:08x}\t{group}\t{name}")
    out.sort(key=lambda l: (l.split("\t")[1], l.split("\t")[2]))
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "animations.tsv").write_text(
        "# hash group name (one scenario animation per line)\n" + "\n".join(out) + "\n",
        encoding="utf-8",
    )
    return f"{len(out)} animations in {len(groups)} groups -> {out_dir / 'animations.tsv'}"


def main():
    here = pathlib.Path(__file__).resolve().parent
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--kerosene", type=pathlib.Path, required=True)
    p.add_argument("--out", type=pathlib.Path, default=here)
    a = p.parse_args()
    print(build(a.kerosene, a.out))


if __name__ == "__main__":
    main()
