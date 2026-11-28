# Audit: architecture, geo, codec (seed run)

Seeded from `docs/carindb/01-architecture.md`, `02-geo.md`, `04-cf1-codec.md` and sections 1-3 of
`06-objectives-roadmap.md`. The seed run used **DVD CD-ID 21708 only** (`NAV_DB_21708.ISO`); DVD 21734
(`High_2019_WE_SC_SL.bin`) is local and was covered later (see `DISC-COVERAGE.md`). The CDs and the contributor discs are not available in this checkout, so every claim that
the docs state for them carries `external` evidence (never `verified`) or is `partial`.

Counts: `architecture.toml` 52 claims, `geo.toml` 31, `codec.toml` 22 (105 in total).

| status | architecture | geo | codec |
|---|---:|---:|---:|
| verified | 33 | 14 | 6 |
| partial | 13 | 11 | 12 |
| hypothesis | 1 | 3 | 0 |
| unknown | 3 | 2 | 3 |
| refuted | 2 | 1 | 1 |

New re-runnable checks added under `evidence/checks/` (independent of the library: they parse the
bytes with `zlib` and `struct`, only the ISO 9660 file lookup comes from `carin.parser.iso`):

- `arch_dvd_layout.py` - virtual sector space, block chain, header, CF counts, zlib inflate size,
  superblock fields, RECORD_SIZE_TABLE (all 93 values against the doc), BLOCK_MAP, coverage boxes.
- `arch_system_blocks.py` - 0x13, 0x07 header/root square/layer parameters, 0x0B, 0x0A country
  records, trie leaf rule of 0x0D/0x0F/0x11, 0x0C city records.
- `geo_frame_poi.py` - coordinate frame against 19 cities, 0x06 -> 0x10 position and POI_ID link
  on all 2,048,403 records, local scale 64, 0x07 category list = categories in use.
- `codec_subrel.py` - sub-revision calibration and a wrong-width negative control on 150 sampled tiles.

