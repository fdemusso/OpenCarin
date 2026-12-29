"""Evidence check: identity and layout of a CARiN CD given as a raw image (docs/carindb/01-architecture.md 1, 4.1).

    python evidence/checks/cd_layout.py dataset/GBR_IR_13_14.img --cd-id 21462 [--blocks 72065]

Requires, on the disc given:
  raw     every sector of the image is 2352 bytes with a sync pattern, Mode 2, Form 1 (XA submode bit 5 clear)
  iso     PVD system id "CD_<id>_5001" (a CD-i Bridge disc has "CD-RTOS CD-BRIDGE"), volume NAV_DB,
          set CARIN, no CDI directory; BIBLIOGR says CD-ID <id> and DB-REL 34
  unit    one /carindb, no DB_0 / DB_1; the probed sector unit is 2048 and equals the one ABSTRACT names
          (carinet16s2048)
  chain   the block chain covers /carindb from the first to the last sector without a gap; with --blocks
          the block count is that number; COMPRESSION_FLAG is 0 or 1 on every block (no zlib)
  system  0x12, 0x13, 0x07, 0x0B, 0x0A are one-sector CF=0 blocks at sectors 0..4 and there is no other
          block of these types
  0x13    descriptors {0x10,1} {0x1C,1}, section 0 = (1, 34, 0x38, 9, 0x41, 15), section 1 = the constant
          111,111,111 x 1..4, then (1, 1, 34, 0x50, text length, 0) with the length of the text at 0x50
"""
import argparse
import re
import struct
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from carin.parser.iso import CD_SYNC, RAW_CD_SECTOR, CarinVolume, IsoImage  # noqa: E402

fails = []


def ok(cond, msg):
    print(("PASS " if cond else "FAIL ") + msg)
    if not cond:
        fails.append(msg)


def raw_sectors(path):
    """(sector count, sectors without sync, Counter of (mode, file, channel, submode)) of a raw image."""
    n = bad_sync = 0
    kinds = Counter()
    with open(path, "rb") as f:
        while True:
            buf = f.read(2048 * RAW_CD_SECTOR)
            if not buf:
                return n, bad_sync, kinds
            for i in range(0, len(buf), RAW_CD_SECTOR):
                n += 1
                bad_sync += buf[i:i + 12] != CD_SYNC
                kinds[buf[i + 15:i + 19]] += 1


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("image")
    ap.add_argument("--cd-id", required=True)
    ap.add_argument("--blocks", type=int)
    a = ap.parse_args()

    size = Path(a.image).stat().st_size
    n, bad_sync, kinds = raw_sectors(a.image)
    ok(size == n * RAW_CD_SECTOR and not bad_sync, f"{n} sectors of 2352 bytes, {bad_sync} without a sync pattern")
    ok(all(k[0] == 2 and not k[3] & 0x20 for k in kinds),
       "every sector is Mode 2 Form 1; (mode, file, channel, submode): %s" % {tuple(k): c for k, c in kinds.items()})

    img = IsoImage(a.image)
    ok(img.system_id == f"CD_{a.cd_id}_5001" and img.volume_id == "NAV_DB",
       f"PVD system id {img.system_id!r}, volume {img.volume_id!r}, publisher {img.publisher!r}")
    ok(not any(p.upper().startswith("/CDI/") for p in img.files), f"no CDI directory; files {sorted(img.files)}")

    def text(name):
        return next(img.read(f, 0, f.size) for p, f in img.files.items() if p.upper() == name).decode("latin-1")

    bib = text("/BIBLIOGR")
    ok(re.search(r"CD-ID\s*(\d+)", bib).group(1) == a.cd_id and re.search(r"DB-REL\s*(\d+)", bib).group(1) == "34",
       "BIBLIOGR %r" % bib[:60])
    vol = CarinVolume(img)
    unit = int(re.search(r"carinet16s(\d+)", text("/ABSTRACT")).group(1))
    ok(len(vol.parts) == 1 and vol.sector_size == unit == 2048,
       f"one {vol.parts[0].path}, probed unit {vol.sector_size}, ABSTRACT names {unit}")

    blocks = list(vol.walk())
    end, gaps = 0, 0
    for b in blocks:
        gaps += b.sector != end
        end = b.sector + b.length
    ok(not gaps and end * vol.sector_size == vol.parts[0].size,
       f"{len(blocks)} blocks cover {end} sectors = {vol.parts[0].size} bytes, {gaps} gaps, "
       f"longest block {max(b.length for b in blocks)} sectors")
    if a.blocks is not None:
        ok(len(blocks) == a.blocks, f"block count {len(blocks)} == {a.blocks}")
    cf = Counter(b.comp for b in blocks)
    ok(set(cf) == {0, 1}, f"COMPRESSION_FLAG counts {dict(sorted(cf.items()))}, none is 2")
    types = Counter(b.type for b in blocks)
    print("INFO blocks per type", {f"{t:#04x}": c for t, c in sorted(types.items())})
    print("INFO CF=1 type 0x00", sum(b.type == 0 and b.comp == 1 for b in blocks))

    system = [(b.sector, b.type, b.length, b.comp) for b in blocks if b.type in (0x12, 0x13, 0x07, 0x0B, 0x0A)]
    ok(system == [(i, t, 1, 0) for i, t in enumerate((0x12, 0x13, 0x07, 0x0B, 0x0A))],
       "0x12, 0x13, 0x07, 0x0B, 0x0A at sectors 0..4, one sector each, CF 0, no other block of these types")

    d = vol.block(1).payload
    const = struct.unpack_from(">4I", d, 0x1C)
    s1 = struct.unpack_from(">6H", d, 0x2C)
    text13 = d[0x50:d.index(b"\0", 0x50)].decode("latin-1")
    ok(struct.unpack_from(">4H", d, 8) == (0x10, 1, 0x1C, 1)
       and struct.unpack_from(">6H", d, 0x10) == (1, 34, 0x38, 9, 0x41, 15), "0x13 descriptors and section 0")
    ok(const == tuple(111111111 * k for k in (1, 2, 3, 4)), f"0x13 constant {const}")
    ok(s1 == (1, 1, 34, 0x50, len(text13) + 1, 0), f"0x13 section 1 tail {s1}, text {len(text13) + 1} bytes")
    print("INFO", "; ".join(re.sub(r"\s+", " ", x).strip() for x in text13.strip().split("\n")[:4]))
    print("SUMMARY", "FAIL" if fails else "PASS", len(fails), "failed assertions")
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
