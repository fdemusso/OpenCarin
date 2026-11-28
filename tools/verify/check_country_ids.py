"""Check `carin.parser.countries.COUNTRY_IDS` against the 0x0A blocks of a disc.

Claim: every country record of the disc has the COUNTRY_ID listed in the table for its ISO code
(issue #26). Exit 0 only with 0 failures. Usage: check_country_ids.py DISC.ISO [BLOCK_ID ...]
(default: the two 0x0A blocks of DVD 21708, 0x904 and 0xd04).
"""
import struct
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.countries import COUNTRY_IDS, parse_country_block  # noqa: E402
from carin.parser.iso import IsoImage  # noqa: E402

img = IsoImage(sys.argv[1])
files = [img.files["/DB/DB_0"], img.files["/DB/DB_1"]]
bids = [int(a, 0) for a in sys.argv[2:]] or [0x904, 0xD04]
fails = 0
seen = 0
for bid in bids:
    sector, length = bid >> 8, bid & 0xFF
    i, local = divmod(sector, 0x400000)
    raw = img.read(files[i], local * 512, length * 512)
    _, btype, cf, _ = struct.unpack_from(">IHBB", raw)
    assert btype == 0x0A, f"block {bid:#x} is type {btype:#x}, not 0x0A"
    data = raw[:8] + zlib.decompress(raw[8:]) if cf == 2 else raw
    for c in parse_country_block(data):
        seen += 1
        want = COUNTRY_IDS.get(c.country_id)
        if want != c.iso:
            fails += 1
            print(f"FAIL {c.name!r}: COUNTRY_ID {c.country_id:#x} -> table {want!r}, disc {c.iso!r}")
print(f"{seen} country records checked, {fails} failures")
sys.exit(1 if fails else 0)
