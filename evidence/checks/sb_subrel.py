"""Evidence check: superblock +0x1A (DB-REL) and +0x22 as stored on a disc.

    python evidence/checks/sb_subrel.py ISO EXPECTED_DB_REL EXPECTED_0x22

Reads sector 0 of the carindb volume and requires the u16 at +0x1A and at +0x22 to equal the
expected values (decimal or 0x hex). Prints the values calibrate() derives for comparison.
"""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402


def main(argv) -> int:
    iso, want_rel, want_22 = argv[0], int(argv[1], 0), int(argv[2], 0)
    vol = CarinVolume(IsoImage(iso))
    sb = vol.read_sectors(0, 2)
    rel, v22 = struct.unpack_from(">H", sb, 0x1A)[0], struct.unpack_from(">H", sb, 0x22)[0]
    vol.calibrate()
    print("+0x1A = %d, +0x22 = %#x (%d), calibrate() subrel = %d" % (rel, v22, v22, vol.subrel))
    return 0 if (rel, v22) == (want_rel, want_22) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
