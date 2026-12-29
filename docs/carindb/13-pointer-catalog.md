# Pointer catalog: everything in a CARiN DB that names another place, and the lint that follows each one

Goal: say, for any image, whether every pointer of every block still lands where it must. The writer moves and edits blocks
(`11-writer-design.md`); this is the list of what has to follow. `discverify lint <iso>` implements it (`tools/discverify/src/ptrlint.rs`)
and reads the whole disc, no sampling.

How the list was made: the layouts of `01-architecture.md` (sections 3, 4), `02-geo.md` (7.3, 8) and `03-road-network.md` (6.3 to 6.7), then a
**census** that does not depend on them (below). The census found three classes of pointer the documents do not list; they are marked **new**.

Kinds of pointer, and how each is checked:

- **BLOCK_ID**: `sector << 8 | length`. The block starts at that sector, has that length and the type the field needs.
- **BLOCK_ID + offset (+ count)**: as above, and the offset is the start of a record of the named section of the target (`record size`
  from the RECORD_SIZE_TABLE; the descriptor's count, plus the sentinel record where there is one), and a run of `count` records stays inside it.
- **in-block offset**: a record boundary of a section of the same block, or the start of a NUL-terminated string.
- **pairs that must agree**: chains (next / previous), S6 twins (they close a cycle), `0x04` count = segments of its tile.

## Table

| Holder | Field | Names | Rule checked |
|---|---|---|---|
| `0x12` superblock | `+0x0C`, `+0x44` | `0x0B` | BLOCK_ID |
| | `+0x14` | `0x13` | BLOCK_ID |
| | S0 `+0x60` | `0x07` | BLOCK_ID |
| | BLOCK_MAP, 25 x (`+4` index, `+8` first, `+0x0C` last) | `0x08` / block of that type | BLOCK_ID |
| `0x13` | three (offset, length) pairs `+0x14`, `+0x18`, `+0x32/+0x34` | strings | inside the block, end on a NUL |
| `0x07` | layer directory `+0x14 + 28 i`, BLOCK_ID | `0x08` (`0x1B` for layer 8) | BLOCK_ID; and the run of consecutive `0x08` blocks from it holds N x N entries |
| | trailer `+0x168` | optional block | BLOCK_ID when not 0 |
| | `+0x170`, S0 names, S1 country names | strings | string start |
| | S1 `+0` | `0x18` | BLOCK_ID |
| | S1 `+0x10` (offset, count) | COUNTRY_ID list | inside the block |
| `0x0B` | 18 records, BLOCK_ID, offset, count | `0x0A` S0 | BLOCK_ID + run of 8-byte records |
| `0x0A` | S0 name, REC_OFF | string, S1 record | string start, 56-byte boundary |
| | S1 `+0` (offset `+4`, count `+6`) | `0x0D` trie records | BLOCK_ID + run of 12-byte records |
| | S1 `+0x18/+0x1A` | own S3 | boundary, run |
| | S3 `+0` (offset, count) | `0x11` trie records | BLOCK_ID + run |
| `0x0D`, `0x0F`, `0x11` | trie record `+0` (offset `+6`, count `+8`, leaf `+5`) | leaf: `0x0C` / `0x0E` / `0x10` S0 (8-byte records); inner: same type (12-byte records) | BLOCK_ID + run |
| `0x0C` | S0 name, post town, pointer into S1 | strings, S1 record | string start, 24-byte boundary |
| | S1 `+0` (offset, count) | `0x0F` trie records | BLOCK_ID + run |
| | S1 `+8/+0xA` | own S3 | boundary, run |
| | S1 `+0x0C`, `+0x10` | segment of a `0x00` tile (S4) | BLOCK_ID + 32-byte boundary |
| | S3, S5 `+0` (offset, count) | `0x11` trie records | BLOCK_ID + run |
| | S3 `+0x0A` BRANDS | own S5 record (one value when there is no S5) | boundary, non-decreasing |
| | S5 `+8` brand name | string | string start |
| | header `+0x28` next, `+0x2C` previous | `0x0C` | **new**: BLOCK_ID, and next.previous = this block |
| `0x0E` | S0 street name, locality | strings | string start |
| | S0 `+6` | S1 record | 6-byte boundary |
| | S1 `+0` (+ span `+2`) | S2 run | 24-byte boundary, run |
| | S2 `+16`, `+20`, `+22` | run of segments of a `0x00` tile | BLOCK_ID + S4 boundary + run |
| | header `+0x28` / `+0x2C` | `0x0E` | **new**: chain, both directions |
| `0x04` | `+0x0C` | `0x00` tile | BLOCK_ID; record count = segments of the tile |
| `0x06` | `+0` (offset `+4`) | `0x10` S0 record; 0 with offset 0 and POI_ID 0 = a POI that is only drawn (category 28 on 21734) | BLOCK_ID + 8-byte boundary |
| | `+0x0C` brand | string | string start |
| `0x10` | S0 name, locality, DETAIL_PTR | strings, S1 record | string start, 40-byte boundary |
| | S1 `+8` LINK_PTR (0 = none) | own S4 record | 8-byte boundary |
| | S1 text fields `+0x0C .. +0x22` | strings | string start |
| | S4 `+0` (offset `+4`) | segment of a `0x00` tile | BLOCK_ID + 32-byte boundary |
| | header `+0x28` / `+0x2C` | `0x10` | **new**: chain, both directions |
| `0x08` | S0 entries | `0x09` | BLOCK_ID |
| `0x09` | S0 item pointers | own S1 entry | 4-byte boundary |
| | S1 tile list | tile blocks (`0x00`-`0x03`, `0x06`, `0x14`-`0x16`, `0x1C`-`0x1E`) | BLOCK_ID |
| `0x00`-`0x03` tiles | `+0` | itself | equals the block's own BLOCK_ID |
| | `+0x54` | its `0x04` block | equals the `0x04` block that names the tile (0 if none); `+0x50` is a coordinate on the DVDs |
| | `+0x58` | coarse parent | BLOCK_ID |
| | S6 `+8` (offset `+12`) | S6 record of the neighbour tile | BLOCK_ID + 16-byte boundary; the twins form a cycle back (2 to 4 tiles meet at a corner) |
| | S8 grid | tile one level down | BLOCK_ID |
| | S9 `+0` | neighbour tile | BLOCK_ID |
| | S10, S13 `+0` (offset `+4`) | segment of the same-level tile | BLOCK_ID + S4 boundary (26 bytes for coarse tiles) |
| | in-block: S4 `+0/+2` nodes, `+4` shape, `+6/+8` next, `+0x12/+0x14/+0x16` ranges, S5/S6 `+4`, S2 and S14 names | own sections | `oracle00` for `0x00`; the same rules written for `0x01`-`0x03` (26-byte records) |
| `0x17` | `+0x0C` next, `+0x10` previous | `0x17` | BLOCK_ID (chain checked also by `tmc-index`) |
| | record `+0x28`, `+0x2C` (offset `+0x30`, `+0x32`) | segment of a `0x00` tile | **new**: BLOCK_ID + 32-byte boundary |
| `0x18` | S0 `+0` | `0x17` | BLOCK_ID (first code: `tmc-index`) |
| `0x19` | `+0x0C`, `+0x10`; record `+4` (offset `+0x14`); `+0x08/+0x0C` (offsets `+0x16/+0x18`) | `0x19`, tile segment, `0x19` record | BLOCK_ID (+ offset) |
| `0x1A`, `0x1B` | S0 `+0`, `+0x0C` | `0x19`, `0x1A` | BLOCK_ID |
| scale layers `0x14`-`0x16`, `0x1C`-`0x1E` | S0 .. e5 pointers, names | own sections | `oracle-scale-layers` on every block; they hold no BLOCK_ID |
| road tile S12 | (direction, code, table) triples | `0x17` records | `tmc-locations --s12 --stride 1` |
| whole disc | every block | reachable from the superblock over the pointers above | no block that nothing reaches (21734: the unreferenced grid, see below) |
| whole disc | spatial index | grid runs hold N x N cells, every `0x09` is in one grid, items of a tile = its box, every tile reached, tile found at the centre of its box, road layer parameter 0 = highest road class | `spatial.rs` (`discverify spatial-index`; port of `check_spatial_index.py`) |

## What the census found that the documents did not say

The census (`lint` prints it) takes every decoded block, reads every 4 bytes at even offsets big-endian, and keeps those that are the BLOCK_ID of
a block that exists. Words a check resolved are explained. For the others it counts, per record column, how many records hold one and which block
type they name. A pointer column names one type, in many distinct values, in a large share of the records; data does not. Words that name the
blocks at the very start of the disc (`0x07`, `0x0A`, `0x0B`, `0x12`, `0x13`: small integers such as `0x304`, 2, `0x201`), constant values and
words naming a sector that is a multiple of 256 (the shape of a pair u16 + small u16) are not counted.

With the first version of the catalog the census flagged:

1. `0x0C`, `0x0E`, `0x10` header `+0x28` / `+0x2C`: in 100% of the blocks, naming a block of the same type: the **doubly linked chain of the parcels**.
2. `0x17` record `+0x28` / `+0x2C`: in 55% of the records, naming `0x00` tiles: two links to a segment (offsets at `+0x30` / `+0x32`), what
   `refs.rs::patch_17` already rewrote.
3. the `0x04` block of a tile is at `+0x54` of the tile (not `+0x50`, which is a coordinate; the `+80` of section 4.4.1 is the DB-REL 22 layout).

After adding them the census names no column on DVD 21708 or DVD 21734.

On DVD 21730 it names none either; on 21729 and 21735 it names one column each, and both are chance hits across two known fields
(ARCH-0104, partial): `0x00` S4 `+0x0E` on 21729 (the two bearing bytes, the class byte and `+0x11`), `0x11` S0 `+0x02` on 21735
(low half of the BLOCK_ID, the letter and the leaf flag, against the long runs of one-sector `0x09` blocks).
Read against the block table of the other disc the same columns hit about as often (0.21% and 0.96% of the words, against 0.24% and
1.14% on their own disc), so the hits do not depend on the disc the records belong to.

The pointers of the three discs: 451,154,624, 364,895,464 and 394,133,874, 0 bad (ARCH-0103).

## Results (`discverify lint`, whole disc)

| | DVD 21708 | DVD 21734 |
|---|---|---|
| blocks | 315,095 | 365,339 |
| pointers resolved | 429,860,073, 0 bad | 471,837,583, 0 bad |
| census columns no check explains | 0 | 0 |
| blocks the superblock cannot reach | 0 | 4,624: 21 `0x08`, 1,476 `0x09`, 3,127 `0x06` |

The 4,624 blocks of 21734 are the grid of `02-geo.md` 7.3 ("an unreferenced grid": 22 `0x08` blocks, one of them named by the BLOCK_MAP as
the first of its type, 1,476 `0x09` and 3,129 `0x06`, two of them first / last of their type). They are a property of the source disc. For an
edited image `lint --baseline <source>` requires that no type has more unreachable blocks than the source had.

Facts that came out of the run, not in the documents before:

- A node shared by three or four tiles (a tile corner) has S6 twin pointers that form a cycle, not a pair: 50 of 3.9 M on 21708.
- `0x06` records with BLOCK_ID 0 exist on 21734 (68,353, category 28): no `0x10` block, offset 0, POI_ID 0.
- `0x0C` blocks with an S3 and no S5 carry one more 12-byte record after S3 (`BRANDS` holds a single value).
- `S10` and `S13` entries point at a tile of their own level (coarse tiles have S10 entries into coarse tiles).

## What the lint cannot say

- **Semantics are not pointers.** That a street's house-number ranges equal the envelope of its `0x04` records (98.8%, `03-road-network.md` 6.4),
  that a POI_ID matches its `0x10` detail, that a coordinate is where it should be: not checked here.
- **The unit.** A disc that passes has every pointer resolved; whether the firmware accepts a rewritten or relocated block was never run on a unit.
- **The census is statistical.** It finds a pointer column that is present in at least 0.2% of the records, names one block type and holds many
  distinct values. A pointer field used in a handful of records of a few blocks would not show. The corruption self-test
  (`lint --selftest`: one pointer of each of 44 classes altered in memory, the matching check must report it in the right block; passes on both DVDs) covers the classes of this table.
- **A wrong pointer to a block that fits.** A BLOCK_ID that is off but names an existing block of an allowed type and the right length
  passes the pointer check. On DVDs 21730 and 21735 the self-test misses its `0x09` S1 alteration (+1 sector) for this reason: the
  next sector starts another one-sector `0x06` tile. Of the S1 entries 6.1% (21729), 7.4% (21730) and 7.6% (21735) have such a neighbour.
  The self-test passes on 21729.
