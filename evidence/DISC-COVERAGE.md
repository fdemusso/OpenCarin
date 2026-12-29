# Disc coverage of the verified claims

Which disc each `verified` claim of the areas `architecture`, `geo`, `codec`, `road` and `tmc` was reproduced on.
`firmware.toml` is not covered here (no disc data). The two DVDs are:

| CD-ID | DB-REL | image | DB_0 / DB_1 bytes |
|---|---|---|---|
| 21708 | 34 | `dataset/NAV_DB_21708.ISO` | 2,147,429,888 (4,194,199 sectors) / 1,175,287,296 |
| 21734 | 34 | `dataset/High_2019_WE_SC_SL.bin` (`/ABSTRACT`: `CD number :21734`, build `weu_hw_her_bmw_2017_q4_20180430b`) | 2,147,443,712 / 1,548,889,600 |

Earlier registry text said 21734 was not local; it is. Every command below ran with `--jobs 1`, one scan at a time,
and passed; `evidence run --only ARCH|GEO|CODEC|ROAD|TMC` reported 0 failed, 0 skipped, and `evidence check` is clean.
How a check says which disc it covers: the `disc = "21734"` key on `check` evidence (`evidence/README.md`).

## Summary

| | claims |
|---|---|
| verified on both DVDs (21708 and 21734) | 59 |
| verified on 21708 only (the statement states a 21708-specific number, or the discs differ) | 22 |
| new per-disc claims, verified on 21734 only | 20 |
| verified claims in these areas | 101 |

The 22 claims that stay at 21708 are not failures: each one has a new 21734 counterpart claim (last column) that
carries the 21734 numbers or the difference, and each carries a `counterpart` note. The checks themselves are
unchanged for 21708: the discverify checks `layout`, `system-blocks` and `frame-poi` now select their absolute
expected numbers by the CD-ID read from `/ABSTRACT` (`tools/discverify/src/profile.rs`), so the same command is
a regression test on each disc and fails on an unknown CD-ID.

## Differences found between 21708 and 21734

Structure is identical (same DB-REL 34 superblock, RECORD_SIZE_TABLE, BLOCK_MAP types, header layout, 0x0A country
records, 0x07 layer parameters, 0x00 / 0x0E / scale-layer decoders pass their oracles); the content differs:

1. Size and counts (ARCH-0054..0057): DB_0 4,194,226 sectors (78 absent) vs 4,194,199 (105 absent); DB_1 starts at
   BLOCK_ID 0x40000022 vs 0x4000002B and ends at virtual sector 7,219,478 vs 6,489,786; 365,339 blocks vs 315,095;
   COMPRESSION_FLAG 46,710 / 106,518 / 212,111 vs 24,806 / 96,433 / 193,856; 99,355 type 0x00 tiles vs 91,756.
2. Coverage box A (ARCH-0058): east edge 149.99 E vs 135.14 E; box B is the same (18.86 E, 60.83 N).
3. 0x07 category list (ARCH-0059): on 21734 the 40 codes are not ascending (code 28 sits between 47 and 49) and
   category 48, which 0x06 POI records use, is missing from the list. On 21708 the list is ascending and equals the used set.
4. 0x06 POI tiles (GEO-0037): 5,118,481 records in 11,242 blocks vs 2,048,403 in 2,688; 68,353 records on 21734 have a
   zero link instead of a 0x10 BLOCK_ID (none on 21708). Meaning of the zero link is not determined.
5. Spatial index (GEO-0034..0036): the 0x06 layer of the 0x07 directory is a finer grid on 21734 (171 0x08 blocks of
   1024 x 1024 cells of 1,572,864 units, vs 22 blocks of 512 x 512 cells of 3,145,728 on 21708). The old 21708-style
   grid (22 blocks, first BLOCK_ID 0x32f1e060) is still on the disc but no directory entry points at it:
   3,129 type 0x06 tiles (1,476 0x09 nodes) are reachable only through it, so `tiles_at` finds 144,143 of 147,272
   tiles. 3,753 tiles are listed in more than one 0x09 node (none on 21708). 289 0x08 blocks / 29,909 0x09 blocks /
   147,272 tiles vs 117 / 13,348 / 128,690; 3,887 tiles with a side that is not a multiple of 98,304 vs 2,837.