Existing scripts that were run and passed (exit 0) on 21708: `tools/verify/check_spatial_index.py`,
`tools/verify/check_tmc_index.py` (with and without `--geometry`), `check_tmc_locations.py`,
`check_carinet.py` (on the DVD's own `/CARINET`), `oracle_type00.py` (all 91,756 `0x00` tiles),
`oracle_scale_layers.py` (all six types, every CF), `oracle_type0e.py` and `oracle_encode_type0e.py` (10 sampled
blocks each), `check_tile00_relayout.py` (40 sampled tiles), and the whole `tests/` suite (120 passed;
these tests are synthetic and are only attached as supporting evidence, never as the proof of a disc fact).

## Claims without a re-runnable proof

Claim IDs with no `check` evidence, and what check would prove them.

| ID | status | what would prove it |
|---|---|---|
| ARCH-0015 | hypothesis | Ghidra evidence entries (binary sha256 + address) for `rpmod` `01b122` / `01af8a` and the RR `db_bh_read` superblock read; the claim is also in tension with RR reading `+0x22` |
| ARCH-0019 | unknown | meaning of the 111,111,111 x 1..4 constant: needs a firmware reader of `0x13` section 1 or a disc where it differs |
| ARCH-0038 | unknown | bit-level decode of `0x17` `+0x02`/`+0x05`: correlate with the published TMC location table (type / class / subtype) |
| ARCH-0044 | unknown | a firmware reader of `0x19`/`0x1A`/`0x1B`; negative result only |
| ARCH-0048 | refuted | none needed; recount which RST ids are referenced by any decoder / record reader |
| ARCH-0049 | partial | hardware test on a CNI1; a check cannot be automated. Record the tile move as a documented procedure with the CNI1 result |
| ARCH-0050 | partial | same; the generator scripts (`local/tools/build_attempt25*.py`) are not in the repo |
| ARCH-0051 | partial | same; also needs `CD-ID 2952` image |
| GEO-0005 | partial | script: take tiles of the `0x06` layer, filter non-empty ones, print min/max lon/lat and the Canary clusters (`geo_frame_poi.py` already reads every `0x06` block) |
| GEO-0016 | hypothesis | RR evidence entry (`dbq` `0x5478`/`0x5508`); the unit of the scale is unknown |
| GEO-0019 | partial | run `check_spatial_index.py --iso dataset/NAV_DB_21734.ISO` once the DVD is available |
| GEO-0020 | partial | run the same script on CD-ID 2952 / 21594 (`--iso` accepts a bare `carindb`) |
| GEO-0024 | partial | run a 0x06 record check on CD-ID 2952 (extend `geo_frame_poi.py`; it hardcodes 28-byte records) |
| GEO-0028 | hypothesis | `compare_scale_layers.py` only prints; a check needs an overlay test against OSM water/forest polygons |
| GEO-0029 | hypothesis | rendering experiment, not a byte-level fact; keep as design guidance |
| GEO-0031 | partial | scripted OSM comparison with a pinned extract and CD-ID 21594 |
| CODEC-0007 | unknown | firmware reader or a disc with a different trailing bit |
| CODEC-0010 | unknown | firmware reader of S2 `+0x0E`; 8-byte S3 needs a disc that uses it |
| CODEC-0015 | partial | `tools/firmware/fw_hunt_charmap.py` against each module of `NAV_SW(v32).iso` (extract with `os9_modules.py`), then Ghidra evidence entries with sha256 and address |
| CODEC-0021 | refuted | historic (the old CC-93 port was replaced); keep as record. A check would need the old decoder from git history |
| CODEC-0022 | unknown | run `oracle_scale_layers.py`/`oracle_type00.py` on DB-REL < 34 discs (CD-ID 2952, 21594, 5944) |

Claims with a check that only partly covers them (status `partial`, see `notes`):

- ARCH-0009 (`+0x22` meaning), ARCH-0016 (CD sector units, synthetic test only), ARCH-0027 (speeds argument rests on
  contributors), ARCH-0030 (language names), ARCH-0035 (published ALERT-C comparison), ARCH-0043 (published TMC list),
  ARCH-0047 (`oracle_0e` samples 10 blocks), ARCH-0052 (only some string types read).
- GEO-0003 (exact constant known to 2 km / 35 m), GEO-0015 (param 0 on layer `0x00` needs `check_spatial_index.py
  --cf1-rust`, which needs the Rust decoder that was dropped from the repo), GEO-0021 (CD frame forms, synthetic tests),
  GEO-0025/-0026 (0x10 string pointers and 0x16 unnamed fields), GEO-0030 (road local scale).
- CODEC-0004/-0014 (decoder algorithm shown only through its output being oracle-valid), CODEC-0008 (`s4_flag18_stats.py`
  prints statistics without pass/fail), CODEC-0012/-0013 (CD side of subrel), CODEC-0016 (dispatch table: needs firmware
  evidence), CODEC-0017/-0018 (sampled), CODEC-0019/-0020 (firmware side).

Firmware claims: no `firmware` evidence entry was written. Writing one requires the sha256 of the real extracted
module and the Ghidra address, and neither was re-derived in this run (no Ghidra session), so none was invented.

## Statements in the docs that look wrong, stale or contradicted

Checked errors (reproduced on DVD 21708):

1. `01-architecture.md` 1.1: the hole is printed as `0x3FFED7..0x3FFFFF` (105 sectors). DB_0 has 4,194,199
   sectors, so the hole is `0x3FFF97..0x3FFFFF`. `DB_1` is printed as ending at `0x62FFFB` and 6,489,787; the last
   virtual sector is 6,489,786 (`0x6306BA`).
2. `01` 2.1: COMPRESSION_FLAG counts are 15,984 / 96,011 / 203,100. Actual on 21708: CF=0 24,806, CF=1 96,433,
   CF=2 193,856 (sum 315,095 as stated). `04` ("96,011 blocks, 30% of the disc") has the same CF=1 number.
3. `01` 2.2: "max observed 96 sectors ... BLOCK_ID.length max observed 70". The largest on-disc length is 96 too.
4. `01` 4.4: "44 + a pseudo-country europe": the two `0x0A` blocks hold 44 entries (43 countries + europe) and 43.
5. `01` 4.6 (`0x0C` as an administrative hierarchy of 24-byte tree nodes) and the `0x0C` rows of 3.2.1 (S0 bounding
   boxes, S1 road parcels, S3 topology) are contradicted by 4.4.1/4.4.2 and by the data: S0 8-byte entries, S1 24-byte
   city records (+0x00 `0x0F` trie root, +0x0C `0x00` tile), S3 and S5 12-byte POI ranges. ARCH claim "0x0C S1 is an
   administrative hierarchy" is recorded as refuted.
6. `01` 3.2.1 "Unassigned section_type IDs ... 69 have no block_type assignment": ids `0x17`, `0x18`, `0x19`, `0x2F`,
   `0x32`, `0x46`, `0x9D` (and others) are used by `0x07`, `0x10`, `0x06`, `0x17`, `0x1B` described elsewhere.
7. `01` 3.2.1 rows for `0x09` ("S0 4 B ... S1 ~488 B, no RST match") are superseded by `02` 7.3 (S0 `u16` item pointers,
   S1 `u32` tile BLOCK_IDs). `0x10` S1 is 40 B in 3.2.1 and `02` 8.1.1 but "20 B records" in `01` 4.4.1 ("`0x10` section 1
   (20 B records) `+8`").
8. `01` 5 "Where names live": `0x10`, `0x17`, `0x19` listed as "odonyms (street names)". `0x17` holds TMC location
   names, `0x19` has no strings at all.

Stale or internally inconsistent (not contradicted by a run):

9. `01` 2 "Each block starts on a 512-byte boundary", `SECTOR = 512` and "UNCOMPRESSED_SIZE in 512 B sectors"
   (also the Python struct in 2.3 and 3.3): only the DVD layout. CDs count in 2048-byte sectors (section 1 says so itself).
10. `01` 3.1 still labels `+0x22` as "count (96)" of a BLOCK_ID struct and says all other service-data fields are never
    read; `04` 9.11.7 says `+0x22` is the sub-revision read by RR `db_bh_read`. The superblock map should name `+0x22`.
    The note on the 8-byte struct reading contradicts itself (the next paragraph says it does not hold for `+0x34..+0x43`).
11. `01` header "Status VERIFIED byte-for-byte against NAV_DB_21708" and `02` header "fully solved": many sections now
    rest on other discs and on contributors; statuses should come from this registry.
12. `04` header "RESOLVED (2026-09-19)", 9.11.8 "1,200 blocks ... readable name blob" and "all routing-relevant block types
    resolved": the later sections (9.11.11, 9.11.12) show that check only covered pass 0x14; the doc says so itself.
13. `04` 9.11.7 table lists "CD-ID 2952 / 21594 / 5944" as detected 14 bits (subrel 8) from data, but the text says
    "Still untested: a disc with +0x22 < 9 and DB-REL 34 (CD-ID 21594)": the superblock value of 21594 has not been seen.
14. `04` 9.11.8 gives `0x0E` S2 `val1 = getbits(13) << 1`; the same paragraph later says 15 bits from subrel 9 (the DVDs).
    `oracle_0e` 67/67 (04, 01) against 10 sampled blocks reproduced here.
15. Stale script paths: `01` 3.2.1 and `04` cite `scripts/oracle_0e.py`, `scripts/oracle_encode_0e.py`, `scripts/cf1_defaults.py`,
    `scripts/cf1_sweep.py`, `scripts/fw_hunt_charmap.py`, `carin/parser/cf1.py`; today they are
    `tools/verify/oracle_type0e.py`, `tools/verify/oracle_encode_type0e.py`, `tools/firmware/cf1_defaults.py`,
    `tools/probe/decode_sweep.py`, `tools/firmware/fw_hunt_charmap.py`, `carin/parser/cf1/`. `02` 7.1 cites
    `scripts/extract_anchors.py` / `calibrate_coords.py` (now `scripts/geo/`).
16. `01` 4.4.1 / 4.4.2 / 4.7 cite `local/tools/*.py` (`country0a.py`, `trie0d.py`, `trie11.py`, `city0c.py`, `refs.py`,
    `triebuild.py`, `textsplice.py`, `build_attempt25*.py`) that are not in the repo, so those counts cannot be re-run.
17. `02` 7.3 tables label DVDs as "CD-ID 21708 / 21734" next to real CDs; `09-known-discs.md` is the key (DVD vs CD).
18. `06-objectives-roadmap.md` table row for `0x17`/`0x19` says "100 B records" without the DB-REL 26 exception (56 B) that
    `01` 4.7 documents. Roadmap row "`0x0A` ... `+0x1C` (500/300/1000/500 everywhere)" is consistent with the check.
19. `01` 2.1 "Predominant in types 0x00,0x15,0x16,0x1C,0x14,0x1D" omits `0x0E` (563 CF=1 blocks) and `0x1E` (14).
20. `01` 4.4 `COUNTRY_ID` "position in the English-name order of ISO 3166": only six values were compared; the claim of a
    UN country list per year (issue #26) is a hypothesis.
21. `02` 7.2 "independent verifications" and `02` 8.1 "173 distinct brand names" have no script.

## Not run, would extend coverage

- DVD 21734 for every `check_*`/`oracle_*` (docs cite it for almost all claims; the scripts accept `--iso`).
- `check_spatial_index.py --cf1-rust` (needs the dropped Rust `carindb-rs`), `check_carinet.py` on the 2007 CD.
- `oracle_type0e.py --sample N` with a large N (only 10 blocks here) and `oracle_type00.py --subrel` on CD discs.
