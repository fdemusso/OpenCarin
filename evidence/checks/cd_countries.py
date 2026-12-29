"""Evidence check: country records of a CD with DB-REL 34 (docs/carindb/01-architecture.md 4.2 and 4.4).

    python evidence/checks/cd_countries.py dataset/GBR_IR_13_14.img --left ie,gb [--countries ie,gb]

Every 0x0A block of the disc is parsed; on every country record it requires:
  size     records are 56 bytes apart, and section 1 ends where section 3 (or the first name) starts
  const    +0x08 = 11, 22, 33, 44 (u32) and +0x1C = 500, 300, 1000, 500 (u16)
  fields   +0x2C (COVERAGE) = 0, +0x30 = 0, +0x32 (REGION) = "---" NUL
  left     LEFT_HAND (+0x24) is 1 exactly for the ISO codes of --left ("none": no country), else 0
  x26      +0x26 is 1 for be, cz, de, gi, li, lu, me, nl, at, ch, sk, rs (the list of the DVDs), else 0
  id       COUNTRY_ID (+0x28) is the one carin.parser.countries.COUNTRY_IDS lists for the ISO code (+0x2E)
  s2       0x07 section 2 has one 22-byte record per country, with the fields of ARCH-0064: +0x02..+0x06 =
           0x0A +0x1C..+0x20, +0x08 = byte swap of +0x22, +0x0A = +0x24, +0x0C = +0x26, +0x0E = 0xFFFF, rest 0
"""
import argparse
import struct
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.countries import COUNTRY_IDS, parse_country_block  # noqa: E402
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402

X26 = set("be cz de gi li lu me nl at ch sk rs".split())


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("image")
    ap.add_argument("--left", required=True, help="comma list of the ISO codes with LEFT_HAND = 1, or none")
    ap.add_argument("--countries", help="expected ISO codes, comma list")
    a = ap.parse_args()
    left = set() if a.left == "none" else set(a.left.split(","))
    vol = CarinVolume(IsoImage(a.image))
    heads = list(vol.walk())
    bad = Counter()
    records = {}                    # COUNTRY_ID -> record bytes
    isos = []
    for b in heads:
        if b.type != 0x0A:
            continue
        d = vol.block(b.sector).payload
        (o0, n0), (o1, n1), _, (o3, n3) = (struct.unpack_from(">HH", d, 8 + 4 * k) for k in range(4))
        entries = [struct.unpack_from(">HHI", d, o0 + 8 * i) for i in range(n0)]
        end = o3 if n3 else min(e[0] for e in entries)
        bad["size"] += (sorted(e[2] for e in entries) != [o1 + 56 * i for i in range(n1)] or end != o1 + 56 * n1)
        for (_, _, off), c in zip(entries, parse_country_block(d)):
            r = d[off:off + 56]
            iso = r[0x2E:0x30].decode("latin-1")
            isos.append(iso)
            records[c.country_id] = r
            bad["const"] += (struct.unpack_from(">4I", r, 8) != (11, 22, 33, 44)
                             or struct.unpack_from(">4H", r, 0x1C) != (500, 300, 1000, 500))
            lh, x26 = struct.unpack_from(">HH", r, 0x24)
            bad["fields"] += (r[0x2C:0x2E], r[0x30:0x32], r[0x32:0x36]) != (b"\0\0", b"\0\0", b"---\0")
            bad["left"] += lh != (iso in left)
            bad["x26"] += x26 != (iso in X26)
            bad["id"] += COUNTRY_IDS.get(c.country_id) != iso
            print(f"  {iso} {c.name!r}: COUNTRY_ID {c.country_id:#x}, LEFT_HAND {lh}, +0x26 {x26}, FLAGS2 "
                  f"{struct.unpack_from('>H', r, 0x2A)[0]}")
    s2 = []
    for b in heads:
        if b.type == 0x07:
            d = vol.block(b.sector).payload
            off, n = struct.unpack_from(">HH", d, 0x10)
            size = vol.layout[0x9D]
            s2 += [struct.unpack_from(">11H", d, off + size * i) for i in range(n)]
    for q in s2:
        r = records.get(q[0])
        if r is None:
            bad["s2"] += 1
            continue
        sp = struct.unpack_from(">4H", r, 0x1C)
        want = (*sp[:3], (sp[3] & 0xFF) << 8 | sp[3] >> 8, *struct.unpack_from(">HH", r, 0x24), 0xFFFF, 0, 0, 0)
        bad["s2"] += q[1:] != want
    bad["s2"] += sorted(q[0] for q in s2) != sorted(records)
    bad["countries"] += a.countries is not None and sorted(isos) != sorted(a.countries.split(","))
    bad = {k: v for k, v in bad.items() if v}
    print(f"{len(isos)} country records ({' '.join(sorted(isos))}), {len(s2)} records in 0x07 section 2, "
          f"failures: {bad or 'none'}")
    ok = isos and not bad
    print("PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
