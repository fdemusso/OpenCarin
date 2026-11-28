"""Independent check of the system blocks 0x13, 0x07 (header), 0x0B, 0x0A of a DVD-era image
(docs/carindb/01-architecture.md sections 4.1 - 4.4). Parses the bytes itself (zlib + struct); only the
ISO file lookup comes from carin.parser.iso.

    python evidence/checks/arch_system_blocks.py dataset/NAV_DB_21708.ISO

Checked (exit 1 on any failure):
  0x13 at sector 2: zlib, 1024 B decompressed, descriptors {0x10,1} {0x1C,1}, section 0 =
       (1, DB-REL, 0x38, 9, 0x41, 15), the two fixed strings, the 16-byte constant 111,111,111 x 1..4,
       build-info text at 0x50.
  0x07 at sector 3 (4 sectors, plain): descriptors {0x174,40} {0x264,13} {0x382,43}; 12 layer records
       of 28 B at 0x14 whose root squares agree; SECTION_0 = 40 records (category, name offset, 0)
       with empty names.
  0x0B at sectors 7 and 8: one descriptor {0x0C,18}; 12-byte records > I B B H H H with leaf = 1 and
       align = 0; the BLOCK_ID of every record is a 0x0A block.
  0x0A at sectors 9 and 13: S0 8-byte entries (NAME_OFF, LANGUAGE, REC_OFF), country record stride 56,
       the four u32 at +0x08, the four u16 at +0x1C, LEFT_HAND only for gb/ie, COUNTRY_ID of gb = 0xDF,
       CITY_TRIE BLOCK_ID is a 0x0D block, ISO_CC and REGION fields.
"""
import struct
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.iso import IsoImage  # noqa: E402

img = IsoImage(sys.argv[1])
F = [img.files["/DB/DB_0"], img.files["/DB/DB_1"]]
W = 0x400000
fails = []


def ok(cond, msg):
    print(("PASS " if cond else "FAIL ") + msg)
    if not cond:
        fails.append(msg)


def raw(sector, n):
    i, loc = divmod(sector, W)
    return img.read(F[i], loc * 512, n * 512)


def block(bid):
    """Return (type, cf, decoded bytes incl. 8-byte header) of a CF 0 / CF 2 block."""
    sec, ln = bid >> 8, bid & 0xFF
    r = raw(sec, ln)
    b, t, cf, us = struct.unpack_from(">IHBB", r)
    assert b == bid, (hex(b), hex(bid))
    if cf == 2:
        return t, cf, r[:8] + zlib.decompress(r[8:])
    assert cf == 0
    return t, cf, r


TMAP = {}  # virtual sector -> block type, filled by walk_all()


def walk_all():
    for idx, f in enumerate(F):
        sec, nsec, buf, start = 0, f.size // 512, b"", -1
        while sec < nsec:
            pos = sec * 512
            if not (start <= pos and pos + 8 <= start + len(buf)):
                start, buf = pos, img.read(f, pos, 1 << 20)
            bid, t, cf, us = struct.unpack_from(">IHBB", buf, pos - start)
            TMAP[idx * W + sec] = t
            sec += 2 if (idx == 0 and sec == 0) else (bid & 0xFF)


walk_all()


def btype(bid):
    return TMAP.get(bid >> 8)


def blocks_of(t, limit=0):
    out = sorted(s for s, ty in TMAP.items() if ty == t)
    return out[:limit] if limit else out


def cstr(d, o):
    return d[o:d.index(b"\0", o)].decode("latin-1")


# ---- 0x13
t, cf, d = block(0x00000201)
ok(t == 0x13 and cf == 2 and len(d) == 1024, f"0x13 at sector 2: zlib, {len(d)} bytes decompressed")
ok(struct.unpack_from(">HHHH", d, 8) == (0x10, 1, 0x1C, 1), "0x13 descriptors {0x10,1} {0x1C,1}")
s0 = struct.unpack_from(">6H", d, 0x10)
ok(s0 == (1, 34, 0x38, 9, 0x41, 15), f"0x13 section 0 = {s0}")
ok(cstr(d, 0x38) == "no label" and cstr(d, 0x41) == "no description", "0x13 strings at 0x38 / 0x41")
const = struct.unpack_from(">4I", d, 0x1C)
ok(const == tuple(111111111 * k for k in (1, 2, 3, 4)), f"0x13 section 1 starts with 111,111,111 x 1..4 {const}")
s1 = struct.unpack_from(">6H", d, 0x2C)
ok(s1[:3] == (1, 1, 34) and s1[3] == 0x50 and s1[5] == 0, f"0x13 section 1 tail (1, 1, DB-REL, 0x50, len, 0) = {s1}")
txt = cstr(d, 0x50)
ok(s1[4] == len(txt) + 1 and txt.startswith("\n1.  name:"), f"0x13 build text length {len(txt) + 1} matches section 1 and starts with name line")
print("INFO", txt.split("\n")[1].strip())

