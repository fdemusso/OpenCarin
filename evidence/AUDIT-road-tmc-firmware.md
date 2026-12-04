# Audit: areas road, tmc, firmware (seeded 2026-11-28)

Claim files: `claims/road.toml` (55), `claims/tmc.toml` (29), `claims/firmware.toml` (38).
Totals: 43 verified, 52 partial, 14 refuted, 8 unknown, 5 hypothesis (122 claims).

| file | verified | partial | refuted | unknown | hypothesis |
|---|---|---|---|---|---|
| road | 13 | 29 | 8 | 2 | 3 |
| tmc | 14 | 7 | 2 | 5 | 1 |
| firmware | 16 | 16 | 4 | 1 | 1 |

## How it was checked

- Disc checks ran on `NAV_DB_21708.ISO` only (DVD, DB-REL 34). Whole-disc scans: `check_tmc_index.py`
  (with and without `--geometry`), the 0x04 link scan in `assert_house_numbers.py`. Sampled: every
  800th 0x00 tile (`road_s4_graph.py`, 115 tiles), every 2000th 0x0E block (`road_0e_links.py`, 38
  blocks), every 20th 0x17 block (`tmc_record_size.py`), every 100th 0x00 tile for section 12
  (`check_tmc_locations.py --s12 --stride 100`), 200 tiles for the 0x04 record counts (the doc script's own sample).
- New helper scripts, all under `evidence/checks/`: `road_s4_graph.py`, `road_0e_links.py`,
  `assert_house_numbers.py` (wraps `tools/verify/check_house_numbers.py`, which only prints and always exits 0),
  `tmc_record_size.py`, `sb_subrel.py`, `fw_ins.py`, `fw_count.py`, `fw_strings.py`.
- Firmware instruction checks use capstone on `firmware_extracted/V_2_RR_0101_BMWC01S_app_sw_bsw2`
  (sha256 `98afaf12...86fd2`). They prove which instruction sits at a file offset (word-by-word sweep for
  counts), not what a register holds. No Ghidra was used and none is claimed.
- `tests/` (31 tests: tmc, house numbers, 0e links, export, carinet) pass but run on synthetic data, so they
  were not used as disc evidence.
- Contributor discs (2007 Master CD, CD-ID 5944, 2952, 21594) are not local (DVD 21734 is local, see DISC-COVERAGE.md): every claim that rests on
  them is `partial` or carries `kind = "external"` evidence.
- A `refuted` claim may carry a `check` that exits 0: the check is the observation that kills the claim
  (the passing contrary fact), not a check that the claim holds. The runner should not read those as "claim verified".
- The registry README is only on branch `chore/reorg-evidence-registry`, not in this branch; the schema was
  read from there (`git show chore/reorg-evidence-registry:evidence/README.md`). External evidence uses a `ref`
  key, which the README does not define; adjust if the runner wants another name.

## Claims without a re-runnable proof

One line each: the check that would turn it into `verified`.

### road

- ROAD-0009 speed category (+0x0A bits 0-4): needs an OSM `maxspeed` match on a disc plus extract; nothing in the repo does it for 21708 (CHANGES.md of examples/06 is the nearest).
- ROAD-0010 form of way: add a 21708 check that slip forms (1/2/3/8/9/0xA) have the same role in `+0x18 & 3` (the `s4_flag18_stats.py` named in the doc is not in the repo).
- ROAD-0011 direction bits: needs OSM `oneway` matching (Dublin extract, CD 21594) or a graph-only check (every form-1/2/3 slip is one-way).
- ROAD-0012 toll bit: needs OSM `toll=yes` matching, not local.
- ROAD-0013 bearings: compare `+0x0E/+0x0F` with the polyline bearings of the first / last shape segment, as `road_s4_graph.py` does for lengths (about 20 lines).
- ROAD-0014 road class / subtype: assert on 21708 that `+0x10 & 0x70` is zero on classes 0-5; OSM part not local.
- ROAD-0015 UAG placeholder: needs OSM Slovenia comparison; the structural half (class 6 / subtype 1 when bit 7 set) is a one-line count.
- ROAD-0016, ROAD-0017 junction type and `+0x11 >> 4`: counts per value on 21708 (script missing); ring-length rule for type 5 needs the ring walker of examples/06.
- ROAD-0018 slip role and tunnel flag: see ROAD-0010; tunnel half needs OSM underpass data.
- ROAD-0019 (+0x18 = 4), ROAD-0020 (+0x1C bit 3 bridge), ROAD-0022 (+0x1D bits 1-2): OSM tag statistics, no script in the repo.
- ROAD-0021 `+0x1D` bit 0 = has house numbers: join S4 `+0x1D` with the 0x04 record for the same segment on 21708 (parser exists, `carin.parser.house_numbers`).
- ROAD-0023, ROAD-0025, ROAD-0029 (unknown / hypothesis): no check possible until a meaning is proposed.
- ROAD-0024 S10 = forbidden turns: needs OSM restriction relations; the flag 0/1 geometry rule (target shares the owner's start / end node) can be checked on 21708 alone.
- ROAD-0028 signposts: partial counts only; direction flag needs hand verification against town positions.
- ROAD-0030 S6 twins: verify on 21708 with `carin.export` (twin points back, same position within 2 m).
- ROAD-0031 section 8 grid and coarse-on-street nodes: add a 21708 check (zlib coarse tiles).
- ROAD-0032, ROAD-0033 coarse record size and class rule: need the 2007 CD (or a 21708 check of the 26-byte rule).
- ROAD-0034 crossing nodes with low flag byte 1 / 2: count on 21708 (same coordinates, flag low byte).
- ROAD-0035 clockwise node cycles: extend `road_s4_graph.py` to compare cycle order with `+0x0E/+0x0F` bearings on sampled tiles (the doc finds 10 exceptions at tile-edge nodes).
- ROAD-0036 start node has lower (x, y): a one-line check on 21708 (the doc's 43,757 / 43,809 are on CD 2952); the crash claim needs the unit.
- ROAD-0041, ROAD-0043 0x0E FLAGS / B / locality / alphabetical order: re-run on CD 21594 (contributor) or write a 21708 check of `C` pointing at text and alphabetical order.
- ROAD-0044 "no topology in 0x0E": negative claim, cannot be proven by a check.
- ROAD-0049 left / right sides: needs the Overpass JSON that `check_house_number_sides.py` reads.
- ROAD-0050 tries: no walking script is in `scripts/` (PR #13); write `check_tries.py` that follows 0x0A -> 0x0D -> 0x0C -> 0x0F -> 0x0E on 21708.
- ROAD-0053 tile relayout round-trip: `tools/verify/check_tile00_relayout.py` is referenced but not present in this tree. (Update 2026-12-04: the script is in `tools/verify/`; the registry runs its Rust port `discverify tile00-relayout` for CODEC-0018.)
- ROAD-0054 (unit test), ROAD-0055 (2007 CD + OSRM): not reproducible here.

### tmc

- TMC-0013 coordinate frame: assert one decoded point against a known place (e.g. the NL A1 points) in a check.
- TMC-0014 type bits: a histogram check on 21708 (only the area / line / point split is claimed).
- TMC-0017 direction 8 only lines: make `check_tmc_locations.py` assert it (the output already shows (8, line) only on 21708).
- TMC-0018, TMC-0019, TMC-0023, TMC-0027 (CD-ID 5944, 2007 CD): contributors run `check_tmc_locations.py` / `tmc_record_size.py` on their discs.
- TMC-0020 published table list: the TMCINFO.ini is not in the repo.
- TMC-0021, TMC-0022, TMC-0025, TMC-0028, TMC-0029: unknown, need new findings.

### firmware

- FW-0011 db_bh_read buffer = superblock: Ghidra, find the caller that passes sector 0.
- FW-0016 DB-REL < 27 slip jump table: read 16 words at the table after 0x173e5c with `fw_ins.py 'ADDR: u32 ...'`.
- FW-0018, FW-0019 speed / cost: negative or unknown, see the queue below.
- FW-0020 .. FW-0032: hand-read listings (see queue).
- FW-0034, FW-0036, FW-0037 CC-93: extract the module with `tools/firmware/os9_modules.py` and re-read the bytes, or Ghidra.

## Ghidra re-verification queue

All addresses are file offsets in `V_2_RR_0101_BMWC01S_app_sw_bsw2` (rpmod base 0x110cf0, db_pub 0x0917c8,
dbq 0x0b7ee0); sub_XXXXXX names are module-relative as in `docs/fw`.

| claim | function / address to look at | question |
|---|---|---|
| FW-0011 | db_bh_read around 0xa1cf8 (file), callers of the function containing it | is `$s1` the superblock buffer; is the +0x16 global the CF=1 sub-revision |
| FW-0010 | 0x95140 in db_pub (`sub_003978`), plus 0x95960, 0x97f34 | does the compared `$v0` come from the 0x94148 accessor; what are 14 / 16 (bit widths?) |
| FW-0016 | rpmod sub_0630cc table (file 0x173e5c...) | table contents for forms 0..15 |
| FW-0018 | the seven unexplained non-stack `lbu rX, 0xa(base)` loads in rpmod: 0x12cea0, 0x15ada0, 0x15d874, 0x15f064, 0x15f0f4, 0x1665e0, 0x176470 | do any read an S4 record (speed category) |
| FW-0019 | the planner entry points above sub_04e56c; rr_dbq's ~27 indirect calls (fw/04 20.5) | where the numeric cost is computed |
| FW-0020 | sub_04e56c (file 0x15f25c), sub_04757c (0x15826c), sub_0476f4, sub_047990 (0x158680), sub_04ffb0 | traversal and the 3-way gate; does sub_04e56c touch an S6 record |
| FW-0021 | module hdltmc, switch at +0x2f620 | is it a block-type switch; xrefs to 0x17..0x1B loads in db_pub / dbq |
| FW-0025 | sub_01fd80 file 0x130b98..0x130c60 | the branch structure of the 'open to cars' rule |
| FW-0026 | rpmod 0x1d914 (file 0x12e604) packer, chain writer around rpmod 0x156c4..0x15824, rs_dump 0x1fb4 / 0x2c04..0x2e38 | UAG / tunnel route to the chain record and to the printed string |
| FW-0027 | dbq sub_00fc28, rpmod sub_04e02c, gd_bjl sub_00a810 | the three readers of `+0x1D` bits 4-6 |
| FW-0028 | sub_01fd80 0x130ba4 / 0x130bd4, sub_04e02c 0x4e1f4..0x4e2b0, dbq descriptor +0x12..+0x1A, gd_bjl 0x24ac / 0x24d8 | node `+6` flag readers, and no reader of bit 3 |
| FW-0029, FW-0030 | gd_bjl BIF_SYM code, vp_man FULLY_ATTRIB test (fw/04 sections 9, 10, 13, 17, 18) | executed only in the maintainer's emulator |
| FW-0031 | rpmod sub_06322c (file 0x173f1c) and the flag-bit-0 split after 0x130e24 | S10 range and splitting |
| FW-0032 | dbq 0x21270, db_bh_read 0x17cc, dbq 0x2081c, rpmod 0x7490c | 0x07 layer parameter reader |
| FW-0012..0015 (done at instruction level) | sub_04e914 / sub_04e9ac callers | how the result of sub_04e9ac is used (the doc claims the polarity opposite to the code) |
| FW-0034..0037 | CC-93 `dbd` (file offset 0x60374 in `/CC93_/0560/nav_sw_load`), rpmod 0x01af8a, 0x014134 | CC-93 only, low priority |

## Doc statements that look stale or contradicted

1. `docs/fw/04` section 20.3 (and the roadmap line quoting it) say `sub_04e9ac` returns 0 for `+0x15 == 3` and 1 otherwise. The real code at file 0x15f69c returns 1 for 3, 0 otherwise (FW-0013, FW-0014).
2. `docs/carindb/03` 6.3.1 "Routing architecture (from firmware)" ("routing is NOT precalculated", the engine "never reads 0x00-0x03") is CC-93 reading, contradicted a few paragraphs later and by RR `sub_01fd80` (FW-0001..0007, FW-0024); no correction marker at that spot.
3. `docs/carindb/03` 6.3 keeps the old "access category" reading of FLAGS bits 0-1, the "functional class" reading of `B`, the falsified "bit4 = one-way" discussion and `scripts/test_twin_arcs.py` (not in the repo) after the 2026-09-28 supersession note; a reader gets two incompatible meanings (ROAD-0041, ROAD-0042).
4. `docs/carindb/03` 6.5 "Discovery: Dual-Graph Architecture / CRITICAL NOTE (2026-09-22)" still says S2 holds simplified routing heuristic segments for the A* engine; the dated update above it and 6.3.1 say S2 has no geometry (ROAD-0040).
5. `docs/carindb/03` 6.6 "Section 4 (Spatial Tree)" (BSP, left / right children at `+0x06` / `+0x08`) is refuted by 6.7; only a one-line correction follows it (ROAD-0003). The same section carries literal `\n` characters in the "Coordinate Scaling" line and describes S1 as bounding boxes mirroring 0x0E S2 although 6.3.1 says S2 is a link record.
6. `docs/carindb/03` 6.2 ("field semantics are NOT verified and must not be assumed") and the top banner ("Types 0x01-0x03 are assumed identical", `find_parcel` oracle as proof) predate 6.7 and the roadmap correction that `find_parcel` indexes the wrong thing.
7. `docs/carindb/03` 6.7 says S4 `+0x06` / `+0x08` zero means none; on 21708, 169 of 106,235 sampled pointers target the tile's sentinel record instead (ROAD-0002). Unmentioned in the docs.
8. `docs/fw/04` section 2 last paragraph says packed tiles have no `+0x18` pass and "this RR build ... sees slip role 0 on packed ones"; 03 6.7 and `04-cf1-codec.md` 9.11.12 say RR 0101 reads the pass as pass 0x1B. Header status "PARTIAL (2026-09-28)" is also older than sections 19 and 20.
9. `docs/carindb/09-known-discs.md` lists subrel 9 for both DVDs, while `06` item 9 and the superblock hex of CD-ID 20407 say `+0x22` is the sub-revision and equals 0x0060 "like the DVDs". On 21708 `+0x22` is 0x60 (96) and `calibrate()` returns 9 (FW-0038). The firmware only tests `< 9`, so 96 and 9 behave alike, but "subrel = +0x22" and "subrel 9" cannot both be the same quantity.
10. `docs/carindb/06` item 9 and `docs/fw/03` quote `build/fw/` and `build/rr_rpmod.asm` as the working paths; the extracted modules in this repo are under `firmware_extracted/` (and `tools/firmware/mips_dis.py` defaults to `build/fw/Mk3_0127_...`). The listing the fw/04 tables cite is therefore not reproducible from the repo as is.
11. `docs/carindb/06` item 6 says the one-way field was "not yet cross-checked against real S10 / `+0x15` disc data". The field is S4 `+0x0B & 0x30` (FW-0002), whose agreement with OSM is quoted in 03 6.7 (91 / 76 / 82 %); the two paragraphs do not refer to each other.
12. `docs/carindb/03` 6.7 states "`+0x0C` ... FW: `rpmod:007d88` multiplies it by 100"; this is the CC-93 listing. RR sub_01fd80 copies the u16 unchanged to edge `+0x10` (FW-0003); only the CC-93 reading may be meant, but the table row is labelled FW for both.
13. `docs/carindb/01` 4.7 and `06` quote "0 failures on both" DVDs for `check_tmc_index.py`; only 21708 is available locally and it passes. The `0x17` row of the roadmap says "100 B records" without the 56-byte DB-REL 26 case documented in 01.
14. `docs/carindb/05` is titled and headed as codec-only negative knowledge, but 9.12 is a spatial-index / firmware-search finding (FW-0033); the codec refutations (zlib, LZ4, LZW, LZSS, Huffman, aPLib, the 189-byte LZSS prologue guess) belong in `claims/codec.toml` and were not seeded here (area `codec`). `build/cross_iso_type0.pkl` named there is not in the repo.
15. `docs/fw/01` is written as established fact ("proved", "dummy stub", "0x1F3 = SUCCESS") from CC-93 hand reading, before `docs/fw/03` demoted CC-93 to a hint; only the provenance banner at the top warns. Treat as hypothesis (FW-0036).
16. `docs/carindb/03` 6.1 table lists `0x0E` S2 as variable size; 6.3.1 and the code use a 24-byte record (`T[0x42]`).

## Blocked / not done

- No Ghidra, so no claim is marked Ghidra-verified and every semantic firmware claim stays `partial`.
- CD-IDs 2952, 21594, 5944 and the 2007 Master CD are not local; their numbers in the docs were not reproduced.
- `check_house_number_sides.py` needs an Overpass JSON that is not in the repo.
- `scripts/test_twin_arcs.py`, `tools/verify/check_tile00_relayout.py` (present since the reorganisation, see the update above), `s4_flag18_stats.py`, `local/tools/*` are named by the docs but absent from the tree, so the claims that depend on them have no re-runnable proof.
