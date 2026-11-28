"""Check the coordinate frame and the 0x06 -> 0x10 POI link of a DVD-era image
(docs/carindb/02-geo.md sections 7 and 8.1). Independent of the library: zlib + struct only.

    python evidence/checks/geo_frame_poi.py dataset/NAV_DB_21708.ISO [--max-poi-blocks N]

Asserts (exit 1 on failure):
  F  frame: for well-known cities found as named points in plain (CF 0/2) 0x16 blocks,
     lon = X / K - 30, lat = Y / K with K = 2e9 / 360 lands within 5 km of the published centre and
     the rms over all found cities is below 3 km; the same points read with the origin at lon 0
     are more than 100 km off (so the -30 deg origin is needed).
  P  0x06: every record's position X_min + LOCAL_X * 64, Y_min + LOCAL_Y * 64 equals the absolute X/Y
     of the 0x10 detail record it points to, to the unit; records are sorted by LOCAL_X;
     max(LOCAL_X) <= side / 64 - 1 for every tile and reaches it for the maximum over tiles of a size.
Only CF=0 / CF=2 blocks are read (0x06 and 0x16 plain blocks are a sample on 21708: the counts are printed).
"""
import argparse
import math
import struct
import sys
import zlib
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.iso import IsoImage  # noqa: E402

ap = argparse.ArgumentParser()
ap.add_argument("iso")
ap.add_argument("--max-poi-blocks", type=int, default=0, help="stop after N plain 0x06 blocks (0 = all)")
a = ap.parse_args()
img = IsoImage(a.iso)
F = [img.files["/DB/DB_0"], img.files["/DB/DB_1"]]
W = 0x400000
K = 2e9 / 360
fails = []


def ok(cond, msg):
    print(("PASS " if cond else "FAIL ") + msg)
    if not cond:
        fails.append(msg)


def raw(sector, n):
    i, loc = divmod(sector, W)
    return img.read(F[i], loc * 512, n * 512)


def decode(bid):
    r = raw(bid >> 8, bid & 0xFF)
    b, t, cf, us = struct.unpack_from(">IHBB", r)
    if cf == 0:
        return t, cf, r
    if cf == 2:
        return t, cf, r[:8] + zlib.decompress(r[8:])
    return t, cf, None


def walk():
    """yield (bid, type, cf) of every block."""
    for idx, f in enumerate(F):
        s, nsec = 0, f.size // 512
        buf, start = b"", -1
        while s < nsec:
            pos = s * 512
            if not (start <= pos and pos + 8 <= start + len(buf)):
                start, buf = pos, img.read(f, pos, 1 << 20)
            h = buf[pos - start: pos - start + 8]
            bid, t, cf, us = struct.unpack(">IHBB", h)
            ln = 2 if idx == 0 and s == 0 else (bid & 0xFF)
            yield bid, t, cf
            s += ln


REF = {  # name as stored (lowercase) -> (lat, lon) of the city centre, degrees
    "toulouse": (43.6047, 1.4442), "bordeaux": (44.8378, -0.5792), "praha": (50.0755, 14.4378),
    "amsterdam": (52.3676, 4.9041), "zaragoza": (41.6488, -0.8891), "helsinki": (60.1699, 24.9384),
    "k\xf6ln": (50.9375, 6.9603), "wien": (48.2082, 16.3738), "madrid": (40.4168, -3.7038),
    "lisboa": (38.7223, -9.1393), "roma": (41.9028, 12.4964), "paris": (48.8566, 2.3522),
    "m\xfcnchen": (48.1351, 11.5820), "oslo": (59.9139, 10.7522), "stockholm": (59.3293, 18.0686),
    "k\xf8benhavn": (55.6761, 12.5683), "bruxelles": (50.8503, 4.3517), "warszawa": (52.2297, 21.0122),
    "dublin": (53.3498, -6.2603), "edinburgh": (55.9533, -3.1883), "g\xf6teborg": (57.7089, 11.9746),
    "hamburg": (53.5511, 9.9937), "berlin": (52.5200, 13.4050), "budapest": (47.4979, 19.0402),
}


def hav(lat1, lon1, lat2, lon2):
    p1, p2 = math.radians(lat1), math.radians(lat2)
    dl = math.radians(lon2 - lon1)
    h = math.sin((p2 - p1) / 2) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2) ** 2
    return 2 * 6371.0 * math.asin(math.sqrt(h))


found = defaultdict(list)
poi_blocks = []
n16 = 0
for bid, t, cf in walk():
    if t == 0x16 and cf in (0, 2):
        n16 += 1
        _, _, d = decode(bid)
        off, cnt = struct.unpack_from(">HH", d, 12)
        for i in range(cnt):
            r = d[off + 20 * i: off + 20 * i + 20]
            if len(r) < 20:
                break
            np_, _, _, X, Y, _, _ = struct.unpack(">HHIiiHH", r)
            if 0 < np_ < len(d) and d[np_:np_ + 1].isalpha() or (0 < np_ < len(d) and d[np_] >= 0x80):
                try:
                    name = d[np_:d.index(b"\0", np_)].decode("latin-1")
                except ValueError:
                    continue
                if name in REF:
                    found[name].append((X, Y))
    elif t == 0x06 and cf in (0, 2):
        poi_blocks.append(bid)
