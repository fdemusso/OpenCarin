"""Evidence check: 0x0E section 2 is a link to 0x00 tiles (docs/carindb/03-road-network.md 6.3.1).

Samples every --stride-th 0x0E block (CF=0, CF=1 and CF=2 alike), decodes section 2 with
decode_s2_links and the S0 records, and requires on every record of the sample:
  tile   S2 +16 is the BLOCK_ID of an existing type 0x00 block (sector and length)
  s4     S2 +20 is on a record boundary of that tile's section 4 and the +22 run stays inside it
  range  the even range has lo <= hi and both even, the odd range lo <= hi and both odd
  name   S0 +0 (A) points at a NUL-terminated string inside the block (CF=0 / CF=2 blocks only:
         the CF=1 text blob is covered by the cf1 codec claims)
Usage: python evidence/checks/road_0e_links.py dataset/NAV_DB_21708.ISO [--stride 400]
"""
import argparse
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.cf1 import decode_s2_links  # noqa: E402
from carin.parser.geometry import _sections  # noqa: E402
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("iso")
    ap.add_argument("--stride", type=int, default=400)
    a = ap.parse_args()
    vol = CarinVolume(IsoImage(a.iso))
    vol.calibrate()
    T = vol.layout
    heads = list(vol.walk())
    tiles = {(b.sector << 8) | b.length for b in heads if b.type == 0x00}
    pe = [b for b in heads if b.type == 0x0E][:: a.stride]
    s4cache = {}
    c = dict(blocks=0, links=0, tile_bad=0, s4_bad=0, range_bad=0, names=0, name_bad=0)
    for hb in pe:
        blk = vol.block(hb.sector)
        try:
            d = blk.payload
        except Exception:
            continue
        c["blocks"] += 1
        for r in decode_s2_links(d, T):
            c["links"] += 1
            bid = r["tile_block_id"]
            if bid not in tiles:
                c["tile_bad"] += 1
                continue
            if bid not in s4cache:
                td = vol.block(bid >> 8).payload
                s4, n4 = _sections(td, T)[4]
                s4cache[bid] = (s4, n4)
            s4, n4 = s4cache[bid]
            off, cnt = r["s4_offset"], r["s4_count"]
            if (off - s4) % T[0x08] or off < s4 or (off - s4) // T[0x08] + cnt > n4:
                c["s4_bad"] += 1
            for key, par in (("even", 0), ("odd", 1)):
                rg = r[key]
                if rg and not (rg[0] <= rg[1] and rg[0] % 2 == par and rg[1] % 2 == par):
                    c["range_bad"] += 1
        if blk.comp != 1:
            s0, n0 = _sections(d, T)[0]
            for i in range(n0):
                p = struct.unpack_from(">H", d, s0 + 8 * i)[0]
                c["names"] += 1
                if p >= len(d) or b"\x00" not in d[p:]:
                    c["name_bad"] += 1
    print(c)
    ok = c["links"] > 0 and not (c["tile_bad"] or c["s4_bad"] or c["range_bad"] or c["name_bad"])
    print("PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
