"""Evidence check: S4 segment-record graph fields of 0x00 street tiles (docs/carindb/03-road-network.md 6.7).

Reads a sample of decoded 0x00 tiles of a disc (every --stride-th tile) and tests claims
straight on the record bytes. Exit 0 only if every claim below holds on the sample.

  node    S4 +0x00/+0x02 are in-block offsets of a section 5 (8 B) or section 6 (16 B) node record
  ring    S4 +0x06/+0x08 (non-zero) are the offset of an S4 record that has the segment's
          start (+0x06) / end (+0x08) node as one of its two nodes;
          a pointer to the sentinel record (last S4 record) is counted apart, not failed
  built   S4 +0x0A bit 7 equals bit 7 of the byte at +T[0x09]+3 (the 0x1D byte) on every segment
  s10     S4 +0x12 pointers into section 10 are non-decreasing
  nflag   node +6 flag bit 13 (0x2000) is set on every section 6 node and on no section 5 node
  parent  header +88 of a 0x00 tile, when non-zero, is the BLOCK_ID of an existing 0x03 block
  length  S4 +0x0C (metres) against the polyline length: median ratio within 0.99..1.01

Usage: python evidence/checks/road_s4_graph.py dataset/NAV_DB_21708.ISO [--stride 800]
"""
import argparse
import math
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.export.tiles import parse_tile  # noqa: E402
from carin.parser.geometry import _sections  # noqa: E402
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402


def dist(a, b):
    k = math.cos(math.radians((a[1] + b[1]) / 2))
    return math.hypot((a[0] - b[0]) * k, a[1] - b[1]) * 111195.0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("iso")
    ap.add_argument("--stride", type=int, default=800)
    a = ap.parse_args()
    vol = CarinVolume(IsoImage(a.iso))
    vol.calibrate()
    T = vol.layout
    rec4, tail = T[0x08], T[0x09]
    heads = list(vol.walk())
    btype = {(b.sector << 8) | b.length: b.type for b in heads}
    tiles = [b.sector for b in heads if b.type == 0x00][:: a.stride]
    nflag_bad = parent_bad = parent_n = 0
    c = dict(tiles=0, seg=0, node_bad=0, ring=0, ring_bad=0, ring_to_sentinel=0, built_bad=0, s10_bad=0)
    ratios = []
    for sec in tiles:
        try:
            d = vol.block(sec).payload
        except Exception:
            continue
        S = _sections(d, T)
        (s4, n4), (s5, n5), (s6, n6) = S[4], S[5], S[6]
        if not rec4 or s4 + rec4 * n4 > len(d) or n4 < 2:
            continue
        c["tiles"] += 1
        nodes = {s5 + 8 * i for i in range(n5)} | {s6 + 16 * i for i in range(n6)}
        segs = {s4 + rec4 * i: struct.unpack_from(">HH", d, s4 + rec4 * i) for i in range(n4 - 1)}
        for off5, bit_ok in ((s5 + 8 * i, False) for i in range(n5)):
            if struct.unpack_from(">H", d, off5 + 6)[0] & 0x2000:
                nflag_bad += 1          # an S5 node with the edge-node bit 13
        for i in range(n6):
            if not struct.unpack_from(">H", d, s6 + 16 * i + 6)[0] & 0x2000:
                nflag_bad += 1          # an S6 node without bit 13
        par = struct.unpack_from(">I", d, 88)[0]
        if par:
            parent_n += 1
            if btype.get(par) != 0x03:
                parent_bad += 1
        prev10 = None
        for off, (n0, n1) in segs.items():
            c["seg"] += 1
            if n0 not in nodes or n1 not in nodes:
                c["node_bad"] += 1
            for ptr_off, node in ((6, n0), (8, n1)):
                t = struct.unpack_from(">H", d, off + ptr_off)[0]
                if t:
                    c["ring"] += 1
                    if t == s4 + rec4 * (n4 - 1):
                        c["ring_to_sentinel"] += 1      # undocumented: pointer to the sentinel record
                    elif t not in segs or node not in segs[t]:
                        c["ring_bad"] += 1
            if (d[off + 0x0A] >> 7) != (d[off + tail + 3] >> 7):
                c["built_bad"] += 1
            p10 = struct.unpack_from(">H", d, off + 0x12)[0]
            if prev10 is not None and p10 < prev10:
                c["s10_bad"] += 1
            prev10 = p10
        td = parse_tile(sec, d, T)
        if td:
            for e in td.edges:
                pl = sum(dist(e.coords[i], e.coords[i + 1]) for i in range(len(e.coords) - 1))
                if e.length_m > 20 and pl > 20:
                    ratios.append(e.length_m / pl)
    c.update(nflag_bad=nflag_bad, parent_n=parent_n, parent_bad=parent_bad)
    ratios.sort()
    med = ratios[len(ratios) // 2] if ratios else 0
    print(c, "length ratio median %.4f over %d segments" % (med, len(ratios)))
    ok = (c["tiles"] > 0 and c["node_bad"] == 0 and c["ring_bad"] == 0 and c["built_bad"] == 0
          and c["s10_bad"] == 0 and nflag_bad == 0 and parent_bad == 0 and 0.99 <= med <= 1.01)
    print("PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
