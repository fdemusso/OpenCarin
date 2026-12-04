"""Differential fixture for the Rust `Tile00` model and CF=1 encoder (`discverify tile00-relayout`,
`tmc-locations --s12`): real decoded tiles with the Python results, and byte-mutated copies with
what `Tile00.parse` / `build` / `check` / `normalize` / `graph` do with them. The Rust test
`relayout::tests::matches_python_on_mutated_tiles` replays them.

    uv run --with numpy python tools/discverify/tests/tile00_fixture.py dataset/NAV_DB_21708.ISO OUT.json
    TILE_FIXTURE=OUT.json cargo test --release --manifest-path tools/discverify/Cargo.toml -- --ignored mutated_tiles
"""
from __future__ import annotations

import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from carin.parser import cf1  # noqa: E402
from carin.parser.cf1.tile00 import Tile00, TileError  # noqa: E402
from carin.parser.iso import CarinVolume, IsoImage  # noqa: E402


def outcome(d: bytes, table: dict) -> dict:
    """Everything the Rust side must reproduce for one decoded tile."""
    try:
        t = Tile00.parse(d, table)
    except TileError as e:
        return {"p": "err", "msg": str(e)}
    except Exception:  # noqa: BLE001 - struct.error / IndexError: the Rust side panics
        return {"p": "exc"}
    try:
        res = {"p": "ok", "null": t.build() == d, "check": t.check()}
        n = Tile00.parse(d, table)
        n.normalize()
        res["norm_eq"] = n.build() == d
        g0 = t.graph()
        s = Tile00.parse(d, table)
        s.gaps[4] = s.gaps.get(4, b"") + bytes(6)
        grown = s.build()
        gr = Tile00.parse(grown, table).graph()
        gr["gaps"] = g0["gaps"]
        res["shift4_graph_eq"] = gr == g0
        res["shift4_changed"] = grown != d
        return res
    except Exception:  # noqa: BLE001
        return {"p": "ok_then_exc"}


def main(iso: str, out: str, n_tiles: int = 12, n_mut: int = 30) -> None:
    vol = CarinVolume(IsoImage(iso))
    vol.calibrate()
    heads = sorted(((b.sector, b.length) for b in vol.walk() if b.type == 0 and b.comp & 1), key=lambda h: h[1])
    picks = [heads[int(i * (len(heads) - 1) / (n_tiles - 1))] for i in range(n_tiles)]
    rnd = random.Random(11)
    cases, encodes = [], []
    for sector, _length in picks:
        d = vol.block(sector).payload
        cases.append({"d": d.hex(), **outcome(d, vol.layout)})
        for part in ((3,), (3, 4, 7)):
            t = Tile00.parse(d, vol.layout)
            for sec in part:
                t.gaps[sec] = t.gaps.get(sec, b"") + bytes(6)
            grown = t.build()
            enc = cf1.encode_type00(grown, vol.layout, vol.db_rel, vol.subrel)
            encodes.append({"d": grown.hex(), "enc": enc.hex()})
        for _ in range(n_mut):
            b = bytearray(d)
            for _k in range(rnd.choice((1, 1, 2))):
                zone = rnd.choice(("head", "body", "body", "pointers", "tail"))
                if zone == "head":
                    o = rnd.randrange(0, 0x60)
                elif zone == "tail":
                    o = rnd.randrange(max(0, len(b) - 200), len(b))
                elif zone == "pointers":
                    o = rnd.randrange(vol.layout[0x0B], min(len(b), vol.layout[0x0B] + 4000))
                else:
                    o = rnd.randrange(0, len(b))
                if o in (4, 5):                 # BLOCK_TYPE: 1..3 would make a coarse tile, which the Rust model does not port
                    continue
                b[o] = rnd.choice((0, 1, 2, 0xFF, (b[o] + 1) & 0xFF, (b[o] ^ 0x80), rnd.randrange(256)))
            m = bytes(b)
            cases.append({"d": m.hex(), **outcome(m, vol.layout)})
    json.dump({"table": {str(k): v for k, v in vol.layout.items()}, "dbrel": vol.db_rel, "subrel": vol.subrel,
               "cases": cases, "encodes": encodes}, open(out, "w"))
    kinds: dict = {}
    for c in cases:
        k = c["p"] if c["p"] != "err" else "err:" + c["msg"].split(":")[0].split(" ")[0]
        kinds[k] = kinds.get(k, 0) + 1
    print(f"{len(cases)} cases, {len(encodes)} encodes; outcomes {kinds}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