6. Reference cities (GEO-0032): 20 reference cities are found as named 0x16 points vs 19; max error 4.12 km vs 4.09 km, rms 1.98 km on both.
7. 0x13 build text: 608 bytes vs 589 (ARCH-0017).
8. TMC (ARCH-0060..0062, TMC-0030): 1,076 0x17 blocks vs 920, 347,938 location records vs 293,606; 0x19 holds 93,189
   records in 282 blocks (133,684 links) vs 92,341 in 279 (133,082); 10,224 of 93,189 records without a tile vs 9,336 of 92,341.
   The fitted radius of the 0x19 key frame is 6,370,932 / 6,370,954 m, 68 / 46 m below 6,371 km, outside the +- 35 m stated for 21708.
9. CF=1 packed blocks (CODEC-0023..0025): 91,651 type 0x00 tiles vs 86,107; scale-layer CF=1 250 / 2,265 / 11,049 / 544 / 103 / 14 vs
   186 / 1,446 / 7,719 / 318 / 80 / 14; in the subrel test the 14-bit width fails 150 of 150 sampled tiles on 21734 (149 of 150 on 21708,
   different samples).
10. Registry bookkeeping found on the way: the 46,215 scale-layer blocks quoted in ARCH-0046 / GEO-0027 matches neither disc
    (the layout check counts 21,216 on 21708 and 22,999 on 21734).

Note on 3, 4 and 5 (2026-12-29): these three may not be differences between the editions. An image of DVD 21735, the
Eastern Europe disc of the same release, shows the same three and is known to have been changed after mastering
(ARCH-0105). For 21734 this is a hypothesis (ARCH-0107); `discverify poi-patch dataset/High_2019_WE_SC_SL.bin` decides it.
See "DVDs 21729, 21730 and 21735" at the end of this file.

Tool fixes needed to run on 21734 (no semantic change on 21708): `discverify frame-poi` panicked on a 0x06 link whose BLOCK_ID lies outside the file (`Disc::decode` now returns no data for it,
and the zero links are counted separately); `tools/verify/oracle_type0e.py` always tested the hard-coded 21708 sector 2252227,
which is not a block on 21734, so it now tests that sector only when it names a block.

## Claims verified on one disc only

The 22 claims at 21708 with their 21734 counterparts are marked in the table. Beyond them nothing is held back by a failing
check: every command of every verified claim passed on 21734. No check is slow any more: the last three slow Python checks (`oracle_scale_layers`, `check_tmc_locations`,
`check_tile00_relayout`, 40-55 s each) now run as `discverify` subcommands (2-8 s, 2026-12-04), and no command in the
registry takes longer than about 21 s.

## Checks that need CDs or other discs

Eleven CDs with DB-REL 34 (the 2013/14 set, CD-IDs 21425, 21426, 21429, 21430, 21431, 21435, 21440, 21441, 21462, 21475,
21486) were checked from raw images by karpilin on 2026-12-29. The claims are per-disc counterparts of the DVD claims, whose
scope is unchanged; without the images (hashes in `docs/carindb/09-known-discs.md`) their checks are skipped.

| CD claim | DVD counterpart | what |
|---|---|---|
| ARCH-0077 | none | raw image: Mode 2 Form 1, not CD-i Bridge |
| ARCH-0078 | ARCH-0002, ARCH-0005 | single `/carindb`, unit 2048, chain, block counts, no CF=2 |
| ARCH-0079 | ARCH-0017, ARCH-0018 | system blocks at sectors 0..4, plain `0x13` |
| ARCH-0080, -0081 | ARCH-0026, -0028, -0053 | `0x0A` country records; Gibraltar `LEFT_HAND` = 0 |
| ARCH-0082 | ARCH-0063, -0064 | `0x07` SECTION_2 |
| ARCH-0083, -0084, -0086 | ARCH-0010..-0013 | superblock lists, `BLOCK_MAP` (also DVDs 21729, 21730), coverage boxes |
| ARCH-0085 (partial) | none | superblock `+0x2C` = sector unit |
| ARCH-0087 | ARCH-0034 | `CARINET` with the 2048-byte unit |
| CODEC-0031..-0033 | CODEC-0011, -0012, -0025 | subrel 8: 14-bit section 6 field, 13-bit `0x0E` `val1` (21435 has no packed `0x0E`) |
| ROAD-0056..-0058 | ROAD-0001, -0038, -0045 | registered for 21462 and 21486; the commands pass on all eleven |
| TMC-0031, -0032 | TMC-0011 | 100-byte `0x17` record; 21462 has no TMC |

