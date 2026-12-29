"""Evidence check: the 0x17 record size comes from RECORD_SIZE_TABLE[0x46] (01-architecture.md 4.7).

Reads the superblock table of a disc, takes every --stride-th 0x17 block and requires:
  - the section descriptor is {0x1C, n} (records start at +0x1C),
  - the smallest non-zero string pointer in the records (+0x06, +0x08, +0x0A, +0x0C) equals
    0x1C + T[0x46] * n, i.e. the string area starts exactly where the record area ends.
Prints T[0x46]. Optional --expect N makes a different table value a failure.
A block whose smallest pointer names a later string, with only whole NUL-terminated strings between the
end of the records and that pointer, is counted apart (first strings that no record names). It is a failure
too, unless --unreferenced N says how many such blocks the sample has.
Usage: python evidence/checks/tmc_record_size.py dataset/NAV_DB_21708.ISO --expect 100
"""
import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("iso")
    ap.add_argument("--stride", type=int, default=20)
    ap.add_argument("--expect", type=int)
    ap.add_argument("--unreferenced", type=int, default=0)
    a = ap.parse_args()
    vol = CarinVolume(IsoImage(a.iso))
    vol.calibrate()
    rec = vol.layout[0x46]
    blocks = [b for b in vol.walk() if b.type == 0x17][:: a.stride]
    bad = 0
    unreferenced = []           # TMC table (+0x14) of each such block
    for hb in blocks:
        d = vol.block(hb.sector).payload
        off, n = struct.unpack_from(">HH", d, 8)
        ptrs = [p for i in range(n) for p in struct.unpack_from(">4H", d, off + rec * i + 6) if p]
        end = off + rec * n
        if off == 0x1C and ptrs and min(ptrs) > end and d[min(ptrs) - 1] == 0 and all(d[end:min(ptrs) - 1].split(b"\0")):
            unreferenced.append(struct.unpack_from(">H", d, 0x14)[0])
        elif off != 0x1C or (ptrs and min(ptrs) != end):
            bad += 1
    print("T[0x46] = %d, 0x17 blocks sampled %d, bad %d, first string not named by a record %d %s"
          % (rec, len(blocks), bad, len(unreferenced), ["table %#x" % t for t in sorted(set(unreferenced))]))
    ok = blocks and bad == 0 and len(unreferenced) == a.unreferenced and (a.expect is None or rec == a.expect)
    print("PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