# ---- 0x07
t, cf, d = block(0x00000304)
ok(t == 7 and cf == 0, "0x07 at sector 3 (plain, 4 sectors)")
ok(struct.unpack_from(">6H", d, 8) == (0x174, 40, 0x264, 13, 0x382, 43), "0x07 descriptors {0x174,40} {0x264,13} {0x382,43}")
sq = set()
nz = 0
for i in range(12):
    r = d[0x14 + 28 * i: 0x14 + 28 * (i + 1)]
    b = struct.unpack_from(">I", r)[0]
    square = struct.unpack_from(">4i", r, 4)
    if any(square):
        sq.add(square)
        nz += 1
ok(len(sq) == 1 and nz == 11, f"0x07: 11 layer records share one root square {sorted(sq)}; one record has an all-zero square")
cats = [struct.unpack_from(">HHH", d, 0x174 + 6 * i) for i in range(40)]
ok(all(c[2] == 0 for c in cats) and [c[0] for c in cats] == sorted(c[0] for c in cats), "0x07 SECTION_0: 40 records (category, name offset, 0), codes ascending")
ok(all(d[c[1]] == 0 for c in cats), "0x07 SECTION_0: every category name is empty (offset points at a NUL)")
print("INFO categories", [c[0] for c in cats])
KD = 2e9 / 360
x0, y0, x1, y1 = sorted(sq)[0]
ok(x1 - x0 == 3 << 29 and y1 - y0 == 3 << 29,
   f"0x07 root square is 3 * 2^29 = {3 << 29} units wide: lon {x0 / KD - 30:.2f}..{x1 / KD - 30:.2f}, lat {y0 / KD:.2f}..{y1 / KD:.2f}")
params = [struct.unpack_from(">4H", d, 0x14 + 28 * i + 0x14) for i in range(12)]
EXP = [(6, 0, 1, 0), (0, 0, 0, 0), (0, 1200, 3000, 0), (1, 120, 1200, 0), (2, 1, 120, 0), (0, 320, 1200, 0),
       (2, 40, 120, 0), (2, 1, 40, 0), (0, 0, 0, 0), (1, 120, 320, 0), (0, 1200, 3000, 0), (65535, 3000, 65535, 0)]
ok(params == EXP, "0x07 layer parameters (4 x u16 at record +0x14) equal the table of 02-geo section 7.3 for the 12 records")
ok(all(p[3] == 0 for p in params), "0x07 layer param 3 is 0 on every record")
ok(params[4][2] == params[3][1] and params[3][2] == params[2][1] and params[2][2] == 3000,
   "road layers 0x03 -> 0x02 -> 0x01: param 2 equals param 1 of the next coarser layer (120, 1200, 3000)")
print("INFO 0x07 +0x164 trailer", d[0x164:0x174].hex())

# ---- 0x0B
letters = []
for bid in (0x701, 0x801):
    t, cf, d = block(bid)
    ok(t == 0x0B, f"0x0B at {bid >> 8}")
    ok(struct.unpack_from(">HH", d, 8) == (0x0C, 18), "0x0B descriptor {0x0C, 18}")
    for i in range(18):
        b, le, lf, off, cnt, al = struct.unpack_from(">IBBHHH", d, 0x0C + 12 * i)
        letters.append((le, lf, al, btype(b)))
ok(all(x[1] == 1 and x[2] == 0 and x[3] == 0x0A for x in letters) and len(letters) == 36, "0x0B: all 36 records are leaf = 1, align = 0 and name a 0x0A block")

# ---- 0x0A
countries = {}
for bid in (0x904, 0xd04):
    t, cf, d = block(bid)
    ok(t == 0x0A, f"0x0A block {bid:#x}")
    (o0, n0), (o1, n1), z, (o3, n3) = [struct.unpack_from(">HH", d, 8 + 4 * k) for k in range(4)]
    print("INFO 0x0A descriptors", hex(o0), n0, hex(o1), n1, z, hex(o3), n3)
    recs = []
    for i in range(n0):
        no, lang, ro = struct.unpack_from(">HHI", d, o0 + 8 * i)
        recs.append((cstr(d, no), lang, ro))
    ok(len(recs) == n0 and all(r[0] for r in recs), f"0x0A S0: {n0} entries (NAME_OFF, LANGUAGE, REC_OFF) with non-empty names")
    strides = {recs[i + 1][2] - recs[i][2] for i in range(len(recs) - 1) if recs[i + 1][2] > recs[i][2]}
    for nm, lang, ro in recs:
        r = d[ro: ro + 56]
        cb, co, cc = struct.unpack_from(">IHH", r)
        four = struct.unpack_from(">4I", r, 8)
        sp = struct.unpack_from(">4H", r, 0x1C)
        lh, unk, cid, fl2, cov = struct.unpack_from(">5H", r, 0x24)
        iso = r[0x2E:0x30].decode("latin-1")
        reg = r[0x32:0x34].decode("latin-1")
        countries[(bid, nm)] = dict(unk26=unk, cb=cb, four=four, sp=sp, lh=lh, cid=cid, iso=iso, reg=reg, cov=cov)
    ok(sorted(strides) == [56] or n1 == n0, f"0x0A S1 record stride {sorted(strides)} (56 expected)")
    ok(n3 > 0 and all(btype(struct.unpack_from('>I', d, o3 + 12 * i)[0]) == 0x11 for i in range(n3)), f"0x0A S3: {n3} records of 12 B all point at 0x11 blocks")
    ok(all(btype(v['cb']) == 0x0D for (b, k), v in countries.items() if b == bid and k != 'europe' and v['cb']), "0x0A CITY_TRIE BLOCK_ID is a 0x0D block for every country")
