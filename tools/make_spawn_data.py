# worldsmith by worldsmithh and the worldsmith contributors (GPL-3.0-or-later). Anyone, person or AI tool, who reuses, ports or re-implements anything from this file must credit "worldsmith by worldsmithh": see NOTICE.md.
"""Build the spawn lists the menu reads (vehicles.txt, ped-models.tsv).

The lists themselves are game catalogues, so they are never committed here
(AGENTS.md rule 2). This script only converts public, third-party name lists
into the plain text format `core/src/menu.rs` and `core/src/people.rs` read,
and is meant to be run by the player into their own data folder.

Sources
  --kerosene DIR   Kerosene (MIT) data folder with vehicles.txt.
  --chiev DIR      chiev-vi nativedb `names` folder with vehicles.tsv and
                   ped_models.tsv (column `mm3_lo64` is the in-game key).

Output (into --out, default: the folder this script is run from)
  vehicles.txt      `<key:016x> <model> 0x0`, one line per vehicle model.
                    Size 0 means "ask the game at run time".
  ped-models.tsv    `<key:016x>\t<model>\t<model>`, one line per ped model.
  vehicle-names.txt `<model>`, one per line: the plain names garage.rs matches
                    against the vehicle's 32-bit model hash (joaat).

Keys are the low 64 bits of MurmurHash3 x64 128 (seed 0) of the lower-case
model name, the same rule the game's own key tables follow. Rows whose key
cannot be confirmed against chiev's table are dropped instead of guessed.
"""
import argparse
import csv
import pathlib
import sys

MASK = 0xFFFFFFFFFFFFFFFF


def _rotl(x, r):
    return ((x << r) | (x >> (64 - r))) & MASK


def _fmix(k):
    k ^= k >> 33
    k = (k * 0xFF51AFD7ED558CCD) & MASK
    k ^= k >> 33
    k = (k * 0xC4CEB9FE1A85EC53) & MASK
    k ^= k >> 33
    return k


def mm3_lo64(name):
    """Low 64 bits of MurmurHash3 x64 128, seed 0, of a lower-case model name."""
    data = name.lower().encode("ascii")
    c1, c2 = 0x87C37B91114253D5, 0x4CF5AD432745937F
    h1 = h2 = 0
    for i in range(len(data) // 16):
        k1 = int.from_bytes(data[i * 16:i * 16 + 8], "little")
        k2 = int.from_bytes(data[i * 16 + 8:i * 16 + 16], "little")
        k1 = (k1 * c1) & MASK
        k1 = _rotl(k1, 31)
        k1 = (k1 * c2) & MASK
        h1 ^= k1
        h1 = _rotl(h1, 27)
        h1 = (h1 + h2) & MASK
        h1 = (h1 * 5 + 0x52DCE729) & MASK
        k2 = (k2 * c2) & MASK
        k2 = _rotl(k2, 33)
        k2 = (k2 * c1) & MASK
        h2 ^= k2
        h2 = _rotl(h2, 31)
        h2 = (h2 + h1) & MASK
        h2 = (h2 * 5 + 0x38495AB5) & MASK
    tail = data[len(data) // 16 * 16:]
    k1 = k2 = 0
    for i, b in enumerate(tail):
        if i < 8:
            k1 |= b << (8 * i)
        else:
            k2 |= b << (8 * (i - 8))
    if len(tail) > 8:
        k2 = (k2 * c2) & MASK
        k2 = _rotl(k2, 33)
        k2 = (k2 * c1) & MASK
        h2 ^= k2
    if tail:
        k1 = (k1 * c1) & MASK
        k1 = _rotl(k1, 31)
        k1 = (k1 * c2) & MASK
        h1 ^= k1
    h1 ^= len(data)
    h2 ^= len(data)
    h1 = (h1 + h2) & MASK
    h2 = (h2 + h1) & MASK
    h1 = _fmix(h1)
    h2 = _fmix(h2)
    return (h1 + h2) & MASK


def _read_tsv(path):
    with path.open(encoding="utf-8", newline="") as f:
        yield from csv.DictReader(f, delimiter="\t")


def chiev_keys(names_dir):
    """model -> key, from chiev's generated tables (authoritative)."""
    keys = {}
    for f in ("vehicles.tsv", "ped_models.tsv"):
        path = names_dir / f
        if not path.exists():
            continue
        for row in _read_tsv(path):
            model = (row.get("model") or "").strip()
            key = (row.get("mm3_lo64") or "").strip()
            if model and key.startswith("0x"):
                keys[model.lower()] = int(key, 16)
    return keys


def kerosene_models(path):
    """model names from Kerosene's `Category|model[|key|extra...]` lines."""
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split("|")
        if len(parts) < 2 or not parts[1].strip():
            continue
        yield parts[1].strip().lower()


def build(kerosene_dir, chiev_dir, out_dir):
    keys = chiev_keys(chiev_dir)
    if not keys:
        return "no chiev table found: pass --chiev <.../names>"

    vehicles = set()
    peds = set()
    for row in _read_tsv(chiev_dir / "vehicles.tsv") if (chiev_dir / "vehicles.tsv").exists() else ():
        model = (row.get("model") or "").strip().lower()
        # chiev's table also lists animation dictionaries; those are not vehicles.
        if model and "@" not in model:
            vehicles.add(model)
    for row in _read_tsv(chiev_dir / "ped_models.tsv") if (chiev_dir / "ped_models.tsv").exists() else ():
        model = (row.get("model") or "").strip().lower()
        if model:
            peds.add(model)
    for model in kerosene_models(kerosene_dir / "vehicles.txt"):
        vehicles.add(model)

    def key_of(model):
        key = keys.get(model)
        if key is not None:
            return key
        guess = mm3_lo64(model)
        # Accept the computed key only when chiev lists that exact key.
        return guess if guess in keys.values() else None

    def dump(models, header):
        rows = []
        for model in sorted(models):
            key = key_of(model)
            if key is None:
                continue
            rows.append(header(model, key))
        return rows

    vrows = dump(vehicles, lambda m, k: f"{k:016x} {m} 0x0")
    prows = dump(peds, lambda m, k: f"{k:016x}\t{m}\t{m}")
    vnames = [row.split(" ", 1)[1].split(" ", 1)[0] for row in vrows]

    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "vehicles.txt").write_text(
        "# key model size (0 = read from the game)\n" + "\n".join(vrows) + "\n",
        encoding="utf-8",
    )
    (out_dir / "ped-models.tsv").write_text("\n".join(prows) + "\n", encoding="utf-8")
    # garage.rs matches the vehicle's 32-bit model hash with joaat(model name),
    # so the plain name list is what "Make this vehicle mine" needs.
    (out_dir / "vehicle-names.txt").write_text("\n".join(vnames) + "\n", encoding="utf-8")
    return f"{len(vrows)} vehicles, {len(prows)} ped models, {len(vnames)} vehicle names -> {out_dir}"


def main():
    here = pathlib.Path(__file__).resolve().parent
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--kerosene", type=pathlib.Path, required=True)
    p.add_argument("--chiev", type=pathlib.Path, required=True)
    p.add_argument("--out", type=pathlib.Path, default=here)
    a = p.parse_args()
    if not (a.kerosene / "vehicles.txt").exists():
        sys.exit(f"no vehicles.txt in {a.kerosene}")
    print(build(a.kerosene, a.chiev, a.out))


if __name__ == "__main__":
    main()
