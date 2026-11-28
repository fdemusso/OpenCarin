"""Evidence wrapper: scripts/routing/check_04_house_numbers.py only prints, it always exits 0.
This runs it and turns its printed numbers into assertions (03-road-network.md 6.4):

  - every 0x04 block's +0x0C is the BLOCK_ID of a 0x00 tile and no tile has two 0x04 blocks
  - the record count equals the tile's S4 count on every sampled tile (no False in the counter)
  - f4 (numbering scheme) is only 0, 1 or 2; scheme 0 records are all empty
  - the 0x0E S2 even/odd ranges equal the 0x04 envelope for at least 98.0% of the links
Usage: python evidence/checks/assert_house_numbers.py dataset/NAV_DB_21708.ISO
"""
import re
import subprocess
import sys

iso = sys.argv[1]
out = subprocess.run([sys.executable, "scripts/routing/check_04_house_numbers.py", "--iso", iso],
                     capture_output=True, text=True).stdout
print(out)
problems = []
m = re.search(r"0x04 blocks: (\d+) \{'service = 0x00 tile': (\d+), 'duplicate tile': (\d+)\}", out)
if not m or m.group(1) != m.group(2) or m.group(3) != "0":
    problems.append("0x04 -> 0x00 tile link or duplicate tile")
m = re.search(r"record count == tile S4 count: (\{.*\})", out)
if not m or "False" in m.group(1) or "True" not in m.group(1):
    problems.append("record count differs from the tile S4 count")
m = re.search(r"f4 x content: (\[.*\])", out)
if not m:
    problems.append("no f4 line")
else:
    pairs = eval(m.group(1))  # printed list of ((f4, kind), n)
    if any(k[0] not in (0, 1, 2) for k, _ in pairs):
        problems.append("f4 outside 0..2")
    if any(k[0] == 0 and k[1] != "empty" for k, _ in pairs if _):
        problems.append("f4 = 0 record with numbers")
m = re.search(r"agreement: (\d+)/(\d+)", out)
if not m or int(m.group(1)) < 0.98 * int(m.group(2)):
    problems.append("0x0E range vs 0x04 envelope agreement below 98%")
print("PROBLEMS: %s" % problems if problems else "PASS")
sys.exit(1 if problems else 0)
