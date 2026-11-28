"""Evidence check: the 0x17 record size comes from RECORD_SIZE_TABLE[0x46] (01-architecture.md 4.7).

Reads the superblock table of a disc, takes every --stride-th 0x17 block and requires:
  - the section descriptor is {0x1C, n} (records start at +0x1C),
  - the smallest non-zero string pointer in the records (+0x06, +0x08, +0x0A, +0x0C) equals
    0x1C + T[0x46] * n, i.e. the string area starts exactly where the record area ends.
Prints T[0x46]. Optional --expect N makes a different table value a failure.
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
    a = ap.parse_args()
    vol = CarinVolume(IsoImage(a.iso))
    vol.calibrate()
    rec = vol.layout[0x46]
    blocks = [b for b in vol.walk() if b.type == 0x17][:: a.stride]
    bad = 0
    for hb in blocks:
        d = vol.block(hb.sector).payload
        off, n = struct.unpack_from(">HH", d, 8)
        ptrs = [p for i in range(n) for p in struct.unpack_from(">4H", d, off + rec * i + 6) if p]
        if off != 0x1C or (ptrs and min(ptrs) != off + rec * n):
            bad += 1
    print("T[0x46] = %d, 0x17 blocks sampled %d, bad %d" % (rec, len(blocks), bad))
    ok = blocks and bad == 0 and (a.expect is None or rec == a.expect)
    print("PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
