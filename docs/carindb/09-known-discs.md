# Known discs

Every disc that a finding in these docs rests on, with what is established about it. Collected
from the issues and PRs so that nothing has to be looked up there (2026-11-23). "Who" is the
contributor who checked it; the images themselves are not in the repo except where `dataset/` says.

Rows marked **local 2026-12-29** were read by karpilin from own images (the eleven CDs of the
BMW HIGH 2013/14 set and three BMW HIGH DVDs), with `carin/parser` in a container over read-only
images. The numbers are measured unless a line says "inferred". The CD rows are covered by the registry
claims ARCH-0077..ARCH-0087, CODEC-0031..CODEC-0033, ROAD-0056..ROAD-0058, TMC-0031 and TMC-0032; the
checks take the raw `.img` as it is (`dataset/GBR_IR_13_14.img` and so on, `07-toolchain.md`). For the DVD
rows the measuring scripts are not in the repo and there is no claim yet, except for the superblock lists of
21729 and 21730 (ARCH-0084). Details per disc are in the sections below the table.

| CD-ID | Media | DB-REL | Unit | Content / build | Checked by | Notes |
|---|---|---|---|---|---|---|
| 21708 | DVD (`DB_0` + `DB_1`) | 34 | 512 | `eur_hw_her_bmw_14q4_20150721a_w`, Navteq, BMW, Europe | repo | the reference disc; superblock `+0x22` = `0x0060` (96), `calibrate()` returns subrel 9 (FW-0038); `0x13` text 589 B |
| 21734 | DVD | 34 | 512 | BMW, Europe | repo | `+0x22` = `0x0060` per the contributors, `calibrate()` gives subrel 9; `0x13` text 608 B; has an unreferenced `0x08` grid (02-geo §7.3) |
| 2952 | CD, single `/carindb` | 22 | 2048 | Renault Carminat CNI1, 19 countries | electricduck | `calibrate()` gives subrel 8 (superblock `+0x22` not stated); 20-byte `0x06` POI records |
| 21594 | CD | 34 | 2048 | Ireland + UK; ABSTRACT `carinet16s2048` | electricduck | `calibrate()` gives subrel 8 (superblock `+0x22` not stated, still untested: CODEC-0013 partial); REGION `--` |
| (2007 Master CD) | CD, 392,500,224 B | 34 | 512 | `bnl_hw_ta_audi_0701_20070726p`, TeleAtlas, Audi, BeNeLux; conversion tool `prince_1.1_20070711` | Tintom1 | `0x13` at sector 2 (CF 2); `0x17`/`0x18` TMC tables (14); `CARINET` 750,592 B; `COVERAGE` 2 |
| 5944 | CD, single `/carindb` | **26** | 2048 | `us1-10_hw_nt_ald_02I_20021105b`, Navtech 2002, North America, Range Rover P38 | daglitch | superblock `+0x22` = 8; `0x13` at sector 1 (CF 0); 44-byte country record, US = `0xE0`; 56-byte `0x17` record; no `0x19`/`0x1A`/`0x1B` |
| 20407 | unofficial map of Russia, BMW 2010 | 34 | 512 | not decoded | lugovskovp | superblock below: `+0x22` = `0x0060` |
| 21462 | CD, single `/carindb`, official map `GBR_IR_13_14` | 34 | 2048 | `gbr_nok_nok_12Q4_20130418p`; ie, gb | lugovskovp; karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; speed constants 500/300/1000/500 (issue #1); no `0x17`/`0x18` (no TMC); `0x13` text 467 B |
| 21486 | CD, single `/carindb`, official map `SPA_POR_13_14` | 34 | 2048 | `sppo_nok_nok_12Q4r_20130502p` (path `/test/`); es, gi, pt | lugovskovp; karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; Gibraltar `LEFT_HAND` = 0 confirmed (issue #25); `0x13` text 524 B |
| 21425 | CD, `BNL_13_14` | 34 | 2048 | `bnl_nok_nok_12Q4_20130128p`; be, lu, nl | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; coverage boxes A and B differ; `0x13` text 502 B |
| 21426 | CD, `CE_13_14` | 34 | 2048 | `ceu_nok_nok_12Q4_20130301p`; de, fr, it, li, at, ch | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; `0x13` text 515 B |
| 21429 | CD, `GER_13_14` | 34 | 2048 | `deu_nok_nok_12Q4_20130205p`; de | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; the only CD of the set with `0x19`/`0x1A`/`0x1B` (274 / 1 / 1); boxes A = B; `0x13` text 589 B |
| 21430 | CD, `GRE_IT_13_14` | 34 | 2048 | `ita_nok_nok_12Q4_20130301p`; gr, it, sm, va | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; boxes A = B; `0x13` text 500 B |
| 21431 | CD, `SCA_13_14` | 34 | 2048 | `scn_nok_nok_12Q4_20130205p`; dk, no, fi, se | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; `0x13` text 510 B |
| 21435 | CD, `EE_13_14` | 34 | 2048 | `eeu_nok_nok_12Q4_20130205p` (`.reduced_hnr.cpr`); bg, cz, ee, hr, lv, lt, hu, pl, ro, si, sk | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; `BLOCK_MAP` entry for `0x04` is 0 / 0 although 26,562 such blocks exist; all `0x0E` blocks CF 0; `0x13` text 508 B |
| 21440 | CD, `N_FR_13_14` | 34 | 2048 | `fra_nok_nok_12Q4_20130411p-n`; ad, es, fr, mc, ch | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; `0x13` text 502 B |
| 21441 | CD, `S_FR_13_14` | 34 | 2048 | `fra_nok_nok_12Q4_20130411p-s`; ad, es, fr, mc, ch | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; same countries as 21440, only the `-n` / `-s` suffix tells them apart; `0x13` text 502 B |
| 21475 | CD, `MRE_13_14` | 34 | 2048 | `eurl_nok_nok_12Q4_20130418p` ("europe-light"); 24 countries | karpilin (local 2026-12-29) | `+0x22` = 8, `calibrate()` 8; `0x0A` has no section 3; `0x07` category list is only [48]; most TMC of the set (2,689 `0x17` blocks); `0x13` text 513 B |
| 21729 | DVD (`DB_0` + `DB_1`) | 34 | 512 | `weu_hw_her_bmw_2016_q4_20170125b`, navteq, BMW, Western Europe; 43 countries | karpilin (local 2026-12-29) | `+0x22` = `0x0060`, `calibrate()` 9; `0x13` text 610 B; 333,513 blocks |
| 21730 | DVD (`DB_0` + `DB_1`) | 34 | 512 | `eeu_hw_her_bmw_2016_q4_20170120b`, navteq, BMW, Eastern Europe; 42 countries (no gi) | karpilin (local 2026-12-29) | `+0x22` = `0x0060`, `calibrate()` 9; `0x13` text 610 B; 354,851 blocks; `0x0A` at sectors 9 and 14 |
| 21735 | DVD (`DB_0` + `DB_1`), image `HIGH_2019_13092018_POI_20210715.iso` | 34 | 512 | `eeu_hw_her_bmw_2017_q4_20180430b`, navteq, BMW, Eastern Europe; 42 countries (no gi) | karpilin (local 2026-12-29) | Eastern Europe sister of 21734, **not** 21734; `+0x22` = `0x0060`, `calibrate()` 9; `0x13` text 608 B; 388,659 blocks; the image is a **modified** copy (POI layer added 2021-07-15, see below) |
| (a DB-REL 30 disc) | ? | 30 | ? | ? | lugovskovp | `0x13` 16-byte constant seen on it |

## Superblock of CD-ID 20407 (screenshot, lugovskovp, issue #6)

Sector 0, 512-byte unit, read from a hex editor:

```
0x00  00000001 00120000 00600001 00000701      BLOCK_ID, type 0x12; {0x60, 1}; 0x0701
0x10  000C0011 00000002 00010022 0000000C      +0x1A = 0x0022 = DB-REL 34
0x20  00010060 0068001F 00A6005D 02000001      +0x22 = 0x0060; {0x68, 31}; {0xA6, 93}
0x30  00000000 06E679AA 0BB1DE1F 28C7B2B8      16 opaque bytes at +0x34
0x40  17569F41 00000701 000C0011 021C0019      a second service record at +0x44
0x50  107ACFD8 0DAB93B6 28C7B2B8 17299470      16 opaque bytes at +0x50
0x60  00000304 00010000 | 0000 0001 0002 0003 … S0 record (0x304 = the 0x07 block); the list 0..30 at +0x68
```

- `+0x22` = `0x0060`, the same as on both DVDs, so the disc takes **16 bits** (subrel >= 9). It is
  not the counter-example to `+0x22` that the issue was hoping for, and it does not contradict it.
- The structure is the DVD one: S0 at `0x60` with the `0x07` block `0x304`, the 31-entry list at
  `0x68`, the `RECORD_SIZE_TABLE` at `0xA6` with 93 pairs.
- Two 16-byte opaque values at `+0x34` and `+0x50` share their third word (`28C7B2B8`). Unlike the
  `0x13` constant (111,111,111 × 1..4) they are not a simple pattern; meaning unknown. Not compared
  with the other discs yet.
- Before this disc was seen, the 16-bit width could only be inferred for it. It is the data
  point the roadmap (item 9) asked for, but it does not test the `< 9` branch. That branch is now
  tested on the eleven 2013/14 CDs (next section). The superblocks of CD-ID 21594 and CD-ID 2952
  themselves are still not read.

## BMW HIGH 2013/14 CD set (CD-IDs 21425..21486, local 2026-12-29)

Eleven CloneCD images (`.ccd` / `.cue` / `.img` / `.sub`), folder "BMW HIGH Navigation CD 2013-2014 -
VDO Dayton".

### The `< 9` branch of `+0x22`

All eleven are DB-REL 34 with superblock `+0x22` = `0x0008`, and the data needs subrel 8 (CODEC-0031..CODEC-0033,
`uv run python evidence/checks/subrel_links.py dataset/GBR_IR_13_14.img --expect 8`):

```
0x20  00010008 0068001F 00A6005D 08000001      every CD of the set
0x20  00010060 0068001F 00A6005D 02000001      the DVDs (21708, 20407, 21729, 21730, 21735)
```

- `calibrate()` returns 8 on all eleven.
- Every type `0x00` tile of every disc was decoded and run through `check()` of
  `tools/verify/oracle_type00.py`: CF=0 21,174 / 21,174; CF=1 at subrel 8 393,241 / 393,241; CF=1 at
  subrel 9 7,498 (1.9%).
- The 1.9% are not correct decodes. The oracle does not look at the section 6 neighbour
  references. `subrel_links.py` checks that S6 `+8` names an existing `0x00` block and `+12` a record of
  its S6. Over all CF=1 tiles 10,134,400 / 10,134,400 references are good at subrel 8, and 1 at subrel 9
  (on GBR_IR, taken as a chance hit).
- `0x0E` S2 links (13-bit against 15-bit `val1`), all blocks: CF=1 at subrel 8 28,792,548 /
  28,792,548 links good in 93,899 / 93,899 blocks; at subrel 9 1.1% of links and no block fully
  good; CF=0 9,081,297 / 9,081,297.
- The CF=1 totals are re-run with `--tiles 0 --blocks 0` (all blocks, minutes per disc); the registry
  checks take a sample of about 400 tiles and 60 blocks. The CF=0 totals and "no block fully
  good" are from a one-off scan that is not in the repo.
- So a DB-REL 34 disc with `+0x22` < 9 exists and takes the 14 / 13-bit widths (the case CODEC-0013
  lists as untested). **Still open:** on every one of these CDs subrel 8 comes with the 2048-byte
  unit, so the data cannot say which of the two selects the widths. That needs a disc with 512 and
  < 9, or 2048 and >= 9.
- `+0x2C` (u16) is `0x0800` on all eleven CDs and `0x0200` on every 512-unit superblock seen
  (21708, 20407, 21729, 21730, 21735; ARCH-0085, partial). It looks like the sector unit in bytes, not the
  "BLOCK_ID -> sector 512, length 1" of `01-architecture.md` §3.1. Inferred from the data; no
  firmware reader is known. To check: the 2007 Master CD (expected `0x0200`), 21594 and 2952
  (expected `0x0800`).

### Identity and format

| CD-ID | Disc | `/carindb` bytes (2048-byte sectors) | Blocks | `0x00` tiles (CF=1) | CF 0 / 1 | PVD created (2013) |
|---|---|---|---|---|---|---|
| 21425 | BNL | 204,085,248 (99,651) | 35,063 | 12,542 (12,289) | 17,372 / 17,691 | 04-08 |
| 21426 | CE | 659,111,936 (321,832) | 116,070 | 42,475 (40,940) | 58,554 / 57,516 | 04-08 |
| 21429 | GER | 658,794,496 (321,677) | 113,595 | 40,393 (38,315) | 60,272 / 53,323 | 04-08 |
| 21430 | GRE_IT | 637,528,064 (311,293) | 119,118 | 50,112 (45,187) | 57,229 / 61,889 | 04-08 |
| 21431 | SCA | 623,865,856 (304,622) | 120,612 | 44,044 (42,355) | 68,826 / 51,786 | 04-08 |
| 21435 | EE | 733,470,720 (358,140) | 112,752 | 49,032 (47,791) | 59,448 / 53,304 | 04-08 |
| 21440 | N_FR | 530,937,856 (259,247) | 96,686 | 35,403 (34,632) | 44,611 / 52,075 | 04-12 |
| 21441 | S_FR | 620,869,632 (303,159) | 113,566 | 43,116 (42,264) | 50,158 / 63,408 | 04-12 |
| 21462 | GBR_IR | 430,526,464 (210,218) | 72,065 | 25,627 (24,558) | 38,083 / 33,982 | 04-18 |
| 21475 | MRE | 549,552,128 (268,336) | 82,035 | 20,296 (17,266) | 45,499 / 36,536 | 04-26 |
| 21486 | SPA_POR | 734,840,832 (358,809) | 134,108 | 51,375 (47,644) | 78,135 / 55,973 | 05-03 |

The same on all eleven (`evidence/checks/cd_layout.py`, ARCH-0077..ARCH-0079):

- **Not CD-i Bridge.** PVD system id `CD_<CD-ID>_5001` (not `CD-RTOS CD-BRIDGE`), volume `NAV_DB`,
  set `CARIN`, publisher `MapScape B.V.`, preparer `Digital Maps`, no `CDI` directory. Every sector
  is Mode 2 Form 1 (user data at +24), submode `0x08`, file / channel 0 / 0, no `0x88` end-of-file
  submode, no Form 2 sector. These are CloneCD images of unknown origin, so whether this is how the
  discs were pressed could not be determined.
- Root files: `BIBLIOGR` (LBA 22, 144 B), `COPYRIGH` (622 B, ©2013 Continental Automotive GmbH),
  `ABSTRACT` (645..657 B), `CARINET` (757,760 B), `carindb` (LBA 395).
- `BIBLIOGR`: `DB-REL 34`, `BSW-REL 91.0 91.1 92.5 92.7 92.8 93.0 93.1 93.3 93.6 94.0 94.3 95.3 95.6
  95.7 95.8 96.0 96.1 96.2 97.0 98 10 11`.
- `ABSTRACT`: `Tool :5001`, `Medium :Master CD`, `Type :non C-IQ`, `Event Texts
  :carinet16s2048.20080318`. The probed unit (2048) agrees with it.
- `CARINET` is byte-identical on all eleven (SHA-256 `563ace5e…2549322`) and counts in 2048-byte
  sectors with root BLOCK_ID `0x00000001`: 1,493 events in 11 sets, 49 blocks, 0 failures
  (`tools/verify/check_carinet.py`, ARCH-0087). Events and phrases are the same as on DVDs 21729, 21730 and 21735.
- The block chain covers `/carindb` with no gap. **No CF=2 (zlib) block on any disc**; the longest
  block is 8 sectors.
- System blocks `0x12`, `0x13`, `0x07`, `0x0B`, `0x0A` at sectors 0..4, one sector each, CF 0. So
  `0x13` is at **sector 1, plain**, as on CD-ID 5944 (DB-REL 26), and not at sector 2 zlib as on the
  DVDs. Its 16-byte constant is 111,111,111 × 1..4.
- `RECORD_SIZE_TABLE` `{0xA6, 93}`, every value equal to the DVD table (`T[0x46]` = 100; ARCH-0083).
- `0x13` text: `oem: nok` on every disc; BMW is named nowhere on the discs, only in the folder
  name. `supplier: navteq` is filled in only on GBR_IR, SPA_POR and MRE and blank on the other
  eight. Conversion tool `prod_<date>/nok2012q2`. Only GBR_IR lacks the line "rds/tmc included".

### Country records (`0x0A`, one plain block at sector 4, 56-byte records)

`evidence/checks/cd_countries.py`, ARCH-0080..ARCH-0082.

- 68 records over the eleven discs. `LEFT_HAND` (`+0x24`) is 1 only for ie and gb (GBR_IR and
  MRE). **Gibraltar is 0** on SPA_POR and on MRE (issue #25, ARCH-0028).
- The four u16 at `+0x1C` ("speed constants", issue #1) are 500, 300, 1000, 500 in all 68 records;
  the four u32 at `+0x08` are 11, 22, 33, 44. There is no `europe` record.
- Every `COUNTRY_ID` matches the repo table. `0x07` SECTION_2 matches the `0x0A` fields on all 68.
- `COVERAGE` (`+0x2C`) is 0 on every record, a third pattern next to the DVDs (3 / 1) and the
  2007 CD (2 / 0). REGION is `---` (`2D 2D 2D 00` at `+0x32`), three characters, not `--`.

### Superblock lists

`evidence/checks/sb_lists.py`, ARCH-0083..ARCH-0086.

- Coverage boxes A (`+0x34`) and B (`+0x50`) differ on nine discs and are **equal** on GER and
  GRE_IT. N_FR and S_FR have almost the same boxes, so the box does not tell north from south.
- `BLOCK_TYPE_LIST` `{0x68, 31}` is not "the types present": ten discs list `0x19` / `0x1A` / `0x1B`
  and hold no such block (only GER does). GBR_IR omits `0x17` / `0x18`, which it lacks.
- `BLOCK_MAP` is `{0x21C, 25}` (23 on GBR_IR). The types that never get an entry are `0x08`, `0x09`,
  `0x19`, `0x1A`, `0x1B`, also where they exist (GER, DVDs 21729, 21730, 21735). On a disc with 30 types that is
  the 5 missing entries of CONFLICTS C3; for 21708 this is inferred, not read. First and last pointer are the first and
  the last block of the type on every CD and on 21729 and 21730, except `0x04` on EE (0 / 0). On DVD 21735 the `0x06` entry
  does not match, as expected from its added POI layer (below).

### TMC and POI

| Disc | `0x17` / `0x18` blocks | TMC tables | Location records | `0x06` blocks / records |
|---|---|---|---|---|
| BNL | 145 / 2 | be, nl | 16,739 | 619 / 195,687 |
| CE | 1,118 / 4 | at, ch, de, it | 117,245 | 1,583 / 514,405 |
| EE | 142 / 1 | cz | 17,324 | 2,646 / 698,399 |
| N_FR | 234 / 2 | fr, ad | 24,895 | 1,215 / 312,807 |
| S_FR | 234 / 2 | fr, ad | 24,895 | 1,332 / 359,226 |
| GBR_IR | 0 / 0 | none | 0 | 1,657 / 466,364 |
| GER | 396 / 1 | de | 45,865 | 1,520 / 505,722 |
| GRE_IT | 457 / 1 | it | 41,416 | 1,502 / 410,698 |
| SCA | 751 / 4 | dk, fi, no, se | 86,314 | 1,908 / 226,271 |
| SPA_POR | 299 / 1 | es | 26,200 | 1,287 / 322,460 |
| MRE | 2,689 / 14 | ad at be ch cz de dk es fi it nl no se fr | 288,717 | 2,084 / 302,531 |

MRE road tiles reference TMC table `0x0AC` (UK), which the disc does not carry (2,210 of 43,272
sampled triples). The `0x07` category list has 44 codes on ten discs and only [48] on MRE.

### Road, house-number and TMC checks

`road_s4_graph.py --stride 200` (ROAD-0056), `road_0e_links.py --stride 200` (ROAD-0057), `assert_house_numbers.py`
(ROAD-0058) and `tmc_record_size.py --stride 1 --expect 100` (TMC-0031, TMC-0032), all in `evidence/checks/`. No bad node,
link or tile reference on any disc. The road claims are registered for GBR_IR and SPA_POR; the same commands
pass on the other nine.

| Disc | S4 tiles / segments | `0x0E` blocks / links | `0x04` blocks, each with its own tile | `0x0E` range = `0x04` envelope (60 blocks) | `0x17` blocks with 100-byte records |
|---|---|---|---|---|---|
| BNL | 62 / 11,206 | 22 / 7,200 | 12,470 | 16,011 / 16,123 = 99.3% | 145, 6 of them with a first string no record names |
| CE | 213 / 33,505 | 62 / 18,630 | 39,356 | 11,393 / 11,620 = 98.0% | 1,118 |
| GER | 202 / 34,679 | 56 / 19,132 | 40,124 | 15,865 / 16,133 = 98.3% | 396 |
| GRE_IT | 244 / 35,695 | 77 / 23,688 | 27,997 | 9,101 / 9,192 = 99.0% | 457 |
| SCA | 217 / 34,593 | 50 / 16,233 | 40,566 | 15,208 / 15,299 = 99.4% | 751 |
| EE | 243 / 41,818 | 51 / 17,812 | 26,562 | 9,604 / 9,787 = 98.1% | 142 |
| N_FR | 174 / 28,047 | 72 / 20,849 | 31,678 | 8,234 / 8,314 = 99.0% | 234 |
| S_FR | 216 / 35,214 | 90 / 26,198 | 35,944 | 8,588 / 8,675 = 99.0% | 234 |
| GBR_IR | 128 / 21,969 | 47 / 15,398 | 23,421 | 9,584 / 9,647 = 99.3% | none on the disc |
| MRE | 101 / 13,978 | 10 / 3,562 | 15,193 | 7,637 / 7,741 = 98.7% | 2,689, 6 of them with a first string no record names |
| SPA_POR | 249 / 39,455 | 80 / 22,106 | 39,868 | 11,519 / 11,667 = 98.7% | 299 |

Not in the registry, but the commands work on the images: `tools/verify/check_tmc_locations.py IMG --s12 --stride 100`
passes on the ten discs with TMC (the UK table on MRE apart, above), and `tools/verify/oracle_scale_layers.py --iso IMG` passes on every
block of six discs (first item below).

Not explained:

- 22 `0x1D` blocks fail the scale-layer `s1_xy` rule (GBR_IR 8, SCA 10, BNL 2, N_FR 1, S_FR 1), CF=0
  ones included. The examples printed all hold the same point X, Y = 1888006299, 424957971.
- `Tile00.parse` rejects some valid tiles (10 of 514 sampled on SPA_POR: "S2[1] +6: 4 is not a
  record boundary of S14").
- `check_spatial_index.py` and `check_tmc_index.py` do not run on CDs (hard-coded sector numbers),
  so GER's `0x19`..`0x1B` blocks are unchecked. `discverify` was not tried on the CDs.

### Image hashes (SHA-256 of the `.img`, raw 2352-byte sectors)

| CD-ID | `.img` bytes | SHA-256 |
|---|---|---|
| 21425 | 235,388,160 | `6b3c9aeca28a16262b518af3173a62c743b86cabd53bcfb560798ebd6d19094b` |
| 21426 | 757,983,744 | `aa8a1062321fe632a75ae7b342374c1ce14970b6875dba8c7dd906f9bd3de6ac` |
| 21429 | 757,607,424 | `1b0fbe7cfb18659e089049d9a499becc81179b461e775ce081044880155d537a` |
| 21430 | 733,184,256 | `733702d8674199b837704edc414735594dc8cc799ed33f1b3235a428d389df3b` |
| 21431 | 717,491,712 | `526df09f685528ccd2b34ef8baa5697ad8a146f31406b6845a4b73cbd697cae0` |
| 21435 | 843,370,752 | `ac85b0f5f7ff6653b0f4e50a9bb7cc76770f0c002b5f80292084d218c5196ac2` |
| 21440 | 610,767,360 | `3f8912939a8a619fbca0de4508bb7f8231db4bd8f6eae052f57af0396a3bb5a2` |
| 21441 | 714,067,200 | `b781eab1f965e7ffa23a6786de42a3889cdc7370d45cfc6d88d63aa6b7b70208` |
| 21462 | 495,462,912 | `526369a76d4231351634b01f3c35f07a3cc4b3d991d4d1b780baf2b8e54f3899` |
| 21475 | 632,142,336 | `7e52e04312fba29a6a3d2619efdfef7dfaadda9996f22138b09bb0d67b2d445d` |
| 21486 | 844,951,296 | `a3ece467b6ca5e563642e9d2fb0af045d49a815101b1e6b42b501cbdb29dc02a` |

## DVDs 21729, 21730 and 21735 (local 2026-12-29)

Registry: the layout, block counts, country blocks, codec, POI, spatial index and TMC rows below are asserted by claims
ARCH-0088..ARCH-0107, GEO-0040..GEO-0046, CODEC-0034..CODEC-0038, TMC-0033..TMC-0035, ROAD-0059 and ROAD-0060
(`evidence/DISC-COVERAGE.md`). No claim covers the volume dates, the conversion tool, `CARINET`, `BSW-REL` and the TPD row.

All three: `DB_0` + `DB_1`, DB-REL 34, unit 512, `BSW-REL 10 11`, `+0x22` = `0x0060`, `calibrate()` 9,
`carinet16s512.20080318` with the same 750,592-byte `CARINET`, RST `{0xA6, 93}` equal to the 21708
table, `BLOCK_MAP` `{0x21C, 25}`, S0 = `0x304`, types `0x00`..`0x1E` without `0x05`, block chain
without gaps, `LEFT_HAND` set only for ie and gb. 21729 and 21730 sit in a folder labelled
"DVD 2018" but carry 2016 Q4 data mastered on 2017-02-10.

| | 21729 | 21730 | 21735 |
|---|---|---|---|
| Image | `NAV_DB_21729.ISO`, 4,689,526,784 B | `NAV_DB_21730.ISO`, 4,703,387,648 B | `HIGH_2019_13092018_POI_20210715.iso`, 4,629,286,912 B |
| SHA-256 | `5a63c9f81488c090e6f26f670d4db9c72bfdf830ad887bbdab176754c1dc4467` | `32a52d20d58e61931b13c53795186a8dfc4bdce70fe237e830e04a08a2c1d313` | `671bd71c89c0c5107f7e3eb115e3183703c1d5bd07073daa839becbffcc6cf45` |
| PVD system id / created | `DVD9_21729_5001` / 2017-02-10 | `DVD9_21730_5001` / 2017-02-10 | `DVD9_21735_5001` / **2021-07-15** |
| Build | `weu_hw_her_bmw_2016_q4_20170125b` | `eeu_hw_her_bmw_2016_q4_20170120b` | `eeu_hw_her_bmw_2017_q4_20180430b` |
| Conversion tool | `bladerunner_20170106_1` | `bladerunner_20170106_1` | `bladerunner_20180330` |
| `DB_0` bytes (sectors) | 2,147,446,272 (4,194,231) | 2,147,436,032 (4,194,211) | 2,147,436,544 (4,194,212) |
| `DB_1` bytes (sectors) | 1,357,813,760 (2,651,980) | 1,138,488,832 (2,223,611) | 1,432,054,784 (2,796,982) |
| `DB_1` first BLOCK_ID | `0x40000023` | `0x40000032` | `0x4000001D` |
| Blocks | 333,513 | 354,851 | 388,659 |
| CF 0 / 1 / 2 | 23,069 / 105,181 / 205,263 | 47,602 / 124,768 / 182,481 | 65,113 / 131,249 / 192,297 |
| `0x00` tiles (CF=1) | 96,782 (90,331) | 115,599 (106,800) | 122,631 (113,125) |
| Coverage box A | -28.83, 27.64 .. 149.99 E, 70.48 N | -9.16, 34.81 .. 150.00 E, 80.62 N | as 21730 |
| Coverage box B | -28.83, 27.64 .. 18.86 E, 60.83 N | 4.59, 34.81 .. 150.00 E, 80.62 N | as 21730 |
| `0x13` (sector 2, CF 2) text | 610 B | 610 B | 608 B |
| Countries (`0x0A`) | 43 + `europe`; blocks at sectors 9, 13 | 42 + `europe` (no gi); sectors 9, 14 | as 21730 |
| `0x06` blocks / records | 2,858 / 2,274,231 | 7,511 / 2,486,980 | 18,278 / 5,645,790 |
| `0x07` category list (40 codes) | ascending, as 21708 | ascending | code 28 where 48 should be, as on 21734 |
| `0x17` blocks / location records | 958 / 308,330 | 958 / 308,330 | 1,076 / 347,938 (as 21734) |
| `0x19` records / blocks | 92,320 / 279 | 92,326 / 279 | 93,199 / 282 |
| TPD directory | `NCCBEUFNM_EUW_20170209` | `NCCBEUFNM_EUE_20170209` | `NCCBEUFNM_EUE_20180508` |

Superblock, first `0x60` bytes (21730 and 21735 are identical up to `0x21F`; only `BLOCK_MAP`
pointers differ after that):

```
21729  00000001 00120000 00600001 00000801   000C0012 00000201 00010022 0000000C
       00010060 0068001F 00A6005D 02000001   00000000 00636970 0926F69C 3B99D4FE
       17569F41 00000701 000C0012 021C0019   00636970 0926F69C 102D9618 1424A443
21730  00000001 00120000 00600001 00000801   000C0011 00000201 00010022 0000000C
       00010060 0068001F 00A6005D 02000001   00000000 06E679AA 0B86DA30 3B9A7ACA
       1AB2A3C0 00000701 000C0011 021C0019   0B746788 0B86DA30 3B9A7ACA 1AB2A3C0
```

### 21735: a remastered image with an added POI layer

`HIGH_2019_13092018_POI_20210715.iso` is CD-ID 21735 (`BIBLIOGR`, `ABSTRACT`, PVD), the Eastern
Europe disc of the release whose Western Europe disc is 21734 (`weu_…_2017_q4_20180430b`). It is not
the image as mastered:

- The PVD carries an UltraISO signature and the date 2021-07-15; `DB_0` and `DB_1` are dated
  2021-07-15, the other root files 2018-05-09. Publisher and preparer are in upper case.
- After the last `0x19` block (sectors 6,817,925 and 6,817,926), where 21729 and 21730 end, come 43 `0x08`, 6,427
  `0x09` and 10,371 `0x06` blocks (173,359 sectors, 88,759,808 B), none of them compressed.
- The `0x07` directory's POI layer points at the new grid (`0x68088730`); `BLOCK_MAP` still names
  the old one (`0x26B2EB60`), which stays on the disc unreferenced (6 `0x08`, 2,114 `0x09`, 7,907
  `0x06` blocks; `discverify lint` counts 10,024 unreachable blocks, 0 on the other two DVDs, because `BLOCK_MAP`
  still names three of the 10,027).
- The new layer repeats all 2,806,167 original POI records (the 4 bytes at `+0x0C` differ on 293,914
  of them) and adds 33,456 records of category 28 with zero link and zero POI_ID, between 19.9 and
  158.7 E, 42.0 and 69.5 N, densest near 35..40 E, 55..60 N. They have no name or detail record. They are most
  probably speed cameras (GEO-0046, partial): the TPD tree of this image has a table of 10,390 "SpeedCam" points
  (`ENG/TABLES/0/0010.URL`, coordinates in CARiN units), and 6,978 of them (67%) lie within 50 m of a category 28 record,
  against 38 (0.4%) when the table is shifted by 0.01 degrees.
- The TPD tree was changed too. `ENG/ENG.LSC` begins "BMW DVD ROAD MAP EUROPE HIGH 2019 DVD2 SL 13.09.2018" and lists the
  categories `SPEEDCAM` and `MOBILCAM`, which 21730 does not have; 100 entries carry other dates than 2018-05-09
  (2012-11-09 to 2018-11-12), among them the camera icons and tables. So the image was changed in more than one step.
- No unmodified 21735 is available, so other in-place edits cannot be ruled out; the structural
  checks show none.
- `discverify poi-patch` prints all of this and asserts it (ARCH-0105); on 21729 and 21730 it finds none of the signs
  (ARCH-0106).

**Consequence for 21734 (inferred; that image was not at hand for this check).**
`dataset/High_2019_WE_SC_SL.bin` shows the same three signs: category 28 in place of 48, zero-link
`0x06` records, and an unreferenced old `0x06` grid (`evidence/DISC-COVERAGE.md` differences 3 to 5,
`02-geo.md` §7.3). Its count fits "every original record twice, plus the additions":
(5,118,481 - 68,353) / 2 = 2,525,064 exactly. The `SL` of its file name is also in the text quoted above, and `SC` may stand
for speed cameras. Those differences from 21708 may therefore be a later
patch and not the edition (ARCH-0107, hypothesis). The lint of 21734 already says that `BLOCK_MAP` names blocks of the
unreferenced grid (`13-pointer-catalog.md`), as on 21735. To decide it:
`discverify poi-patch dataset/High_2019_WE_SC_SL.bin` prints whether the PVD holds "ULTRAISO", which blocks follow the
last `0x19` block, `BLOCK_MAP`'s `0x06` index and the comparison of the two layers.

### `discverify` on the three DVDs

With the profiles of the three discs in `src/profile.rs`. The full table is in `evidence/DISC-COVERAGE.md`.

| Check | 21729 | 21730 | 21735 |
|---|---|---|---|
| `layout`, `system-blocks`, `frame-poi` | pass | pass | pass (values of the changed image) |
| `subrel --expect 9` | pass | pass | pass |
| `oracle-type00`, all tiles | pass | pass | pass |
| `oracle-scale-layers` | pass | 2 of 13,827 `0x16` CF=1 blocks fail | 2 of 13,958 fail |
| `tmc-locations` | pass | pass | pass |
| `tmc-locations --s12 --stride 100` | pass | fail: 1,726 of 82,500 codes not in their table (limit 1%) | pass |
| `tmc-index`, `--geometry` | pass | pass | pass |
| `country-s2` | pass | pass | pass |
| `spatial-index` | pass | 2 nodes fail | 1 node fails |
| `poi-patch` | original | original | patched |
| `lint`: bad pointers | 0 of 451,154,624 | 0 of 364,895,464 | 0 of 394,133,874 |

- The Eastern Europe discs have `0x0A` at sectors 9 and 14, 17 letters per `0x0B` block (not 18) and 42 `0x07` S2 records
  (not 43); `discverify` had the numbers of 21708 as literals and crashed there (ARCH-0096).
- **Scale layers** (CODEC-0036): one shape point per failing block. One is a single 64-unit step past the east edge of its tile
  at 29.755 E, 50.330 N, the other has Y = 65533, -3 as a signed number, at the south edge of its tile near 31.805 E,
  50.186 N. Both are at the same places on 21730 and 21735, so they come from the map data or the compiler and not
  from the POI patch; which of the two is not known.
- **TMC** (TMC-0034): every unresolved code is in the Norwegian table `0x31F`, which ends at 20362, while the road tiles
  of 21730 use codes up to 25240. 21729 has the same gap (28,133 of 11,441,420 triples, codes 20364 to 25239), below the limit.
  On 21735 5 of 8,682,742 triples do not resolve. Probably the 2016 Q4 tiles refer to a newer location list than the table (inferred).
- **Spatial index** (GEO-0044, GEO-0045): the nodes, all in the `0x03` layer, store an item side half as large as their tiles need.
  Every tile is still found. Not explained.
- **`lint`** as a whole fails on all three. On 21730 and 21735 it repeats the failures above; on 21729 and 21735 its census also names
  one column that looks like a pointer and is a chance hit (ARCH-0104).
- The UK TMC table starts at code 32000 on 21729 and 21730, and at 1 on 21735.
