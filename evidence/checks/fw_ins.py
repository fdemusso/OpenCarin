"""Evidence check for a firmware claim: assert instructions at given file offsets of a real binary.

    python evidence/checks/fw_ins.py BINARY SHA256 'ADDR: mnemonic operands' ...  (or 'ADDR: u32 0x24 0x2c ...' for raw words)

BINARY is a MIPS32 big-endian image (firmware_extracted/V_2_RR_...). ADDR is the hex file
offset (the address used in docs/fw and in 06-objectives-roadmap.md). The check
  1. recomputes the sha256 of BINARY and compares it with SHA256,
  2. disassembles ONE instruction at ADDR with capstone (linear, not Ghidra) and compares
     "mnemonic operands" literally.
Exit 0 only if every assertion holds. It proves the bytes at that address; what the
instruction means for a data field is the claim's own text.
Needs: capstone (uv run --with capstone python ...).
"""
import hashlib
import sys

import capstone


def main(argv) -> int:
    path, want_sha, *asserts = argv
    data = open(path, "rb").read()
    got = hashlib.sha256(data).hexdigest()
    if got != want_sha:
        print("sha256 mismatch: %s" % got)
        return 1
    md = capstone.Cs(capstone.CS_ARCH_MIPS, capstone.CS_MODE_MIPS32 | capstone.CS_MODE_BIG_ENDIAN)
    ok = True
    for a in asserts:
        addr_s, want = a.split(":", 1)
        addr = int(addr_s, 16)
        if want.strip().startswith("u32 "):       # raw big-endian data words, e.g. a jump table
            words = " ".join("0x%x" % int.from_bytes(data[addr + 4 * k:addr + 4 * k + 4], "big")
                             for k in range(len(want.split()) - 1))
            good = words == " ".join(want.split()[1:])
            ok &= good
            print("%s %s  %s" % ("ok  " if good else "FAIL", addr_s, words))
            continue
        ins = next(md.disasm(data[addr:addr + 4], addr), None)
        have = ("%s %s" % (ins.mnemonic, ins.op_str)).strip() if ins else "<none>"
        good = have == want.strip()
        ok &= good
        print("%s %s  %s" % ("ok  " if good else "FAIL", addr_s, have if good else "%s (expected %s)" % (have, want.strip())))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
