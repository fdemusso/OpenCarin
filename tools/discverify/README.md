# discverify

Fast, low-memory Rust ports of the disc-scanning checks of the evidence registry. Each subcommand
is a one-to-one port of a Python check: same assertions, same printed numbers, exit code 0 on
pass, 1 when an assertion fails (or the check hits a malformed block), 2 on usage / I/O errors.
Python reference and Rust output were compared line by line on DVD 21708.

    cargo build --release --manifest-path tools/discverify/Cargo.toml
    discverify layout        dataset/NAV_DB_21708.ISO [--sample-zlib N] [--no-counts]   # arch_dvd_layout.py
    discverify system-blocks dataset/NAV_DB_21708.ISO                                   # arch_system_blocks.py
    discverify frame-poi     dataset/NAV_DB_21708.ISO [--max-poi-blocks N]              # geo_frame_poi.py
    discverify tmc-index     [--iso dataset/NAV_DB_21708.ISO] [--geometry]              # tools/verify/check_tmc_index.py
    discverify subrel        dataset/NAV_DB_21708.ISO [--expect 9] [--sample 150]       # codec_subrel.py (+ oracle_type00.py)

    discverify oracle-type00 [--iso PATH ...] [--cf 0,1,2] [--subrel N] [--sample N --seed S]  # tools/verify/oracle_type00.py
    discverify road-0e-links dataset/NAV_DB_21708.ISO [--stride 400]                    # road_0e_links.py
    discverify house-numbers dataset/NAV_DB_21708.ISO [--links 60] [--seed 5]           # assert_house_numbers.py + check_house_numbers.py

    discverify oracle-scale-layers [--iso PATH ...] [--cf 0,1,2] [--types 0x14,..]      # tools/verify/oracle_scale_layers.py
    discverify tmc-locations dataset/NAV_DB_21708.ISO [--s12 --stride 100]              # tools/verify/check_tmc_locations.py
    discverify tile00-relayout dataset/NAV_DB_21708.ISO [--n 40] [--sector HEX ...]      # tools/verify/check_tile00_relayout.py
    discverify country-s2    dataset/NAV_DB_21708.ISO [--vs OTHER.ISO]                   # 0x07 SECTION_2 vs the 0x0A country records (no Python reference)
    discverify editions      dataset/NAV_DB_21708.ISO dataset/High_2019_WE_SC_SL.bin     # superblock, 0x07 and block types of two editions: common vs different (no Python reference)
    discverify poi-patch     dataset/NAV_DB_21708.ISO [--expect patched|original]        # was the 0x06 layer changed after mastering? (no Python reference)

`PORTING.md` lists, per check, the claims that use the Python version and the replacement `cmd`.

## How it works

- The ISO is memory-mapped read-only (`memmap2`); nothing is copied or collected beyond small
  per-check tables. DB_0 and DB_1 are one virtual 512-byte sector space (window 0x400000).
- Mapped pages count towards the Windows working set until trimmed. `Disc::raw` empties the
  working set every 256 MiB of reads (`K32EmptyWorkingSet`, no-op elsewhere), so the resident size
  stays near 300 MB for a full pass over the 3.3 GB of DB files (see numbers below).
- `iso.rs` is adapted from `carindb-rs/src/iso.rs`, `cf1.rs` is a copy of `carindb-rs/src/cf1.rs`
  (CF=1 decoder) with two additions for the oracle (dec_text ranges, bit reader position).
  `carindb-rs/` itself is untouched.
- zlib uses flate2 with the pure-Rust `zlib-rs` backend. `layout` inflates 193,856 blocks on two
  threads (the only multithreading; no rayon).
- Panics inside a check are caught in `main` and reported as `FAIL check crashed`, exit 1, where
  Python would have died with a traceback.

## Measured on DVD 21708 (Windows 11, warm file cache)

Wall time and peak working set (OS peak), Python 3.14 vs this crate. Python figures are the
parent process only; `subrel` Python additionally spawns the oracle with 8 worker processes.

