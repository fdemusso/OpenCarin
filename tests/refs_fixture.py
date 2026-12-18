"""Writes the cases that `refs.rs` (`discverify`) replays against `carin/parser/refs.py`.

Synthetic data only, no disc: random edit maps (some records removed, the others closed up or moved apart) and random
payloads of the four block types that point into a tile. For each case the Python result (bytes and number of notes,
or the ValueError text) goes into the JSON file; the ignored Rust test `matches_python_on_random_edits` compares.

    uv run python tests/refs_fixture.py tools/discverify/target/refs_fixture.json
    cargo test --release --manifest-path tools/discverify/Cargo.toml refs::tests::matches_python_on_random_edits -- --ignored
(another place: set REFS_FIXTURE=path)
"""
import json
import random
import struct
import sys

from carin.parser.house_numbers import run_envelope
from carin.parser.refs import OffsetMap, patch_04, patch_0e, patch_10, patch_17

TABLE = {0x05: 8, 0x42: 24}
TILE, OTHER = 0x4C184F18, 0x4C184E18
rng = random.Random(7)


def make_map():
    n = rng.randint(2, 9)
    base = rng.choice([116 + 4 * rng.randint(0, 40), 2000])
    order = [base + 32 * i for i in range(n)]
    removed = {i for i in range(n) if rng.random() < 0.3}
    new_base = base + rng.choice([0, 0, 64, -32])
    seg_new, new_order, j = {}, [], 0
    for i, o in enumerate(order):
        if rng.random() < 0.15:                       # a new record in front of this one
            new_order.append(None)
            j += 1
        if i in removed:
            seg_new[o] = None
            continue
        if rng.random() < 0.1:
            j += 1                                    # a hole: the run is no longer consecutive
        seg_new[o] = new_base + 32 * j
        new_order.append(o)
        j += 1
    m = OffsetMap(seg_base=base, seg_order=order, seg_new=seg_new,
                  seg_name={o: rng.randint(0, 3) for o in order}, new_seg_base=new_base,
                  new_order=new_order, new_count=len(new_order))
    return m, n


def outcome(f):
    try:
        out, notes = f()
        return {"k": "ok", "out": out.hex(), "n": len(notes)}
    except ValueError as e:
        return {"k": "err", "msg": str(e)}
    except Exception:                                  # KeyError / IndexError / struct.error
        return {"k": "exc"}


def value(f):
    try:
        v = f()
        return {"k": "ok", "v": None if v is None else (list(v) if isinstance(v, tuple) else v)}
    except ValueError as e:
        return {"k": "err", "msg": str(e)}
    except Exception:
        return {"k": "exc"}


def omap_json(m):
    return {"seg_base": m.seg_base, "seg_order": m.seg_order, "seg_new": [[k, v] for k, v in m.seg_new.items()],
            "seg_name": [[k, v] for k, v in m.seg_name.items()], "new_seg_base": m.new_seg_base,
            "new_order": m.new_order, "new_count": m.new_count}


def side():
    if rng.random() < 0.3:
        return None
    a = rng.randint(1, 60)
    return (a, a + rng.randint(0, 20))


def hjson(h):
    return [{"a": x["side_a"], "b": x["side_b"], "s": x["scheme"]} for x in h]


cases = []
for _ in range(400):
    m, n = make_map()
    case = {"map": omap_json(m), "queries": []}
    for _ in range(6):
        off = rng.choice(m.seg_order + [m.seg_base + 5, m.seg_base - 32])
        cnt = rng.randint(1, 4)
        i = (off - m.seg_base) // 32
        if (off - m.seg_base) % 32 == 0 and 0 <= i and i + cnt <= n:
            case["queries"].append({"off": off, "cnt": cnt, "run": value(lambda: m.run(off, cnt)),
                                    "target": value(lambda: m.target(off))})

    # 0x0E block: header, descriptor at +5 (base 8) -> section 2 at +8 (offset, count)
    runs = []
    for _ in range(rng.randint(1, 5)):
        i = rng.randrange(n)
        runs.append((rng.choice([TILE, TILE, OTHER]), m.seg_order[i], rng.randint(1, n - i)))
    e2 = 0x40
    p = bytearray(e2 + 24 * len(runs) + 16)
    struct.pack_into(">HH", p, 8 + 8, e2, len(runs))
    old_h = [{"side_a": side(), "side_b": side(), "scheme": rng.randint(0, 2)} for _ in range(n)]
    new_h = [{"side_a": side(), "side_b": side(), "scheme": rng.randint(0, 2)} for _ in range(m.new_count)]
    houses = rng.random() < 0.5
    for k, (bid, off, cnt) in enumerate(runs):
        b = e2 + 24 * k
        struct.pack_into(">4H", p, b + 8, *(0x7FFF if rng.random() < 0.3 else rng.randint(1, 60) for _ in range(4)))
        struct.pack_into(">IHH", p, b + 16, bid, off, cnt)
        if houses and rng.random() < 0.6:             # make "was" true: store the envelope of the old run
            ev, od = run_envelope(old_h, m.index(off), cnt)
            struct.pack_into(">4H", p, b + 8, *(*(ev or (0x7FFF, 0x7FFF)), *(od or (0x7FFF, 0x7FFF))))
    p = bytes(p)
    case["p0e"] = {"payload": p.hex(), "houses": [hjson(old_h), hjson(new_h)] if houses else None,
                   "res": outcome(lambda: patch_0e(p, TABLE, TILE, m, (old_h, new_h) if houses else None))}

    # 0x10 block: section 4 at descriptor base 8 + 16
    ents = [(rng.choice([TILE, OTHER]), rng.choice(m.seg_order), rng.randint(0, 1)) for _ in range(rng.randint(1, 6))]
    s4 = 0x40
    q = bytearray(s4 + 8 * len(ents) + 8)
    struct.pack_into(">HH", q, 8 + 16, s4, len(ents))
    for k, e in enumerate(ents):
        struct.pack_into(">IHH", q, s4 + 8 * k, *e)
    q = bytes(q)
    case["p10"] = {"payload": q.hex(), "res": outcome(lambda: patch_10(q, TABLE, TILE, m))}

    # 0x17 block: records x, y, idA, idB, offA, offB; the y word before an idA hit carries 0x0D in its top byte
    recs = bytearray()
    for _ in range(rng.randint(1, 5)):
        recs += struct.pack(">IIIIHH", rng.randint(0, 2**31), 0x0D000000 | rng.randint(0, 1 << 20),
                            rng.choice([TILE, OTHER]), rng.choice([TILE, OTHER]),
                            rng.choice(m.seg_order + [0]), rng.choice(m.seg_order + [0]))
    r = bytes(8) + bytes(recs)
    case["p17"] = {"payload": r.hex(), "res": outcome(lambda: patch_17(r, TILE, m))}

    # 0x04 block
    nrec = n if rng.random() < 0.9 else n + 1
    z = bytearray(16 + 10 * nrec + 64)
    struct.pack_into(">HH", z, 8, 0x10, nrec)
    for i in range(nrec):
        struct.pack_into(">5H", z, 0x10 + 10 * i, *(rng.choice([0x7FFF, rng.randint(1, 99)]) for _ in range(4)), rng.randint(0, 2))
    z = bytes(z)
    case["p04"] = {"payload": z.hex(), "res": outcome(lambda: patch_04(z, m))}
    cases.append(case)

json.dump(cases, open(sys.argv[1], "w"))
print(len(cases), "cases")
