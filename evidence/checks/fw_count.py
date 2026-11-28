"""Evidence check for a firmware claim: count instructions in a code range of a real MIPS BE binary.

    python evidence/checks/fw_count.py BINARY SHA256 START END REGEX EXPECTED [--list]

Word-by-word disassembly (capstone, not Ghidra) of file offsets START..END (hex) and a count of
the instructions whose text "mnemonic operands" matches REGEX (re.search). Exit 0 if the count
equals EXPECTED and the sha256 of BINARY matches. A sweep over the whole range also decodes data words as
instructions, so a count is an upper bound for 'how many such instructions exist', which is
exactly what a negative claim ('no code does X') needs, and a lower bound for nothing.
Needs: capstone (uv run --with capstone python ...).
"""
import hashlib
import re
import sys

import capstone


def main(argv) -> int:
    path, want_sha, start, end, rx, expected = argv[:6]
    data = open(path, "rb").read()
    got = hashlib.sha256(data).hexdigest()
    if got != want_sha:
        print("sha256 mismatch: %s" % got)
        return 1
    s, e = int(start, 16), int(end, 16)
    md = capstone.Cs(capstone.CS_ARCH_MIPS, capstone.CS_MODE_MIPS32 | capstone.CS_MODE_BIG_ENDIAN)
    hits = []
    for a in range(s, e, 4):        # word by word: capstone stops at the first invalid word otherwise
        for i in md.disasm(data[a:a + 4], a):
            text = ("%s %s" % (i.mnemonic, i.op_str)).strip()
            if re.search(rx, text):
                hits.append((a, text))
    print("%d matches for /%s/ in %s..%s" % (len(hits), rx, start, end))
    if "--list" in argv:
        for a, t in hits:
            print("  %x  %s" % (a, t))
    return 0 if len(hits) == int(expected) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