real = {k[1]: v for k, v in countries.items() if k[1] != "europe"}
ok(all(n == n.lower() for n in real) and {"\xf6sterreich", "belgi\xeb", "espa\xf1a"} <= set(real),
   "country names are lowercase Latin-1 NUL-terminated strings (osterreich, belgie, espana with their accents)")
flag26 = sorted(v["iso"] for v in real.values() if v["unk26"])
ok(flag26 == sorted("be cz de gi li lu me nl at ch sk rs".split()), f"0x0A +0x26 is non-zero exactly for {flag26}")
cid = {v["iso"]: v["cid"] for v in real.values()}
ok(cid["al"] == 0x02 and cid["ad"] == 0x05 and cid["at"] == 0x0E and cid["gb"] == 0xDF and cid["rs"] == 0xF5 and cid["me"] == 0xF6,
   "COUNTRY_ID al 0x02, ad 0x05, at 0x0E, gb 0xDF, rs 0xF5, me 0xF6")
ok(len(set(cid.values())) == len(cid), "COUNTRY_IDs are unique")
ok(all(v["four"] == (11, 22, 33, 44) for v in real.values()), "0x0A +0x08 four u32 = 11, 22, 33, 44 for every country")
ok(all(v["sp"] == (500, 300, 1000, 500) for v in real.values()), "0x0A +0x1C = 500, 300, 1000, 500 for every country")
left = sorted(k for k, v in real.items() if v["lh"] == 1)
ok(left == ["ireland", "united kingdom"], f"0x0A LEFT_HAND = 1 only for {left}")
ok(real["united kingdom"]["cid"] == 0xDF and real["united kingdom"]["iso"] == "gb", "0x0A COUNTRY_ID of the United Kingdom is 0xDF, ISO_CC 'gb'")
ok(all(v["reg"] == "eu" for v in real.values()), "0x0A REGION = 'eu' for every country")
print("INFO countries", len(real), "+ pseudo-country europe:", sum(1 for k in countries if k[1] == "europe"))

# ---- letter tries 0x0D / 0x0F / 0x11: leaf = 1 -> block of type - 1, leaf = 0 -> same type, align = 0
for t, limit in ((0x0D, 0), (0x0F, 400), (0x11, 400)):
    nrec = leaf1 = leaf0 = bad = 0
    for sec in blocks_of(t, limit):
        r = raw(sec, 1)
        ln = struct.unpack_from(">I", r)[0] & 0xFF
        tt, cf, d = block((sec << 8) | ln)
        off, cnt = struct.unpack_from(">HH", d, 8)
        for i in range(cnt):
            b, le, lf, o, c, al = struct.unpack_from(">IBBHHH", d, off + 12 * i)
            nrec += 1
            want = t - 1 if lf == 1 else t
            leaf1 += lf == 1
            leaf0 += lf == 0
            if al != 0 or lf not in (0, 1) or btype(b) != want:
                bad += 1
    ok(nrec > 0 and bad == 0, f"{t:#04x} trie: {nrec} records ({leaf1} leaf, {leaf0} inner) in {'all' if not limit else 'the first %d' % limit} blocks follow the leaf rule, align = 0; {bad} exceptions")

# ---- 0x0C city records: S1 = 24-byte records, +0x00 names a 0x0F block, +0x0C a 0x00 tile
nrec = bad = 0
for sec in blocks_of(0x0C, 200):
    ln = struct.unpack_from(">I", raw(sec, 1))[0] & 0xFF
    tt, cf, d = block((sec << 8) | ln)
    (o0, n0), (o1, n1) = struct.unpack_from(">HH", d, 8), struct.unpack_from(">HH", d, 12)
    if o0 + 8 * n0 != o1:
        bad += 1
    for i in range(n1):
        r = d[o1 + 24 * i: o1 + 24 * i + 24]
        rb, ro, rc, po, pc, tile, toff = struct.unpack_from(">IHHHHIH", r)[:7]
        nrec += 1
        if rb and btype(rb) != 0x0F:
            bad += 1
        if tile and btype(tile) != 0x00:
            bad += 1
ok(nrec > 0 and bad == 0, f"0x0C: {nrec} city records (S1, 24 B) in the first 200 blocks: +0x00 BLOCK_ID is a 0x0F block (road-trie root), +0x0C a 0x00 tile; S0 (8 B) is followed directly by S1; {bad} exceptions")
print("SUMMARY", "FAIL" if fails else "PASS", len(fails), "failed assertions")
sys.exit(1 if fails else 0)
