"""Evidence check: the sub-revision of a disc, decided by links between blocks (04-cf1-codec.md 9.11.7).

    python evidence/checks/subrel_links.py dataset/GBR_IR_13_14.img --expect 8 [--tiles 400] [--blocks 60]

The structural oracle of the 0x00 tiles accepts some tiles that were decoded with the wrong section 6 width,
because it does not look at the neighbour references. This check does. It decodes evenly spaced CF=1 blocks
(--tiles 0x00 tiles, --blocks 0x0E blocks, 0 = all) under subrel 8 and under subrel 9 and counts:
  oracle   0x00 tiles that pass tools/verify/oracle_type00.py
  s6       section 6 references that are good: +8 is the BLOCK_ID of a 0x00 tile of the disc and +12 the
           offset of a section 6 record of that tile
  s2       0x0E section 2 links that are good: +16 is the BLOCK_ID of a 0x00 tile and the run (+20, +22)
           lies on records of its section 4
Exit 0 only when superblock +0x1A is 34, superblock +0x22 and calibrate() are on the side of 9 that --expect
names, every tile passes the oracle and every reference and link is good under --expect, and under the other
value less than 0.1% of the section 6 references and less than 5% of the section 2 links are good (not 0: over
all tiles of CD-ID 21462, 1 of 643,834 references hits a record by chance with the wrong width). A disc without CF=1 0x0E
blocks (CD-ID 21435) is judged on its tiles alone.
"""
import argparse
import functools
import struct
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "tools" / "verify")]
from carin.parser import cf1  # noqa: E402
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402
from oracle_type00 import check  # noqa: E402


def spread(items, n):
    """About n evenly spaced items (n = 0: all)."""
    return items[::max(1, len(items) // n)] if n else items


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("image")
    ap.add_argument("--expect", type=int, choices=(8, 9), required=True)
    ap.add_argument("--tiles", type=int, default=400)
    ap.add_argument("--blocks", type=int, default=60)
    a = ap.parse_args()
    vol = CarinVolume(IsoImage(a.image))
    T = vol.layout
    det = vol.calibrate()
    print(f"DB-REL (+0x1A) {vol.db_rel}, superblock +0x22 = {vol.sb_subrel:#06x}, calibrate() {det}, "
          f"sector unit {vol.sector_size}")
    heads = list(vol.walk())
    tiles = {(b.sector << 8) | b.length for b in heads if b.type == 0x00}

    @functools.lru_cache(maxsize=None)
    def section(bid, i):
        """{offset, count} of section i of a 0x00 tile; CF=1 keeps the descriptor plain, CF=2 does not."""
        head = vol.read_sectors(bid >> 8, 1)
        if head[6] == 2:
            head = vol.block(bid >> 8).payload
        return struct.unpack_from(">HH", head, T[0x05] + 4 * i)

    def on_record(bid, i, off, size, run=1):
        if bid not in tiles:
            return False
        start, count = section(bid, i)
        k, rest = divmod(off - start, size)
        return off >= start and rest == 0 and k + run <= count

    c = Counter()
    for b in spread([b for b in heads if b.type == 0x00 and b.comp == 1], a.tiles):
        raw = vol.read_sectors(b.sector, b.length)
        c["tiles"] += 1
        for sub in (8, 9):
            try:
                ctx = cf1.decode_ctx(raw, T, vol.db_rel, sub, vol.sector_size)
            except Exception:  # noqa: BLE001 - a wrong width may run off the block
                c["tile error", sub] += 1
                continue
            d = bytes(ctx.dst)
            c["oracle", sub] += not check(d, T, ctx, raw)
            off, n = struct.unpack_from(">HH", d, T[0x05] + 4 * 6)
            for i in range(n):
                bid, twin = struct.unpack_from(">IH", d, off + T[0x06] * i + 8)
                c["s6", sub] += 1
                c["s6 good", sub] += on_record(bid, 6, twin, T[0x06])
    for b in spread([b for b in heads if b.type == 0x0E and b.comp == 1], a.blocks):
        raw = vol.read_sectors(b.sector, b.length)
        c["blocks"] += 1
        for sub in (8, 9):
            try:
                links = cf1.decode_s2_links(cf1.decode_block(raw, T, vol.db_rel, sub, vol.sector_size), T)
            except Exception:  # noqa: BLE001
                c["0x0E error", sub] += 1
                continue
            c["s2", sub] += len(links)
            c["s2 good", sub] += sum(on_record(r["tile_block_id"], 4, r["s4_offset"], T[0x08], r["s4_count"])
                                     for r in links)
    for sub in (8, 9):
        print(f"subrel {sub}: 0x00 oracle {c['oracle', sub]}/{c['tiles']}, section 6 references "
              f"{c['s6 good', sub]}/{c['s6', sub]}; 0x0E ({c['blocks']} blocks) section 2 links "
              f"{c['s2 good', sub]}/{c['s2', sub]}; decode errors {c['tile error', sub]} + {c['0x0E error', sub]}")
    good, other = a.expect, 17 - a.expect
    ok = (vol.db_rel == 34 and (vol.sb_subrel < 9) == (det < 9) == (good < 9)
          and c["oracle", good] == c["tiles"] > 0
          and c["s6 good", good] == c["s6", good] > 0 and c["s2 good", good] == c["s2", good]
          and (c["s2", good] > 0 or not c["blocks"])
          and not c["0x0E error", good] and c["s6 good", other] < 0.001 * max(c["s6", other], 1)
          and c["s2 good", other] < 0.05 * max(c["s2", other], 1))
    print("PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
