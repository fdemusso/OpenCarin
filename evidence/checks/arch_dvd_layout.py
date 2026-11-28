"""Independent check of the DVD block space (docs/carindb/01-architecture.md sections 1.1, 1.2, 2, 3).

Reads DB_0/DB_1 of a DVD-era image with only an ISO 9660 file lookup (carin.parser.iso.IsoImage);
the block walk, header decode, superblock and BLOCK_MAP are parsed here, not by the library.

    python evidence/checks/arch_dvd_layout.py dataset/NAV_DB_21708.ISO [--sample-zlib N]

Groups (every assertion is printed, exit 1 if any failed):
  W  window rule: DB_1 starts at virtual sector 0x400000; DB_0 + hole + DB_1 form one sector space
  C  block chain: BLOCK_ID >> 8 equals the sector the block sits at; the chain covers both files
     with no gap other than the 2 GiB alignment hole
  H  header: length >= 1, flags {0,1,2}, zlib blocks inflate to usize * 512 - 8 bytes
  S  superblock: type 0x12, S0 {0x60,1}, +0x1A DB-REL, +0x22 subrel, RST at +0x28/+0x2A,
     BLOCK_TYPE_LIST, RECORD_SIZE_TABLE ids, BLOCK_MAP entries vs the blocks they name
The expected counts are those of DVD 21708 (CD-ID 21708); pass --no-counts to skip them on others.
"""
import argparse
import random
import struct
import sys
import zlib
from collections import Counter
from pathlib import Path

# RECORD_SIZE_TABLE as printed in docs/carindb/01-architecture.md section 3.2 (DVD 21708, DB-REL 34)
DOC_RST = {0x01: 0x0C, 0x02: 0x10, 0x03: 0x08, 0x04: 0x1C, 0x05: 0x08, 0x06: 0x10, 0x07: 0x08, 0x08: 0x20, 0x09: 0x1A, 0x0A: 0x06, 0x0B: 0x74, 0x0C: 0x06, 0x0D: 0x04, 0x0E: 0x30, 0x0F: 0x08, 0x10: 0x08, 0x11: 0x3C, 0x12: 0x04, 0x13: 0x06, 0x14: 0x08, 0x15: 0x06, 0x16: 0x06, 0x17: 0x0174, 0x18: 0x1C, 0x19: 0x0160, 0x1A: 0x0C, 0x1B: 0x60, 0x1C: 0x54, 0x1D: 0x04, 0x1E: 0x08, 0x1F: 0x18, 0x20: 0x38, 0x21: 0x10, 0x22: 0x04, 0x23: 0x04, 0x24: 0x04, 0x25: 0x14, 0x26: 0x04, 0x27: 0x08, 0x28: 0x0C, 0x29: 0x0C, 0x2A: 0x04, 0x2B: 0x30, 0x2C: 0x08, 0x2D: 0x08, 0x2E: 0x20, 0x2F: 0x28, 0x30: 0x0C, 0x31: 0x08, 0x32: 0x1C, 0x33: 0x20, 0x34: 0x10, 0x35: 0x08, 0x36: 0x10, 0x37: 0x0A, 0x38: 0x04, 0x39: 0x04, 0x3A: 0x14, 0x3B: 0x04, 0x3C: 0x10, 0x3D: 0x34, 0x3E: 0x14, 0x3F: 0x18, 0x40: 0x0A, 0x41: 0x06, 0x42: 0x18, 0x43: 0x1C, 0x44: 0x04, 0x45: 0x10, 0x46: 0x64, 0x47: 0x10, 0x48: 0x04, 0x49: 0x04, 0x4A: 0x08, 0x4B: 0x14, 0x4C: 0x08, 0x4D: 0x0C, 0x4E: 0x1C, 0x4F: 0x04, 0x50: 0x10, 0x51: 0x28, 0x52: 0x10, 0x53: 0x04, 0x54: 0x04, 0x55: 0x08, 0x56: 0x18, 0x57: 0x0C, 0x58: 0x04, 0x59: 0x04, 0x5A: 0x02, 0x8A: 0x01, 0x97: 0x10, 0x9D: 0x16}

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.iso import IsoImage  # noqa: E402

ap = argparse.ArgumentParser()
ap.add_argument("iso")
ap.add_argument("--sample-zlib", type=int, default=0, help="inflate only N random zlib blocks (0 = all)")
ap.add_argument("--no-counts", action="store_true")
a = ap.parse_args()

img = IsoImage(a.iso)
files = [img.files["/DB/DB_0"], img.files["/DB/DB_1"]]
WINDOW = 0x400000
fails = []


def ok(group, cond, msg):
    print(("PASS " if cond else "FAIL ") + group + " " + msg)
    if not cond:
        fails.append(group + " " + msg)


isosize = Path(a.iso).stat().st_size
ok("W", isosize % 2048 == 0, f"image size {isosize} is a whole number of 2048-byte ISO sectors ({isosize // 2048})")