| check | Python | Rust |
|---|---|---|
| layout | 12.1 s, 84 MB | 10.7 s, 303 MB (inflate-bound; two threads) |
| system-blocks | 3.3 s, 44 MB | 0.8 s, 268 MB |
| frame-poi | 159.7 s, 26 MB | 2.0 s, 265 MB |
| tmc-index | 5.1 s, 109 MB | 0.7 s, 265 MB |
| tmc-index --geometry | 185.6 s, 411 MB | 1.9 s, 265 MB |
| subrel (150 sample) | 8.5 s + 8 workers | 1.2 s, 265 MB |
| subrel --sample 0 (all 86,107 CF=1 0x00 blocks, x2 candidates) | not run in Python | 30.5 s, 266 MB |

Second batch (same machine; Python peak memory is the sampled sum over the process and its direct
children, so it can miss short spikes):

| check | Python | Rust |
|---|---|---|
| oracle-type00 --iso 21708 (858 CF=0, 86,107 CF=1, 4,791 CF=2) | 577.6 s with `-j 4` (452 s with the default 8 workers in the registry run) | 14 s, 245 MB working set |
| road-0e-links --stride 2000 | 251.8 s, 75 MB | 2.3 s, 171 MB working set |
| house-numbers | 77.7 s, **10.1 GB** (peak) | 3.5 s, 398 MB working set |

All three print identical numbers and the same verdict as the Python on DVD 21708: oracle 858/858,
86,107/86,107, 4,791/4,791; road `{'blocks': 38, 'links': 28946, ..., 'names': 30680, 'name_bad': 0}`
PASS; house-numbers 80,825 blocks, 0 duplicates, 29,140/29,496 = 98.8% PASS. A negative control
(`oracle-type00 --cf 0,1,2 --subrel 8 --sample 300 --seed 3`) gives the same per-check failure counts
as the Python (names 297, p17_mono 176, p17_s1 296, p18 133, pad 296, s4_ptr 297, s56_s4 265, text 298).

Third batch (the last three Python checks of 40-50 s; same machine, warm cache, one run each; memory not measured):

| check | Python | Rust |
|---|---|---|
| oracle-scale-layers --iso 21708 (all CF, 6 types) | 63.0 s | 7.4 s |
| oracle-scale-layers --iso 21734 | 46 s (registry run) | 8.4 s |
| tmc-locations 21708 | 8.9 s | 1.0 s |
| tmc-locations 21708 --s12 --stride 100 | 44.9 s | 2.0 s |
| tile00-relayout 21708 --n 40 | 53.1 s | 2.7 s |

All three print the same lines as the Python on DVD 21708 and 21734 (line endings aside), also on wider runs
(`tmc-locations --s12 --stride 29`, `tile00-relayout --n 120`); see the end of PORTING.md for the full list.

Private (committed) memory of the Rust process stays below 70 MB in every run; the working set
figures above are file-backed mapped pages that the OS can drop at any time.

## Notes on faithfulness

- `layout --sample-zlib N`: Python used `random.sample` with seed 1; the Rust sample is a
  deterministic xorshift selection, so the sampled set differs. The default (all blocks) is identical.
- `subrel`: replaces the Python subprocess. `oracle00.rs` ports `check()` of
  `tools/verify/oracle_type00.py` (all checks including the CF=1 `text` and `pad` ones) and
  `pyrandom.rs` reproduces CPython's `random.Random(1).sample`, so the same 150 blocks are chosen.
  The per-check failure counts for subrel 8 equal the Python oracle's (names 149, p17_mono 95,
  p17_s1 149, p18 78, pad 148, s4_ptr 149, s56_s4 133, text 148).
- `oracle-type00` reuses `oracle00::check` (the same code `subrel` runs) and adds the CF=0 / CF=2 qualification
  and the Python driver output. Single threaded; no `--dump18`. See PORTING.md for the small output differences.
- `house-numbers` does not keep the 25 million 0x04 records the Python keeps in memory (10 GB); it remembers
  the sector of each tile's 0x04 block and decodes the few blocks it needs again. Python slice semantics
  (negative start indexes) are reproduced in the envelope computation.
- `tmc-index --geometry`: tiles are decoded once, grouped by tile, instead of being cached in a
  dict (the Python cache grows to 400 MB). Records are replayed in Python's order so the fit sums
  are accumulated in the same order. It prints one extra line with the calibrated subrel.
- In `--geometry`, an undecodable CF=1 tile counts as "not a decodable 0x00 tile" (Python only
  swallows `Cf1Error`; any other exception would abort the Python run).

