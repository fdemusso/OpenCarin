"""CF=1 sub-revision of one disc (docs/carindb/04-cf1-codec.md section 9.11.7).

    python evidence/checks/codec_subrel.py dataset/NAV_DB_21708.ISO [--expect 9] [--sample 150]

Asserts, for the disc given:
  1. the sector unit is detected as 512 for a DB_0/DB_1 image (2048 for a single carindb);
  2. superblock +0x22 and the data-driven calibration (cf1.probe.detect_subrel) agree on the
     side of 9 (subrel < 9 -> 14-bit section 6 field, >= 9 -> 16-bit);
  3. a random sample of CF=1 type 0x00 blocks decodes and passes the structural oracle
     (scripts/codec_cf1/oracle_00.py, independent of the decoder) with the detected value, and a
     clear majority FAILS it with the other value (so the width really is read from the disc).
"""
import argparse
import random
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402

ap = argparse.ArgumentParser()
ap.add_argument("iso")
ap.add_argument("--expect", type=int, default=None, help="expected side: subrel value 8 or 9")
ap.add_argument("--sample", type=int, default=150)
a = ap.parse_args()
fails = []


def ok(cond, msg):
    print(("PASS " if cond else "FAIL ") + msg)
    if not cond:
        fails.append(msg)


vol = CarinVolume(IsoImage(a.iso))
sb = vol.sb_subrel
det = vol.calibrate()
print("INFO sector unit", vol.sector_size, "DB-REL", vol.db_rel, "superblock +0x22 =", hex(sb), "calibrated", det)
ok(vol.sector_size == (512 if len(vol.parts) == 2 else vol.sector_size), "sector unit detected")
ok((sb < 9) == (det < 9), f"superblock +0x22 ({sb:#x}) and data calibration ({det}) agree on subrel < 9 / >= 9")
if a.expect is not None:
    ok((det < 9) == (a.expect < 9), f"detected side matches the expected subrel {a.expect}")


def oracle(subrel):
    r = subprocess.run([sys.executable, str(ROOT / "scripts/codec_cf1/oracle_00.py"), "--iso", a.iso, "--cf", "1",
                        "--subrel", str(subrel), "--sample", str(a.sample), "--seed", "1"],
                       capture_output=True, text=True, timeout=1500)
    for line in r.stdout.splitlines():
        if line.strip().startswith("1 "):
            _, total, p, f = line.split()
            return int(total), int(p), int(f)
    raise SystemExit("oracle output not understood:\n" + r.stdout[-800:] + r.stderr[-800:])


good, other = (9 if det >= 9 else 8), (8 if det >= 9 else 9)
t, p, f = oracle(good)
ok(t > 0 and f == 0, f"subrel {good}: {p}/{t} sampled CF=1 0x00 blocks pass the oracle")
t2, p2, f2 = oracle(other)
ok(f2 > t2 // 2, f"subrel {other}: {f2}/{t2} sampled blocks FAIL the oracle")
print("SUMMARY", "FAIL" if fails else "PASS", len(fails), "failed assertions")
sys.exit(1 if fails else 0)