blocks = {}  # virtual sector -> (length, type, cf, us)
for idx, f in enumerate(files):
    nsec = f.size // 512
    ok("W", f.size % 512 == 0, f"{f.path} size {f.size} is a multiple of 512")
    s = 0
    first = None
    chunk_start, buf = -1, b""
    while s < nsec:
        pos = s * 512
        if not (chunk_start <= pos and pos + 8 <= chunk_start + len(buf)):
            chunk_start = pos
            buf = img.read(f, chunk_start, 1 << 20)
        h = buf[pos - chunk_start: pos - chunk_start + 8]
        bid, bt, cf, us = struct.unpack(">IHBB", h)
        v = idx * WINDOW + s
        length = bid & 0xFF
        if v == 0:
            length = 2  # the root declares length 1 but spans 2 sectors (section 3.1)
        if (bid >> 8) != v or length == 0:
            ok("C", False, f"{f.path} sector {s:#x}: BLOCK_ID {bid:#010x} does not name virtual sector {v:#x}")
            break
        if first is None:
            first = bid
        blocks[v] = (length, bt, cf, us)
        s += length
    ok("C", s == nsec, f"{f.path}: chain ends exactly at the end of the file ({s} / {nsec} sectors)")
    if idx == 1:
        ok("W", first == 0x4000002B, f"first block of DB_1 has BLOCK_ID {first:#x} (expect 0x4000002B)")
n0 = files[0].size // 512
ok("W", n0 == 4194199 and WINDOW - n0 == 105, f"DB_0 holds {n0} sectors (last {n0 - 1}); {WINDOW - n0} sectors of the window are absent ({n0:#x}..0x3FFFFF)")
last1 = WINDOW + files[1].size // 512 - 1
ok("W", last1 == 6489786, f"DB_1 last virtual sector {last1} == 6,489,786 ({last1:#x})")

n = len(blocks)
cfc = Counter(v[2] for v in blocks.values())
ok("H", set(cfc) <= {0, 1, 2}, f"COMPRESSION_FLAG values {sorted(cfc)}")
ok("H", all(v[0] >= 1 for v in blocks.values()), "every block has length >= 1")
print("INFO max length", max(v[0] for v in blocks.values()), "max usize", max(v[3] for v in blocks.values()))
types = Counter(v[1] for v in blocks.values())
ok("H", 0x05 not in types, "no block of type 0x05")
cf1_types = sorted({v[1] for v in blocks.values() if v[2] == 1})
ok("H", cf1_types == [0x00, 0x0E, 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E], f"CF=1 occurs only in types {[hex(t) for t in cf1_types]}")
cf1_n = Counter(v[1] for v in blocks.values() if v[2] == 1)
print("INFO CF=1 blocks per type", {hex(t): n for t, n in sorted(cf1_n.items())})
ok("H", cf1_n[0] == 86107 and cf1_n[0x14] == 186 and cf1_n[0x15] == 1446 and cf1_n[0x16] == 7719 and cf1_n[0x1C] == 318
   and cf1_n[0x1D] == 80 and cf1_n[0x1E] == 14, "CF=1 block counts match the oracle tables of 04 (86,107 0x00; 186/1,446/7,719/318/80/14 for 0x14/0x15/0x16/0x1C/0x1D/0x1E)")
if not a.no_counts:
    ok("C", n == 315095, f"block count {n} == 315095")
    ok("H", dict(cfc) == {0: 24806, 1: 96433, 2: 193856}, f"COMPRESSION_FLAG counts {dict(cfc)}")
    expect = {0x12: 1, 0x13: 1, 0x07: 1, 0x0B: 2, 0x0A: 2, 0x0D: 10, 0x0C: 4537, 0x0F: 1661, 0x0E: 74247,
              0x11: 921, 0x10: 9518, 0x08: 117, 0x09: 13348, 0x06: 2688, 0x00: 91756, 0x04: 80825,
              0x03: 6740, 0x02: 3580, 0x01: 2710, 0x16: 14661, 0x15: 4511, 0x1C: 1461, 0x14: 358,
              0x1D: 172, 0x1E: 53, 0x18: 13, 0x17: 920, 0x1B: 1, 0x1A: 1, 0x19: 279}
    ok("H", dict(types) == expect, "per-type block counts equal the table of section 1.2")


def read_virtual(v, cnt):
    i, loc = divmod(v, WINDOW)
    return img.read(files[i], loc * 512, cnt * 512)


z = [(v, b) for v, b in blocks.items() if b[2] == 2]
if a.sample_zlib:
    random.seed(1)
    z = random.sample(z, a.sample_zlib)
badz = 0
for v, (length, bt, cf, us) in z:
    raw = read_virtual(v, length)
    try:
        d = zlib.decompress(raw[8:])
        if len(d) != us * 512 - 8 or raw[8] != 0x78:
            badz += 1
    except Exception:
        badz += 1
ok("H", badz == 0, f"{len(z) - badz}/{len(z)} zlib blocks (CF=2) inflate to usize*512-8 bytes")