- `oracle-scale-layers`: one Python-compatible fixture test, below. `--candidate` and `-j` are accepted and ignored.
- `tmc-locations`: DVD images only. `tile00.rs` is a port of `Tile00` (`parse`, `build`, `check`, `normalize`, `graph`,
  `polyline`) with node and segment identity as indices; every `TileError` keeps the Python text. Coarse tiles
  (BLOCK_TYPE 0x01-0x03) are not ported. `enc00.rs` is `encode_type00` with `choose_words` / `enc_text`, bit for bit.
- `tile00-relayout`: no `--coarse`, no `--index`.

## Tests

`cargo test` runs 62 unit tests on synthetic data (S2 link decoding, run and parity rules, house-number
envelope and assertions, per-check tally, block chain walker, RST table, chain
reconstruction, regression fit, tile frame, structural oracle, MT19937 sampling against CPython
reference values, name matching, haversine, report exit code, zlib padding). None needs the dataset.

Two ignored tests replay Python results on byte-mutated blocks, so the failure branches are compared as well as the passing ones:

    uv run --with numpy python tools/discverify/tests/scale_oracle_fixture.py dataset/NAV_DB_21708.ISO OUT.json
    SCALE_FIXTURE=OUT.json cargo test --release -- --ignored mutated_blocks
    uv run --with numpy python tools/discverify/tests/tile00_fixture.py dataset/NAV_DB_21708.ISO OUT.json
    TILE_FIXTURE=OUT.json cargo test --release -- --ignored mutated_tiles

## Per-disc expected values

layout, system-blocks and rame-poi assert disc-specific numbers (sector and block counts, the 0x07 category order, POI record counts). They read the CD-ID from the image's /ABSTRACT and take the expected values from src/profile.rs (21708, 21734, 21729, 21730 and 21735). An unknown CD-ID fails the P assertion; add a profile with the measured values to support another DVD.

The profile also holds what depends on the country list (`SystemExpect`: BLOCK_IDs of the two `0x0A` blocks, records per
`0x0B` block, records of `0x07` SECTION_2, the countries with `+0x26` set) and coverage box B. `system-blocks` and
`tmc-index` used to have the values of 21708 as literals and crashed on the Eastern Europe discs, whose second `0x0A`
block is at sector 14; 21708 and 21734 keep the literals (unit test `reference_discs_keep_the_former_literals`), and a disc
without a profile is still read with the values of 21708.

The profile of 21735 describes one image, `HIGH_2019_13092018_POI_20210715.iso`, which was changed after mastering
(ARCH-0105): `layout`, `system-blocks` and `frame-poi` pass on it with 33,456 zero links and category 48 missing from
the `0x07` list, and would fail on an unmodified 21735.

### A rule that a disc breaks in a known place: `--expect-fail`

`oracle-scale-layers`, `spatial-index` and `tmc-locations` take `--expect-fail NAME=N` (repeatable). The check then passes only
if exactly the named failures are found, each N times: one more, one less or another one fails it. Nothing changes without
the option. The registry uses it to pin measured exceptions on 21730 and 21735:

    discverify oracle-scale-layers --iso dataset/NAV_DB_21730.ISO --expect-fail s3_geo=2
    discverify tmc-locations dataset/NAV_DB_21730.ISO --s12 --stride 100 --expect-fail "code not in table=1726"

When these checks fail they also say where: the `0x09` nodes with another item side than expected, and the unresolved TMC codes
per table.

`lint --pointers` judges the block chain, the pointers and the reachability only. The census is printed but not judged and the
other subcommands are not run; they have their own claims.

### `poi-patch`

Prints, for any DVD, the volume descriptor (is it by UltraISO?), the blocks after the last `0x19` block, and the two pointers to
the `0x06` layer (BLOCK_MAP index, `0x07` layer record 1), then compares the records of the two layers they name. Three signs
say that a POI layer was added after mastering: `0x06` blocks after the last `0x19` block, two different grids, and an added
layer that holds every record of the old one and more. `--expect patched` or `--expect original` asserts them; the
discs with a profile are also checked against its numbers. It was not run on 21708 and 21734 (not available to its author):

    discverify poi-patch dataset/High_2019_WE_SC_SL.bin      # decides ARCH-0107
