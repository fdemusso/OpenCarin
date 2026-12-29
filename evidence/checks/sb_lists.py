"""Evidence check: the lists in the superblock against the blocks on the disc (docs/carindb/01-architecture.md 3.1).

    python evidence/checks/sb_lists.py dataset/GER_13_14.img --boxes equal [--listed-absent 19,1a,1b]
                                       [--empty-entry 4]

Works on any DB-REL 34 image (CD or DVD). Block types are hexadecimal. Requires:
  rst    RECORD_SIZE_TABLE descriptor {0xA6, 93} and the 93 pairs of the DVD table (01-architecture 3.2)
  list   BLOCK_TYPE_LIST: the descriptor at +0x24 is {0x68, 31}; the list is ascending, zero filled at the
         end, names every type on the disc, and names no absent type except those of --listed-absent
  map    BLOCK_MAP (descriptor at +0x4C, 16-byte entries {type, 0, index, first, last}): its types are exactly
         the types on the disc minus {0x08, 0x09, 0x19, 0x1A, 0x1B}; first / last are the first and the last
         block of the type (0 / 0 for the type of --empty-entry); the index is a 0x08 block for types
         0x00-0x03, 0x06, 0x14-0x16, 0x1C-0x1E and 0 for the others
  unit   the u16 at +0x2C equals the probed sector unit in bytes
  boxes  the coverage boxes at +0x34 and +0x50 are equal / differ, as --boxes says
"""
import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.iso import CarinVolume, IsoImage, to_wgs84  # noqa: E402

# record sizes of section types 0x01..0x5A, then 0x8A, 0x97, 0x9D: 01-architecture.md section 3.2 (DVD 21708)
RST = dict(zip([*range(1, 0x5B), 0x8A, 0x97, 0x9D], [int(x, 16) for x in """
    0C 10 08 1C 08 10 08 20 1A 06 74 06 04 30 08 08 3C 04 06 08 06 06 174 1C 160 0C 60 54 04 08 18 38
    10 04 04 04 14 04 08 0C 0C 04 30 08 08 20 28 0C 08 1C 20 10 08 10 0A 04 04 14 04 10 34 14 18 0A
    06 18 1C 04 10 64 10 04 04 08 14 08 0C 1C 04 10 28 10 04 04 08 18 0C 04 04 02 01 10 16""".split()]))
UNMAPPED = {0x08, 0x09, 0x19, 0x1A, 0x1B}
INDEXED = {0x00, 0x01, 0x02, 0x03, 0x06, 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E}
fails = []


def ok(cond, msg):
    print(("PASS " if cond else "FAIL ") + msg)
    if not cond:
        fails.append(msg)


def types(arg):
    return {int(t, 16) for t in arg.split(",") if t}


def names(s):
    return " ".join(f"{t:#04x}" for t in sorted(s)) or "none"


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("image")
    ap.add_argument("--boxes", choices=("equal", "differ"), required=True)
    ap.add_argument("--listed-absent", type=types, default=set())
    ap.add_argument("--empty-entry", type=types, default=set())
    a = ap.parse_args()
    vol = CarinVolume(IsoImage(a.image))
    sb = vol.read_sectors(0, 2)

    first, last = {}, {}
    for b in vol.walk():
        first.setdefault(b.type, b.sector)
        last[b.type] = b.sector
    present = set(first)

    ok(struct.unpack_from(">HH", sb, 0x28) == (0xA6, 93) and vol.layout == RST,
       "RECORD_SIZE_TABLE {0xA6, 93} equals the DVD table")

    off, n = struct.unpack_from(">HH", sb, 0x24)
    listed = struct.unpack_from(f">{n}H", sb, off)
    used = listed[:len(set(listed))]
    ok((off, n) == (0x68, 31) and list(used) == sorted(set(used)) and not any(listed[len(used):]),
       f"BLOCK_TYPE_LIST {{0x68, 31}}: {len(used)} types, then {n - len(used)} zero")
    ok(present <= set(used) and set(used) - present == a.listed_absent,
       f"{len(present)} types on the disc, all listed; listed but absent: {names(set(used) - present)}")

    off, n = struct.unpack_from(">HH", sb, 0x4C)
    entries = [struct.unpack_from(">HHIII", sb, off + 16 * i) for i in range(n)]
    mapped = {e[0] for e in entries}
    ok(len(mapped) == n and mapped == present - UNMAPPED,
       f"BLOCK_MAP {{{off:#x}, {n}}}: no entry for the present types {names(present - mapped)}; "
       f"entries for absent types: {names(mapped - present)}")
    empty = {e[0] for e in entries if e[3:] == (0, 0)}
    wrong = {e[0] for e in entries if e[0] not in empty and (e[3] >> 8, e[4] >> 8) != (first.get(e[0]), last.get(e[0]))}
    ok(not wrong and empty == a.empty_entry, f"first / last are the first and last block of the type; wrong: {names(wrong)}, "
       f"0 / 0: {names(empty)}")
    index_ok = all(vol.block(e[2] >> 8).type == 0x08 if e[2] else True for e in entries)
    ok(index_ok and all(e[1] == 0 for e in entries) and {e[0] for e in entries if e[2]} == INDEXED & mapped,
       f"index names a 0x08 block, non-zero for types {names({e[0] for e in entries if e[2]})}")

    v2c = struct.unpack_from(">H", sb, 0x2C)[0]
    ok(v2c == vol.sector_size, f"+0x2C = {v2c:#06x} = {v2c}, probed sector unit {vol.sector_size}")

    boxes = [struct.unpack_from(">4i", sb, o) for o in (0x34, 0x50)]
    for name, b in zip("AB", boxes):
        print("INFO box %s: %.2f, %.2f .. %.2f, %.2f (lon, lat)" % (name, *to_wgs84(*b[:2]), *to_wgs84(*b[2:])))
    ok((boxes[0] == boxes[1]) == (a.boxes == "equal"), f"coverage boxes A and B {a.boxes}")
    print("SUMMARY", "FAIL" if fails else "PASS", len(fails), "failed assertions")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
