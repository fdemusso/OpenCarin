# Conflicts between the docs

The visual site restates `docs/carindb/*.md` and `docs/fw/*.md`. Where two statements disagree, the
site draws the more recent or more careful one and shows a "DOCS CONFLICT" note on the page. Nothing
in the source docs was edited. Section references are `file#section`.

| # | Topic | Statement A | Statement B | Drawn | Page |
|---|---|---|---|---|---|
| C1 | Length of `BLOCK_TYPE_LIST` | `01-architecture#3.1`: 30 u16 at 0x68..0xA3, terminator at 0xA4 | `04-cf1-codec#9.11.7` and `09-known-discs`: descriptor `{0x68, 31}` | both, row marked Partial | disc-layout |
| C2 | What sits at superblock `+0x24` | `01-architecture#3.1`: a `BLOCK_ID` (sector 104, length 31) | `04-cf1-codec#9.11.7`: an `{offset, count}` pair for the type list | the later reading (B) | disc-layout |
| C3 | Number of `BLOCK_MAP` entries | `01-architecture#3.1`: one entry per type present, 25 | `01-architecture#1.2`: 30 types present | both, row marked Partial | disc-layout |
| C4 | Role of block type `0x0C` | `01-architecture#3.2.1` (S1 = road parcels, 16 B + 8 B bbox), `#4.6` (administrative parcel, partly hypothesis), `03-road-network#6.1` | `01-architecture#4.4.1`-`#4.4.2`, `06-objectives-roadmap#2`: city records (road-trie root, POI index, city centre) | B (checked on every `0x0C` block of two CDs, written on a CNI1) | block-types, firmware |
| C5 | Early empirical section sizes | `03-road-network#6.1`: `0x0A` 10 sections, `0x09` S1 about 488 B, `0x19` S0 about 49 B, `0x1B` S0 500 B, `0x00` 5-8 sections | `01-architecture#4.4`, `#4.7`, `#3.2.1`, `02-geo#7.3`: `0x0A` 4 descriptors, `0x09` S1 = u32 tile list, `0x19` 40 B records, `0x1B` one 22 B record, `0x00` 15 entries | B (per-field, later) | block-types |
| C6 | Size and content of `0x00` S1 | `03-road-network#6.6`: array of 24 B bounding-box structs | `01-architecture#3.2.1`: S0/S1/S2 share one 10 B record (`T[0x40]`); `06-objectives-roadmap#2`: S0, S1, S3 unknown | B, shown as unknown | road-graph |
| C7 | Status of `0x00` S3 | `06-objectives-roadmap#2`: unknown | `03-road-network#6.7`: S3 holds level groups (4 B records) | Partial | road-graph, status |
| C8 | `0x00` S4 as BSP tree | `03-road-network#6.6`: S4 is a BSP/QuadTree, `+0x06`/`+0x08` children | `03-road-network#6.7` (and a correction note in #6.6): next segment at start / end node | B | road-graph |
| C9 | `0x01`-`0x03` semantics | `03-road-network#6.2`: not verified, assumed identical to `0x00` | `03-road-network#6.7`, `06-objectives-roadmap#2`: 26 B coarse records, class rule, S8 level links checked | B | road-graph |
| C10 | Name of S13 | `06-objectives-roadmap#2`, #4 item 12: "section 13 marks" | `03-road-network#6.7` heading: "toll points" (Irish CD), and the same section shows they are not tolls on the 2007 CD | neutral "marks", Partial | road-graph |
| C11 | Parent-tile pointer offset in a tile header | `01-architecture#4.4.1`: `+84` | `06-objectives-roadmap#2`, `03-road-network#6.7`: `+88` on DB-REL 34, `+84` on DB-REL 22 | per disc (A was observed on the DB-REL 22 CD) | road-graph, coordinates |
| C12 | Where the sub-revision comes from | `04-cf1-codec#9.11.7`: picked from the data by `calibrate()`; CD 21594 the untested case | `06-objectives-roadmap#4` item 9 (2026-11-23): `CarinVolume.subrel` reads superblock `+0x22`, CD 2952 and 21594 still to test | B (later) | cf1-codec |
| C13 | Are CF=1 ports finished? | `04-cf1-codec` header: "no remaining ports needed for routing" | `06-objectives-roadmap#4` item 10: RR-vs-Mk3 diff still open for `0x0E` and `0x29`; `docs/fw/*.asm` listings are Mk3 | B, `0x0E` Partial | cf1-codec, status |
| C14 | RR and the `+0x18` pass | `fw/04-rr-rpmod-edge-record#2`: the RR gets `+0x18` only from plain tiles, no decoder reads the pass | `04-cf1-codec#9.11.12`, `06-objectives-roadmap#1`: RR reads it as pass `0x1B`, oracle passes on all CF=1 tiles | B (later) | cf1-codec |
| C15 | `dbd` search command id | `fw/02-dbq-engine-mechanics#5` table: search is `$2035` | trailing note in the same section: "the search query is `$203d`" (left from the superseded pass) | table (A) | firmware |
| C16 | `find_bbox` and the 98,304 grid | `02-geo#7.4`, `#7.5`: `find_bbox` and `QUADTREE_UNIT = 98_304` | `02-geo#7.3`: that grid is not a rule; `find_bbox` superseded | #7.3 | coordinates |

## Statements that were not drawn because they are ambiguous or incomplete

* `0x00` S0 and S1: the docs give a record size (10 B) but no semantics; drawn as unknown boxes only.
* `0x07` SECTION_2 (43 records): "dimension UNKNOWN" in `01-architecture#4.2`; not drawn.
* The two u16 at superblock `0x64`/`0x66` and the record at `0x2C`: no meaning stated. (2026-12-29: the u16 at `0x2C` equals the sector unit in bytes on every disc where both were read, ARCH-0085, partial.)
* `0x0C` sections S2 and S4: the roadmap row lists only S0, S1, S3, S5; the others are not described anywhere I could draw from.
* Orientation of the `cy` axis in an S8 level-link grid: "column-major (`cx * gh + cy`)" is given, the direction `cy` counts is not, so the grid is drawn unoriented.
* Which of the six `0x17` coordinate pairs is which, the bits of `+0x02` / `+0x05`, and the `flags >> 10` bits of S12: listed as open, not drawn beyond the open marker.
* The meaning of `+0x1C` (500/300/1000/500) in `0x0A` records: stated open; only listed.
* Whether CD 2952 and 21594 carry superblock `+0x22` values: the docs never state them, so the sub-revision table shows "not stated".

## Resolved in the source docs (2026-11-28, see `docs/DOCS-CORRECTIONS.md`)

The source docs were edited against the evidence registry; the site pages are not regenerated yet. Per conflict:

| # | Outcome in the source docs |
|---|---|
| C1 | Descriptor `{0x68, 31}` kept (30 types + the `0xA4` terminator); the "BLOCK_TYPE_LIST is 30 u16" statement is ARCH-0011 (verified). Still no registry claim for the descriptor itself |
| C2 | `01-architecture` §3.1 now shows `{0x0068, 31}`; the BLOCK_ID reading is marked disputed. **Open** (no claim) |
| C3 | Settled 2026-12-29 (ARCH-0084): the types without an entry are `0x08`, `0x09`, `0x19`, `0x1A`, `0x1B`, so 30 types give 25 entries. Measured on DVDs 21729 and 21730 and the eleven 2013/14 CDs; on 21708 and 21734 only the count (ARCH-0012) is known to fit |
| C4 | B wins: `0x0C` S1 is a 24-byte city record (ARCH-0031 verified; ARCH-0032 refuted). §3.2.1 rows and §4.6 corrected |
| C5 | B wins per field (ARCH-0045, ARCH-0041, ARCH-0040, GEO-0009); `03-road-network` §6.1 carries a superseded note |
| C6 | B wins: S0..S2 share the 10-byte `T[0x40]` (ARCH-0045); the 24-byte bounding-box reading is marked superseded in §6.6 |
| C7 | **Open**: no registry claim for the `0x00` S3 semantics; both docs now say so |
| C8 | B wins (ROAD-0003 refuted, ROAD-0002 verified); §6.6 marks the BSP text refuted |
| C9 | B, but only partial (ROAD-0031..ROAD-0033); §6.2 carries a superseded note |
| C10 | Neutral "marks": toll points only on the Irish CD (ROAD-0027 refuted as a general reading) |
| C11 | Per disc: `+88` on DB-REL 34 (ROAD-0008 verified), `+84` on DB-REL 22; both places now say so |
| C12 | `+0x22` (0x60 on the DVDs) and `calibrate()` (9) are two different numbers (FW-0038); the "subrel" columns say which one is meant. The case CD 21594 stood for (DB-REL 34 below 9) is verified on the 2013/14 CDs, where both numbers are 8 (CODEC-0031) |
| C13 | The "no remaining ports" sentence is struck; RR-vs-Mk3 for `0x0E` and `0x29` stays open (CODEC-0022 unknown) |
| C14 | **Not touched**: the contradiction sits in `docs/fw/04` §2 (another agent). The carindb docs say RR reads pass `0x1B` (CODEC-0019 partial) |
| C15 | Table (`$2035`) wins; the trailing `$203d` note is struck (FW-0035 refuted, FW-0034 partial) |
| C16 | `02-geo` §7.3: the 98,304 grid is refuted (GEO-0012); `find_bbox` marked superseded in §7.4 and §7.5 |
