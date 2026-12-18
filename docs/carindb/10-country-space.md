# Space per country on DVD 21734 (2019 edition, DB-REL 34)

Produced by `discverify country-space dataset/High_2019_WE_SC_SL.bin` (registry ARCH-0069 verified, ARCH-0070 partial).
Sizes are MiB of 512-byte sectors in `DB_0` and `DB_1` (3,525 MiB in all; the disc image is 4,458 MiB). This is a table to choose from,
not a decision which countries to keep.

## How a block is attributed

A block belongs to a country when it is reached, record by record, from that country's `0x0A` record: city trie `0x0D`, city entries of
`0x0C`, road-name trie `0x0F`, street records of `0x0E`, the `0x00` tiles their S2 links name and the `0x04` house-number block of each tile,
plus the `0x11` POI tries down to `0x10`. `0x18` TMC index blocks go to the COUNTRY_ID of their `0x07` S1 record. A block counted for
two countries is "shared". Tiles no street links to (775 sectors) take the country of the nearest linked tile (estimate).

Limits: a `0x0E`, `0x0C` or `0x10` block that mixes places is counted whole; a tile is attributed to the country of a street that links to
it, so border tiles can sit in the wrong country; the figures are for DB-REL 34, DVD 21734 only (DVD 21708 gives about 8 % less).

## Per country (MiB)

| ISO | COUNTRY_ID | Road tiles | House numbers | Names | POI | Total |
|---|---|---|---|---|---|---|
| fr | 0x049 | 312.1 | 25.2 | 392.0 | 31.2 | 760.5 |
| de | 0x051 | 223.4 | 22.7 | 186.0 | 41.7 | 473.8 |
| es | 0x0c4 | 215.2 | 15.3 | 181.0 | 31.8 | 443.3 |
| it | 0x069 | 180.6 | 15.0 | 216.9 | 28.6 | 441.1 |
| gb | 0x0df | 121.5 | 11.4 | 122.3 | 34.1 | 289.3 |
| pt | 0x0ac | 60.3 | 4.2 | 92.7 | 9.2 | 166.4 |
| nl | 0x096 | 38.5 | 4.8 | 33.2 | 8.3 | 84.8 |
| cz | 0x038 | 47.8 | 1.0 | 16.5 | 7.3 | 72.7 |
| at | 0x00e | 37.6 | 3.0 | 24.3 | 6.7 | 71.5 |
| ch | 0x0cd | 31.5 | 2.8 | 22.7 | 5.0 | 62.0 |
| be | 0x015 | 24.2 | 3.0 | 26.8 | 5.1 | 59.1 |
| dk | 0x039 | 23.6 | 2.8 | 21.3 | 5.9 | 53.5 |
| ie | 0x067 | 14.0 | 0.9 | 14.5 | 1.6 | 31.0 |
| si | 0x0bf | 13.2 | 1.2 | 6.1 | 1.8 | 22.2 |
| ru | 0x0b1 | 11.3 | 0.5 | 4.4 | 0.0 | 16.2 |
| se | 0x0cc | 3.1 | 0.2 | 1.2 | 0.0 | 4.4 |
| ua | 0x0dd | 2.7 | 0.1 | 1.5 | 0.0 | 4.3 |
| pl | 0x0ab | 2.3 | 0.2 | 1.5 | 0.0 | 3.9 |
| lu | 0x07c | 1.1 | 0.1 | 1.5 | 0.3 | 3.0 |
| ro | 0x0b0 | 1.7 | 0.1 | 1.2 | 0.0 | 3.0 |
| no | 0x0a0 | 2.0 | 0.1 | 0.7 | 0.0 | 2.8 |
| fi | 0x048 | 1.5 | 0.2 | 0.8 | 0.0 | 2.5 |
| gr | 0x054 | 1.0 | 0.0 | 0.5 | 0.0 | 1.5 |
| rs | 0x0f5 | 0.6 | 0.0 | 0.3 | 0.0 | 0.9 |
| bg | 0x021 | 0.5 | 0.0 | 0.2 | 0.0 | 0.8 |
| hu | 0x061 | 0.5 | 0.0 | 0.2 | 0.0 | 0.7 |
| hr | 0x035 | 0.4 | 0.0 | 0.3 | 0.0 | 0.7 |
| lt | 0x07b | 0.4 | 0.0 | 0.2 | 0.0 | 0.6 |
| by | 0x014 | 0.5 | 0.0 | 0.1 | 0.0 | 0.6 |
| sk | 0x0be | 0.4 | 0.0 | 0.1 | 0.0 | 0.6 |
| lv | 0x075 | 0.4 | 0.0 | 0.1 | 0.0 | 0.5 |
| ba | 0x01b | 0.3 | 0.0 | 0.1 | 0.0 | 0.5 |
| ee | 0x043 | 0.2 | 0.0 | 0.0 | 0.0 | 0.3 |
| al | 0x002 | 0.2 | 0.0 | 0.0 | 0.0 | 0.2 |
| ad | 0x005 | 0.1 | 0.0 | 0.1 | 0.0 | 0.2 |
| sm | 0x0b7 | 0.0 | 0.0 | 0.1 | 0.0 | 0.2 |
| md | 0x08c | 0.1 | 0.0 | 0.0 | 0.0 | 0.2 |
| mk | 0x07e | 0.1 | 0.0 | 0.0 | 0.0 | 0.1 |
| li | 0x07a | 0.1 | 0.0 | 0.0 | 0.0 | 0.1 |
| me | 0x0f6 | 0.1 | 0.0 | 0.0 | 0.0 | 0.1 |
| mc | 0x08d | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| gi | 0x053 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| va | 0x0e5 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |

TMC index blocks per country are about 0.01 MiB and are left out.

## Not attributable to a country (MiB)

| Group | MiB | Why |
|---|---|---|
| Scale layers `0x14`-`0x16`, `0x1C`-`0x1E` | 172 | no link to a country; tied to the `0x07` layer directory and the `0x08` grids |
| `0x06` POI parcels and `0x10` blocks no `0x11` trie reaches | 111 | no known link |
| Coarse road tiles `0x01`-`0x03` | 61 | one tile spans several countries |
| Names not reached (`0x0C`, `0x0D`) | 27 | no country root reaches them |
| TMC `0x17`, `0x19` | 21 | link to a country only through the table, not per block |
| System, `0x08`/`0x09` grids, superblock | 24 | structure |
| Shared between countries | 31 | road tiles 23, names 4, house numbers 2, POI 1 |

These stay on any reduced disc unless the layers and grids are rebuilt for a smaller area, which is writer work
(see [`STEP0-burn-unmodified.md`](STEP0-burn-unmodified.md) and the writer track in [`WORKPLAN.md`](WORKPLAN.md)).