sb = read_virtual(0, 2)
bid, bt, cf, us = struct.unpack_from(">IHBB", sb)
ok("S", (bid, bt, cf, us) == (1, 0x12, 0, 0), f"root header {bid:#x} type {bt:#x} cf {cf} usize {us}")
ok("S", struct.unpack_from(">HH", sb, 8) == (0x60, 1), "SECTION_DESCRIPTOR[0] = {0x60, 1}")
dbrel = struct.unpack_from(">H", sb, 0x1A)[0]
subrel = struct.unpack_from(">H", sb, 0x22)[0]
print("INFO DB-REL (+0x1A) =", dbrel, "; +0x22 =", hex(subrel))
ok("S", dbrel == 34 and subrel == 0x60, "+0x1A = 34 (DB-REL) and +0x22 = 0x0060")
rst_off, rst_cnt = struct.unpack_from(">HH", sb, 0x28)
ok("S", (rst_off, rst_cnt) == (0xA6, 0x5D), "RECORD_SIZE_TABLE descriptor at +0x28/+0x2A = {0xA6, 93}")
rst = dict(struct.unpack_from(">HH", sb, rst_off + 4 * i) for i in range(rst_cnt))
ids = [struct.unpack_from(">H", sb, rst_off + 4 * i)[0] for i in range(rst_cnt)]
ok("S", ids == list(range(1, 0x5B)) + [0x8A, 0x97, 0x9D], "RST ids are 0x01..0x5A then 0x8A, 0x97, 0x9D")
ok("S", (rst[0x08], rst[0x09], rst[0x0B], rst[0x40], rst[0x46], rst[0x17], rst[0x9D]) ==
   (0x20, 0x1A, 0x74, 10, 0x64, 0x174, 0x16), "RST spot values T[0x08]=32 T[0x09]=26 T[0x0B]=116 T[0x40]=10 "
   "T[0x46]=100 T[0x17]=0x174 T[0x9D]=22")
ok("S", rst == DOC_RST, "all 93 RECORD_SIZE_TABLE values equal the table printed in section 3.2" +
   ("" if rst == DOC_RST else " (differences: %s)" % {k: (rst.get(k), DOC_RST.get(k)) for k in set(rst) | set(DOC_RST) if rst.get(k) != DOC_RST.get(k)}))
tl = [struct.unpack_from(">H", sb, 0x68 + 2 * i)[0] for i in range(30)]
ok("S", tl == [t for t in range(0x1F) if t != 5], "BLOCK_TYPE_LIST = 0x00..0x1E without 0x05 (30 x u16 at 0x68)")
ok("S", struct.unpack_from(">I", sb, 0x60)[0] == 0x304, "S0 record BLOCK_ID = 0x304 (the 0x07 block)")
mo, mc = struct.unpack_from(">HH", sb, 0x4C)
ok("S", (mo, mc) == (0x21C, 25), "BLOCK_MAP descriptor at +0x4C = {0x21C, 25}")
bm_ok, bm_types = True, set()
for i in range(mc):
    t, z0, idxb, first, last = struct.unpack_from(">HHIII", sb, mo + 16 * i)
    bm_types.add(t)
    for b in (first, last):
        blk = blocks.get(b >> 8)
        if blk is None or blk[1] != t or (blk[0] != (b & 0xFF) and t != 0x12):
            bm_ok = False
            print("  BLOCK_MAP mismatch", hex(t), hex(b))
    if idxb:
        blk = blocks.get(idxb >> 8)
        if blk is None or blk[1] != 0x08:
            bm_ok = False
            print("  BLOCK_MAP index is not a 0x08 block", hex(t), hex(idxb))
with_index = sorted(struct.unpack_from(">H", sb, mo + 16 * i)[0] for i in range(mc) if struct.unpack_from(">I", sb, mo + 16 * i + 4)[0])
ok("S", with_index == sorted([0, 1, 2, 3, 6, 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E]), "BLOCK_MAP index field is non-zero exactly for types 0x00-0x03, 0x06, 0x14-0x16, 0x1C-0x1E: %s" % [hex(t) for t in with_index])
K = 2e9 / 360
def box(o):
    x0, y0, x1, y1 = struct.unpack_from(">4I", sb, o)
    return (x0 / K - 30, y0 / K, x1 / K - 30, y1 / K)
A, B = box(0x34), box(0x50)
print("INFO coverage A", [round(v, 2) for v in A], "B", [round(v, 2) for v in B])
ok("S", all(abs(u - v) < 0.01 for u, v in zip(A, (-28.83, 27.64, 135.14, 70.48))), "coverage box A at +0x34 = SW(-28.83, 27.64) NE(135.14, 70.48) in degrees")
ok("S", all(abs(u - v) < 0.01 for u, v in zip(B, (-28.83, 27.64, 18.86, 60.83))), "coverage box B at +0x50 = SW(-28.83, 27.64) NE(18.86, 60.83) in degrees")
ok("S", bm_ok and len(bm_types) == 25, "BLOCK_MAP: 25 types, first/last BLOCK_ID name blocks of that type; index field names a 0x08 block")
ok("S", bm_types <= set(types), "every BLOCK_MAP type is present on the disc")
print("SUMMARY", "FAIL" if fails else "PASS", len(fails), "failed assertions")
sys.exit(1 if fails else 0)