The following statements cannot be extended with the discs available here; they stay as stated in their notes
(contributor reports or CD-era data, no local image of the named disc):

- ARCH-0026 (the same four u16 on every disc, issue #25; CD-IDs 2952, 21594 and 5944 stay contributor-level), ARCH-0053 (CDs 2952, 21594, 5944 and the 2007 BeNeLux CD), ARCH-0031 (20-byte 0x0C record of DB-REL 22),
  ARCH-0013 (other CD-IDs), ARCH-0024 (whole-disc scan of 0x0F / 0x11 not run on either DVD).
- CODEC-0013 (which of sub-revision and sector unit selects the widths: they go together on every disc seen).
- TMC-0011 (2007 CD and the 56-byte DB-REL 26 record), TMC-0015 (UK ids and the 0.04% figure are CD data).
- ROAD-0001, ROAD-0038, ROAD-0045 (the docs quote 100% on CDs 21594 and 2952, which are not local), ROAD-0039 (the OSM comparison on 21734 was not re-run).
- GEO-0013 (CF=1 prologue bounding boxes through the Rust decoder, `--cf1-rust`, not run).

## Table

| claim | verified on | reason / counterpart |
|---|---|---|| ARCH-0001 | 21708 only | absolute sector numbers; 21734 in ARCH-0054 |
| ARCH-0002 | 21708 only | block count; 21734 in ARCH-0055 |
| ARCH-0003 | 21708 only | per-type counts; 21734 in ARCH-0056 |
| ARCH-0004 | both |  |
| ARCH-0005 | 21708 only | compression-flag counts; 21734 in ARCH-0057 |
| ARCH-0006 | both |  |
| ARCH-0007 | both |  |
| ARCH-0008 | both |  |
| ARCH-0010 | both |  |
| ARCH-0011 | both |  |
| ARCH-0012 | both |  |
| ARCH-0013 | 21708 only | coverage box A differs; 21734 in ARCH-0058 |
| ARCH-0014 | both |  |
| ARCH-0017 | both |  |
| ARCH-0018 | both |  |
| ARCH-0020 | both |  |
| ARCH-0021 | 21708 only | category list differs; 21734 in ARCH-0059 |
| ARCH-0022 | both |  |
| ARCH-0023 | both |  |
| ARCH-0024 | both |  |
| ARCH-0025 | both |  |
| ARCH-0026 | both |  |
| ARCH-0028 | both |  |
| ARCH-0029 | both |  |
| ARCH-0031 | both |  |
| ARCH-0034 | both |  |
| ARCH-0036 | 21708 only | block counts; 21734 in ARCH-0060 |
| ARCH-0037 | both |  |
| ARCH-0040 | both |  |
| ARCH-0041 | 21708 only | record and block counts; 21734 in ARCH-0061 |
| ARCH-0042 | 21708 only | tolerance on R; 21734 in ARCH-0062 |
| ARCH-0045 | both |  |
| ARCH-0046 | both |  |
| ARCH-0053 | both |  |
| ARCH-0054 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ARCH-0055 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ARCH-0056 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ARCH-0057 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ARCH-0058 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ARCH-0059 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ARCH-0060 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ARCH-0061 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ARCH-0062 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| GEO-0001 | 21708 only | 19 vs 20 cities; 21734 in GEO-0032 |
| GEO-0002 | 21708 only | stated for the 21708 city set; 21734 in GEO-0033 |
| GEO-0004 | 21708 only | tolerance on R; 21734 in ARCH-0062 |
| GEO-0006 | both |  |
| GEO-0007 | both |  |
| GEO-0008 | both |  |
| GEO-0009 | 21708 only | block and tile counts; 21734 in GEO-0034 |
| GEO-0010 | 21708 only | tile count and orphan grid; 21734 in GEO-0035 |
| GEO-0011 | 21708 only | tile count; 21734 in GEO-0036 |
| GEO-0013 | both |  |
| GEO-0014 | both |  |
| GEO-0022 | 21708 only | zero links on 21734; GEO-0037 |
| GEO-0023 | 21708 only | zero links on 21734; GEO-0037 |
| GEO-0027 | 21708 only | block count; 21734 in GEO-0038 |
| GEO-0032 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| GEO-0033 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| GEO-0034 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| GEO-0035 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| GEO-0036 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| GEO-0037 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| GEO-0038 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| CODEC-0001 | 21708 only | tile counts; 21734 in CODEC-0023 |
| CODEC-0002 | 21708 only | block counts; 21734 in CODEC-0024 |
| CODEC-0003 | both |  |
| CODEC-0005 | both |  |
| CODEC-0009 | both |  |
| CODEC-0011 | 21708 only | sample result (149 vs 150 of 150); 21734 in CODEC-0025 |
| CODEC-0023 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| CODEC-0024 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| CODEC-0025 | 21734 only (new) | per-disc claim, see counterpart in its notes |
| ROAD-0001 | both |  |
| ROAD-0002 | both |  |
| ROAD-0004 | both |  |
| ROAD-0005 | both |  |
| ROAD-0006 | both |  |
| ROAD-0007 | both |  |
| ROAD-0008 | both |  |
| ROAD-0037 | both |  |
| ROAD-0038 | both |  |
| ROAD-0039 | both |  |
| ROAD-0045 | both |  |
| ROAD-0046 | both |  |
| ROAD-0048 | both |  |
| TMC-0001 | both |  |
| TMC-0002 | both |  |
| TMC-0003 | both |  |
| TMC-0004 | both |  |
| TMC-0005 | both |  |
| TMC-0006 | both |  |
| TMC-0007 | both |  |
| TMC-0008 | both |  |
| TMC-0009 | 21708 only | rate and counts; 21734 in TMC-0030 |
| TMC-0011 | both |  |
| TMC-0012 | both |  |
| TMC-0015 | both |  |
| TMC-0016 | both |  |
| TMC-0026 | both |  |
| TMC-0030 | 21734 only (new) | per-disc claim, see counterpart in its notes |

## DVDs 21729, 21730 and 21735

Three more BMW HIGH DVDs, DB-REL 34, checked by karpilin on 2026-12-29. The images are not at the maintainer's, and 21708
and 21734 were not at hand here: every claim of this section was run on the new discs only, and nothing of the older
claims was re-run.

| CD-ID | image | content | DB_0 / DB_1 bytes |
|---|---|---|---|
| 21729 | `dataset/NAV_DB_21729.ISO` | Western Europe, `weu_hw_her_bmw_2016_q4_20170125b` | 2,147,446,272 / 1,357,813,760 |
| 21730 | `dataset/NAV_DB_21730.ISO` | Eastern Europe, `eeu_hw_her_bmw_2016_q4_20170120b` | 2,147,436,032 / 1,138,488,832 |
| 21735 | `dataset/HIGH_2019_13092018_POI_20210715.iso` | Eastern Europe, `eeu_hw_her_bmw_2017_q4_20180430b`; **changed after mastering** | 2,147,436,544 / 1,432,054,784 |

SHA-256 of the images: `docs/carindb/09-known-discs.md`. Claims: ARCH-0088..ARCH-0107, GEO-0040..GEO-0046,
CODEC-0034..CODEC-0038, TMC-0033..TMC-0035, ROAD-0059, ROAD-0060. All are verified except ARCH-0104 and GEO-0046 (partial) and ARCH-0107
(hypothesis).

### What is the same and what differs

The structure is that of 21708: superblock, RECORD_SIZE_TABLE, 30 block types, CF=1 codec with subrel 9, POI links, TMC
chains, the `0x19` frame. New against 21708 and 21734:

1. **The Eastern Europe discs have another country block** (ARCH-0096): 42 countries (no Gibraltar), 17 letters per `0x0B` block,
   42 S2 records, and the second `0x0A` block at sector 14 instead of 13. Coverage box B is the eastern one (ARCH-0089).
2. **The image of 21735 is a changed one** (ARCH-0105): a POI layer was appended and `0x07` redirected to it. Its zero
   links, its category list (28 in place of 48) and its unreferenced grid come from there. 21729 and 21730 have none of
   this (ARCH-0106).
3. **The UK TMC table** starts at code 32000 on 21729 and 21730 as on 21708, at 1 on 21735 as on 21734 (ARCH-0100).
4. **Norwegian TMC codes missing on the 2016 Q4 discs** (TMC-0034): road tiles name codes above 20362 of table `0x31F`, which
   ends there. 2.1% of the sampled triples on 21730, so its `--s12` check fails the 1% limit; 0.25% of all triples on
   21729, inside the limit; 5 of 8,682,742 on 21735.
5. **Two shape points outside their tile** (CODEC-0036), the same two on 21730 and 21735.
6. **`0x09` nodes with a finer item side than needed** (GEO-0044, GEO-0045): two on 21730, one on 21735.

### Result of every `discverify` command

| command | 21729 | 21730 | 21735 |
|---|---|---|---|
| `layout`, `system-blocks`, `frame-poi` | pass | pass | pass (values of the changed image) |
| `subrel --expect 9`, `oracle-type00` | pass | pass | pass |
| `oracle-scale-layers` | pass | fails on 2 of 29,844 blocks | fails on 2 of 29,967 blocks |
| `tmc-index`, `--geometry` | pass | pass | pass |
| `tmc-locations` | pass | pass | pass |
| `tmc-locations --s12 --stride 100` | pass | fails: 1,726 of 82,500 | pass |
| `country-s2` | pass | pass | pass |
| `spatial-index` | pass | fails on 2 nodes | fails on 1 node |
| `road-0e-links`, `house-numbers` | pass | pass | pass |
| `tile00-relayout --n 40` | 40 / 40 | 37 / 40 | 35 / 40 |
| `country-space`, `block-refs --cf 1` | pass | pass | pass |
| `write-image --mode copy` | pass | pass | pass |
| `repack` (8 types) | pass | pass | pass |
| `poi-patch` | original | original | patched |
| `lint --pointers` | pass | pass | pass (against itself as baseline) |
| `lint --selftest` | pass | misses 1 of 44 classes | misses 1 of 44 classes |
| `lint` | fails: census | fails: scale layers, TMC, spatial index | fails: census, 10,024 unreachable blocks, scale layers, spatial index |

`editions` and `country-s2 --vs` assert the differences between 21708 and 21734 and are not meant for other pairs. `closure` needs
a choice of countries and was not run. The failures of `oracle-scale-layers`, `tmc-locations --s12` and `spatial-index` are pinned with
`--expect-fail` in CODEC-0036, TMC-0034, GEO-0044 and GEO-0045.

`lint --selftest` misses the altered `0x09` S1 pointer on 21730 and 21735: one sector further there is another valid tile, so the wrong
BLOCK_ID looks right (`docs/carindb/13-pointer-catalog.md`).

`tile00-relayout` (no claim here; CODEC-0018 is for 21708): `Tile00::parse` stops with "S2[1] +6: 4 is not a record boundary of
S14". The first records of S2 hold 4 there instead of an offset into S14. In a sample of every 150th tile this is so in 2 of
646 tiles on 21729, 85 of 771 on 21730 and 102 of 818 on 21735, with every compression flag, and those tiles pass
`oracle-type00`. The scale layers use 4 as "no entry" in the same way (`NULL_E5`), so 4 is probably a null value; the
parser was not changed. The same tiles are the "tiles not parsed" of `tmc-locations --s12`.

### Not done

- No unmodified image of 21735 was available: which of its other bytes were changed is not known.
- The 33,456 added points (19.93..158.68 E, 42.01..69.51 N) are most probably speed cameras: a camera table in the TPD tree of the
  image matches them (GEO-0046, partial, no check in the registry).
- The Python references were not run on these discs.
