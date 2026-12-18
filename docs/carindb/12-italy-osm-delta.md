# Italy: DVD 21734 against OpenStreetMap 2026 (read-only measurements, 2026-12-18)

Goal behind it: a disc whose Italy is at least 2026 (`11-writer-design.md`). This note measures what the options would cost, so that the
choice is made on numbers. Nothing was written to a disc image; nothing was run on a unit. Labels: **[measured]** printed by
`discverify osm-stats` / `osm-delta` on the files named below, **[estimate]** derived from those numbers, **[open]** not known.

Inputs: `dataset/High_2019_WE_SC_SL.bin` (CD-ID 21734) and the Geofabrik `italy-latest.osm.pbf` (2.16 GB, md5 checked, replication
timestamp December 2026, header box lon 6.60..19.13, lat 35.08..47.10). The PBF is not in the repo (it is outside `dataset/` and git),
so these numbers are not registry claims; re-run: `discverify osm-delta <iso> <pbf> --keep it --cell 20 --csv tiles.csv` (about 1.5 min
with a cache of the OSM polylines, 32 s for the two passes over the PBF, 14 threads, 31 GB RAM).

## 1. What OSM holds [measured]

| | OSM Italy 2026 |
|---|---|
| nodes / ways / relations | 279.8 M / 31.2 M / 0.61 M |
| drivable ways (motorway .. road, no track) | 4,144,142 ways, 786,965 km, 7,121,802 segments as the disc cuts them (9,060,918 with tracks) |
| tracks, footways, paths, cycleways | 1.08 M / 0.83 M / 0.54 M / 0.10 M ways |
| named drivable ways (name or ref) | 2,057,387 |
| addresses `addr:housenumber` | 4,568,571 nodes + 118,122 ways |
| place nodes | 204,013 (city 101, town 1,226, village 14,567, hamlet 50,693, locality 68,577, ...) |
| POI nodes (amenity, shop, tourism, ...) | 1,722,484 |
| restriction relations | 190,625 (no_left_turn 27,392, no_u_turn 26,370, only_left_turn 12,235, ...) |
| last edit of a drivable way | up to 2019: 25.2 %, 2020-2026: 74.8 % (2026 alone 21.9 %) |

## 2. What the disc holds for Italy [measured]

13,278 street tiles `0x00` reached by Italy (13,072 only by Italy, 206 shared with a neighbour), 5,958,162 segments, 822,497 km,
183.2 MiB (CF=1 12,519 tiles, CF=2 535, CF=0 224). The largest tile is 54 sectors. Other blocks reached by Italy: `0x0E` names 205.8 MiB,
`0x10` POI 26.6 MiB, `0x04` house numbers 15.2 MiB (5,760,051 records, about one per segment), `0x0C` 7.9 MiB (147,545 city records),
`0x0F` 3.5 MiB, `0x11` 2.1 MiB. (The 10.6 M "`0x0E` S0 records" the tool prints counts the first section descriptor of each block; the meaning of that count was not checked, so it is not compared with OSM.)

## 3. Distance between the two road networks [measured, raster method]

Method (`osmdelta.rs`): every polyline is sampled every 10 m into 20 m cells; a sample matches when the other side has a cell within 1, 2 or 3
cells (about 20, 40, 60 m). The projection is the same on both sides, not geodetic. A tolerance is part of every figure, so all three are shown.

| Disc class (`+0x10 & 0x0F`) | km | matched by an OSM highway at 20 / 40 / 60 m |
|---|---|---|
| 0 | 20,018 | 77 / 80 / 80 % |
| 1 | 29,336 | 76 / 78 / 78 % |
| 2 | 61,480 | 84 / 87 / 87 % |
| 3 | 109,620 | 92 / 96 / 96 % |
| 4 | 364,537 | 85 / 95 / 96 % |
| 5 | 162,620 | 77 / 90 / 93 % |
| 6 | 74,886 | 70 / 84 / 88 % |
| all | 822,497 | 82.6 / 91.5 / 92.9 % |

The classes 0 and 1 match worst, which is not what a stable motorway network would do: a motorway is two carriageways in OSM and one
centre line on the disc, or the reverse (not checked per class).

OSM drivable ways found on the disc: motorway 99 %, trunk 98.5 %, primary 99.5 %, secondary 99.7 %, tertiary 99.4 % (all at 40 m),
residential 93.5 %, unclassified 89.8 %, **service 62 %**, tracks 28 %, footways 82 %, paths 10 %. So the disc has the roads down to residential
and a part of the service roads, tracks and footways, which is what a generator has to reproduce from OSM tags (rule not known: [open]).

**New in OSM** (drivable ways, not matched at 60 m, inside Italian tiles): 67,249 km = 8.5 % of the drivable OSM km; 218 km fall in tiles of another
country only, 1 km in no tile at all (so no tile has to be created for the road network). A third of that km (33 %) was last edited up to 2019,
so it is partly roads the disc never had or maps differently, not all new construction. Of the new km 9,630 are named.
**Disc without OSM**: 47,797 km (5.9 % of the disc km) in tiles only of Italy; many are paths and tracks OSM maps differently.

