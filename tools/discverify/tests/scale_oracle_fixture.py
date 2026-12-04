"""Differential fixture for `discverify oracle-scale-layers`: decoded scale-layer blocks (plain and
with random byte mutations) together with the failures the Python oracle reports for each. The Rust
test `oracle_scale::tests::matches_python_on_mutated_blocks` replays them.

    uv run --with numpy python tools/discverify/tests/scale_oracle_fixture.py dataset/NAV_DB_21708.ISO OUT.json
    SCALE_FIXTURE=OUT.json cargo test --release --manifest-path tools/discverify/Cargo.toml -- --ignored mutated
"""
from __future__ import annotations

import json
import random
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools" / "verify"))

import oracle_scale_layers as osl  # noqa: E402
from carin.parser import cf1  # noqa: E402
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402


def main(iso: str, out: str, n_blocks: int = 90, n_mut: int = 8) -> None:
    vol = CarinVolume(IsoImage(iso))
    vol.calibrate()
    blocks = [(b.sector, b.type, b.comp, b.length) for b in vol.walk() if b.type in osl.TYPES]
    disc = osl.disc_range(vol, blocks)
    rnd = random.Random(7)
    pick = [b for b in rnd.sample(blocks, n_blocks)]
    cases = []
    for sector, _t, cf, length in pick:
        raw = vol.read_sectors(sector, length)
        if cf == 0:
            d = raw
        elif cf == 2:
            d = raw[:8] + zlib.decompress(raw[8:])
        else:
            d = bytes(cf1.decode_ctx(raw, vol.layout, vol.db_rel, vol.subrel, vol.sector_size).dst)
        base = vol.layout[0x05]
        for m in range(n_mut + 1):
            b = bytearray(d)
            if m:
                for _ in range(rnd.choice((1, 1, 2, 3))):
                    zone = rnd.choice(("head", "desc", "body", "body", "tail"))
                    if zone == "head":
                        o = rnd.randrange(0, min(len(b), 0x40))
                    elif zone == "desc":
                        o = base + rnd.randrange(0, 24)
                    elif zone == "tail":
                        o = rnd.randrange(max(0, len(b) - 64), len(b))
                    else:
                        o = rnd.randrange(0, min(len(b), 6000))
                    b[o] = rnd.choice((0, 1, 0xFF, rnd.randrange(256)))
            data = bytes(b)
            try:
                fails = osl.check(data, vol.layout, disc, vol.db_rel, legacy=True)
                legacy = next((f[2] for f in fails if f[0] == "_legacy_eu"), None)
                fails = [list(f) for f in fails if f[0] != "_legacy_eu"]
            except Exception:  # noqa: BLE001 - the Rust side reports a crash as one failure
                fails, legacy = None, None
            cases.append({"d": data.hex(), "fails": fails, "legacy": legacy})
    json.dump({"table": {str(k): v for k, v in vol.layout.items()}, "disc": list(disc),
               "dbrel": vol.db_rel, "cases": cases}, open(out, "w"))
    bad = sum(1 for c in cases if c["fails"])
    crashed = sum(1 for c in cases if c["fails"] is None)
    print(f"{len(cases)} cases, {bad} with failures, {crashed} where the Python raised")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