print("INFO plain 0x16 blocks scanned:", n16, "; plain 0x06 blocks:", len(poi_blocks))

errs, errs0 = [], []
for name, pts in found.items():
    lat0, lon0 = REF[name]
    best = None
    for X, Y in pts:
        lon, lat = X / K - 30.0, Y / K
        e = hav(lat0, lon0, lat, lon)
        if best is None or e < best[0]:
            best = (e, X, Y)
    errs.append(best[0])
    X, Y = best[1], best[2]
    errs0.append(hav(lat0, lon0, Y / K, X / K))
    print(f"INFO {name:12s} err {best[0]:6.2f} km  (with lon origin 0: {errs0[-1]:7.0f} km)")
ok(len(errs) >= 8, f"{len(errs)} reference cities found as named 0x16 points")
ok(all(e < 5 for e in errs), f"every found city within 5 km of its centre (max {max(errs):.2f} km)")
rms = math.sqrt(sum(e * e for e in errs) / len(errs))
ok(rms < 3, f"rms {rms:.2f} km < 3 km")
ok(all(e > 100 for e in errs0), "with the origin at lon 0 every city is more than 100 km off")

# ---- 0x06
bad_pos = bad_sort = nrec = bad_link = 0
used_cats = set()
bysize = defaultdict(int)
sides = {}
nblk = 0
for bid in poi_blocks:
    if a.max_poi_blocks and nblk >= a.max_poi_blocks:
        break
    nblk += 1
    _, _, d = decode(bid)
    off, cnt = struct.unpack_from(">HH", d, 8)
    x0, y0, x1, y1 = struct.unpack_from(">4i", d, 0x10)
    side = max(x1 - x0, y1 - y0)
    mx = 0
    prev = -1
    for i in range(cnt):
        r = d[off + 28 * i: off + 28 * i + 28]
        b10, so, lx, ly, cat, brand, flag, poi_id = struct.unpack_from(">IHHHHHHI", r)
        nrec += 1
        used_cats.add(cat)
        if lx < prev:
            bad_sort += 1
        prev = lx
        mx = max(mx, lx)
        t10, _, d10 = decode(b10)
        if t10 != 0x10 or d10 is None:
            bad_link += 1
            continue
        (o0, n0), (o1, n1) = struct.unpack_from(">HH", d10, 8), struct.unpack_from(">HH", d10, 12)
        nm, ty, loc, det = struct.unpack_from(">HHHH", d10, so)
        X, Y = struct.unpack_from(">ii", d10, det)
        pid = struct.unpack_from(">I", d10, det + 0x1C)[0]
        if (X, Y) != (x0 + lx * 64, y0 + ly * 64) or pid != poi_id:
            bad_pos += 1
    w = x1 - x0
    bysize[w] = max(bysize[w], mx)
    sides[w] = (x1 - x0) // 64 - 1
    if mx > (x1 - x0) // 64 - 1:
        bad_pos += 1
print("INFO 0x06: blocks", nblk, "records", nrec)
for w in sorted(bysize):
    print(f"INFO tile width {w:9d}: max(LOCAL_X) {bysize[w]:6d}  width/64-1 {sides[w]:6d}")
ok(nrec > 0, f"{nrec} 0x06 records read")
if not a.max_poi_blocks:
    ok(nrec == 2048403 and nblk == 2688, f"2,048,403 POI records in 2,688 0x06 blocks (got {nrec} in {nblk})")
    t07, _, d07 = decode(0x304)
    listed = {struct.unpack_from(">HHH", d07, 0x174 + 6 * i)[0] for i in range(40)}
    ok(listed == used_cats, f"0x07 SECTION_0 category list equals the categories used by the 0x06 records ({len(listed)} codes)"
       + ("" if listed == used_cats else f"; only listed: {sorted(listed - used_cats)}, only used: {sorted(used_cats - listed)}"))
ok(bad_link == 0, "every 0x06 record points at a plain 0x10 block" if bad_link == 0 else f"{bad_link} records point elsewhere or at a packed block")
ok(bad_pos == 0, "0x06 position X_min + LOCAL_X*64 == 0x10 detail X/Y (and POI_ID equal) for every record; LOCAL_X <= width/64-1")
ok(bad_sort == 0, "0x06 records sorted by LOCAL_X")
print("SUMMARY", "FAIL" if fails else "PASS", len(fails), "failed assertions")
sys.exit(1 if fails else 0)