Per tile (Italian-only tiles, new OSM km + disc km without OSM as a share of the tile's disc km):

| share changed | tiles | cumulative | MiB (cumulative) |
|---|---|---|---|
| 0 % | 140 | 1.1 % | 1.3 |
| <= 1 % | 526 | 4.0 % | 6.7 |
| <= 2 % | 1,040 | 8.0 % | 14.3 |
| <= 5 % | 3,374 | 25.8 % | 49.9 |
| <= 10 % | 7,263 | 55.6 % | 109.6 |
| <= 20 % | 10,836 | 82.9 % | 160.3 |
| <= 50 % | 12,404 | 94.9 % | 178.7 |
| all | 13,072 | 100 % | 180.6 |

**Almost every tile differs a little.** Leaving untouched the tiles under 2 % change would spare 8 % of them (14 MiB); the rest needs editing in any case.

## 4. Size [measured for the disc, estimate for OSM]

Sectors per 1,000 segments on the Italian tiles: 63.0 now (CF=1 mostly), 70.2 if every tile were CF=2 (zlib 9), 124.9 plain CF=0.

| Italy road tiles `0x00` | now | OSM without tracks (7.12 M segments, ×1.20) | with tracks (9.06 M, ×1.52) |
|---|---|---|---|
| as now (CF=1 density) | 183.2 MiB | 218.9 MiB | 278.5 MiB |
| all zlib CF=2 | 204.1 MiB | 244.0 MiB | 310.4 MiB |
| all plain CF=0 | 363.2 MiB | 434.2 MiB | 552.4 MiB |

No tile would exceed 255 sectors in any encoding (the largest, plain, is below it). The OSM segment count is the number of pieces between junction
nodes of drivable ways; the disc's own cut may differ, so the ratio 1.20 is a guide.
Names, house numbers and POI grow with the data too (OSM has 4.7 M addresses against 5.8 M house-number records on the disc, and 1.7 M POI
nodes): not estimated here.

**Room.** The image is full: 32.6 MiB spare on a single-layer DVD-R. The blocks of the countries not kept (closure for it/fr/de, `ARCH-0073`)
are 1,416.5 MiB and lie in long runs: 202 runs longer than 256 sectors hold 1,399 MiB, the 642 shorter ones 18 MiB. So freed room is contiguous
and an allocator needs only "append into a long run". That removal is **not yet closed** (survivors still point into removed blocks, `11-writer-design.md` section 1).

Per tile growth, if only the tiles that changed are rewritten and the size follows the net km [estimate]: 9,703 of 13,072 tiles grow, in all about
+34,400 sectors (+17 MiB); 6,033 grow by at least one sector, 1,554 by four, 206 by ten. A grown block cannot stay in its extent, so roughly
half the tiles must be moved whichever way they are rewritten.

## 5. Options, with what is measured for each

| Option | What changes | Road blocks touched | Room needed | Cost / risk |
|---|---|---|---|---|
| A. names, house numbers, POI only | `0x0E`, `0x0C`-`0x0F`, `0x04`, `0x10`; roads stay 2019 | none of `0x00` | small (names +) | roads stay 2019: does not meet the goal "Italy 2026" for the network |
| B. patch tiles | edit the 13,072 Italian tiles in place, new roads added, gone roads removed | 99 % of the tiles, each 1-50 % changed | +17 MiB net, 6,033 tiles need relocation | the example-04 lessons apply to every tile (331 blocks for one roundabout); every `0x0E` S2 link, `0x04`, S6 twin must follow; needs an editable `Tile00` model with merge of OSM changes |
| C. regenerate all Italian tiles from OSM | all `0x00`/`0x01`-`0x03`, `0x04`, `0x0E`, `0x0F`, `0x0C`, `0x10` of Italy | 100 % | +36 to +61 MiB roads, plus names | needs the whole attribute generator (rules for class, form, speed, junction type from OSM tags: only partly known, D0 in `06-objectives-roadmap.md`), the tile cut, the spatial index; one consistent result, nothing to merge |
| D. hybrid: regenerate only tiles with more than X % change | tiles above X % regenerated, the rest left as the disc | e.g. X = 10 %: 5,809 tiles (44 %) | not estimated | two kinds of tile side by side; seams at tile borders (S6 twins) |

Facts that hold for B, C and D: the free room exists only if other countries are removed (32.6 MiB spare is less than +36 MiB), and that removal is not closed yet.
Option A needs no removal.

## 6. What this note does not measure [open]

- A match **per segment** (the disc's shape against an OSM way), which would say which disc segments are the same road; the raster only says whether a road exists nearby.
- How names, `0x0E` and the `0x04` house numbers differ from OSM (street names are not compared; the number of `0x0E` S0 records is not the number of streets).
- The match of the 1.7 M POI nodes to the disc's POI categories (`0x10`) and brands.
- The `0x01`-`0x03` coarse tiles, the scale layers `0x14`-`0x16`, `0x1C`-`0x1E` (sea, forest, built-up: OSM landuse polygons are a different data set).
- Turn restrictions: 190,625 OSM relations against the disc's S10 entries.
- Whether the unit accepts a tile set with the 2026 network, filler blocks, or relocated blocks (nothing was run on a unit).
- The OSM licence (ODbL) for a disc that is later given to others.
