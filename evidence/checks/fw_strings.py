"""Evidence check: fixed byte strings occur in a file whose sha256 is pinned.

    python evidence/checks/fw_strings.py FILE SHA256 STRING [STRING ...]

Used for provenance claims (docs/fw/03-firmware-provenance.md): the text must appear in the
raw bytes of FILE (a firmware image or the NAV_SW ISO). Exit 0 only if the sha256 matches and
every STRING is found. Reads the file in 64 MB windows.
"""
import hashlib
import sys


def main(argv) -> int:
    path, want_sha, *needles = argv
    h = hashlib.sha256()
    found = {n: False for n in needles}
    keep = max(len(n) for n in needles) - 1
    tail = b""
    with open(path, "rb") as f:
        while True:
            chunk = f.read(64 << 20)
            if not chunk:
                break
            h.update(chunk)
            buf = tail + chunk
            for n in needles:
                if n.encode("latin-1") in buf:
                    found[n] = True
            tail = buf[-keep:] if keep else b""
    if h.hexdigest() != want_sha:
        print("sha256 mismatch: %s" % h.hexdigest())
        return 1
    for n, ok in found.items():
        print("%s  %r" % ("ok  " if ok else "FAIL", n))
    return 0 if all(found.values()) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
