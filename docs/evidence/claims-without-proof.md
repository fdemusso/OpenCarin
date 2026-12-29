# Claims without proof

`evidence/status.json` not found: proof is judged by declared `check` evidence only.

| id | status | statement |
|---|---|---|
| ARCH-0015 | hypothesis | Of the superblock, the routing engine reads only DB-REL at +0x1A and the RECORD_SIZE_TABLE descriptor at +0x28/+0x2A, and overrides its 66 factory defaults only for ids <= 0x42 when DB-REL >= 18. |
| ARCH-0019 | unknown | The meaning of the 111,111,111 x 1..4 constant in 0x13 (placeholder, or the box 10 W..30 E, 40..80 N since 111,111,111 units are 20 degrees) is not determined. |
| ARCH-0038 | unknown | The meaning of the 0x17 type bits (+0x02), +0x05, +0x1C, +0x1E and the role of each of the six coordinate pairs is not determined. |
| ARCH-0044 | unknown | No firmware reader of 0x19 / 0x1A / 0x1B was found; the 0x18 -> 0x17 and 0x19 use by the firmware is not known. |
| ARCH-0048 | refuted | Of the 93 RECORD_SIZE_TABLE ids, 69 are not assigned to any block type. |
| ARCH-0049 | partial | A moved block works on a CNI1: the firmware reaches blocks only through BLOCK_IDs, never by chain position, and carindb can grow. |
| ARCH-0050 | partial | A POI index written from scratch (city section 3 / 5 ranges, 0x11 leaves, two 0x10 copies, 0x06 cell) is accepted by a CNI1 with CD-ID 2952, provided names are in order within each letter leaf. |
| ARCH-0051 | partial | The CD-i Bridge format of CD-ID 2952 (system id CD-RTOS CD-BRIDGE, Mode 2 Form 1 with 8-byte subheaders, carindb from LBA 2274) and the burning recipe (raw image, EDC/ECC recomputed, cdrdao TRACK MODE2_RAW) produce a disc the CNI1 accepts. |
| ARCH-0104 | partial | The BLOCK_ID census of discverify lint names no column on DVD 21730, 0x00 S4 +0x0E on DVD 21729 (115,384 of 44,980,094 words) and 0x11 S0 +0x02 on DVD 21735 (49,494 of 4,807,773); both are words across two known fields that name existing blocks by chance. |
| ARCH-0107 | hypothesis | The image dataset/High_2019_WE_SC_SL.bin (CD-ID 21734) was changed after mastering in the same way as the image of 21735 (ARCH-0105): the finer 0x06 grid the 0x07 directory names was added after the last 0x19 block, it holds every record of the old grid plus 68,353 records with a zero link, and the old grid is the one BLOCK_MAP still names. |
| CODEC-0007 | unknown | The meaning of the single trailing 1 bit after pass 0x1B and of the +0x18 value 0x10 is not known. |
| CODEC-0010 | unknown | The meaning of S2 +0x0E of the scale layers, of S1/S2 +4, +0x0A, e4 and of the 8-byte absolute S3 branch (never used on DVD 21708) is not known. |
| CODEC-0015 | partial | The 42-byte character table of the text decoder (61 65 73 74 72 00 20 64 67 68 69 6c 6e 6f e0 e1 ... fd ac) is identical in CC-93 pbp, Mk2, Mk3 db_pub and RR db_pub. |
| CODEC-0021 | refuted | The CC-93 (m68k) pbp CF=1 decoder port, as used until 2026-09-28, decodes DB-REL 34 scale-layer blocks and 0x00 tiles correctly. |
| CODEC-0022 | unknown | The CF=1 decoder is complete for DB-REL < 34 discs. |
| FW-0011 | partial | The buffer read at db_bh_read 0xa1cf8 is the superblock, so superblock +0x22 is the sub-revision that selects the 14 / 16 bit variants, and +0x1A is the DB-REL. |
| FW-0018 | partial | No RR rpmod code reads the S4 speed category (+0x0A bits 0-4): the planner's cost does not use it, or it uses it through an indirect path. |
| FW-0020 | partial | RR rpmod sub_04e56c follows the S4 +0x06 / +0x08 next-segment links across tile boundaries (via sub_04ffb0 and the DB descriptor table) and is called from sub_02b548, sub_03f608, sub_04757c, sub_0476f4 and sub_047df4; sub_04757c / sub_0476f4 gate each step by junction-type compatibility, the +0x15 one-way decode (FW-0012) and membership in the S10 list via sub_047990. |
| FW-0021 | partial | The RR hdltmc switch at +0x2f620 (compares with 1, 2, 5-7, 0x10-0x15, 0x17-0x1B, 0x2A on double-precision arguments) is not a reader of the 0x17-0x1B blocks. |
| FW-0023 | partial | The RoadRunner (MIPS, OS-9000) is the unit that reads the DB-REL 34 DVD-9 discs; the CC-93 (m68k) is CD-only and cannot read them. |
| FW-0026 | partial | RR rpmod copies S4 +0x10 bit 7 into the route-store chain record at +0x14 (via a packed byte 0xc bit 4), rs_dump option -u prints it as 'UAG', and +0x18 & 0x10 goes to chain +0x1B printed as ' tunnel'; neither bit steers a rpmod branch. |
| FW-0027 | partial | S4 +0x1D bits 4-6 are read as a 3-bit number by dbq sub_00fc28 (descriptor +0x29, no test), by rpmod's second edge layout sub_04e02c (edge +0x1E, 0 and 7 neutral, 1-6 grouped, one place adds a cost) and by gd_bjl sub_00a810 (category 1 follows only 1, 2 only 2, 3-6 any non-zero). |
| FW-0028 | partial | Node record +6 flags have readers in the RR code: & 7 == 1 dead end (sub_01fd80, sub_04e02c), & 7 in {4, 5} treated alike (sub_04e02c 0x4e26c..0x4e2b0), & 7 == 2 read by dbq and gd_bjl (fork / merge node), (& 0x30) >> 4 == 2 the edge node, (& 0xC0) >> 6 the level; bit 3 is read by nobody. |
| FW-0029 | partial | gd_bjl counts the arms within 60 degrees that touch a node with value 2 and builds a BIF_SYM_2 or BIF_SYM_3 junction from them; guidance does not treat a junction type 2 ring as a roundabout (types 5 and 6 are ROUNDABOUT, 2 is NORMAL). |
| FW-0030 | partial | The firmware's UAG flag is S4 +0x10 bit 7 (an 'unattributed geometry' marker for chains with no functional class), and guidance FULLY_ATTRIB is its inverse. |
| FW-0031 | partial | RR rpmod sub_06322c reads the S10 range of a segment from +0x12 (first entry = +0x12, count = (next record's +0x12 - this) / T[0x14]) and sub_01fd80 splits the entries by flag bit 0 into start-node and end-node lists of at most 8 entries. |
| FW-0032 | partial | The 0x07 layer-parameter reader is dbq 0x21270 (record addressed as block + T[5] + T[0x1A] + k * T[0x18], copied as six lw/sw pairs) and param 0 is the highest road class of the road layers 0x00-0x03 (rpmod 0x7490c). |
| FW-0033 | refuted | The 0x07 layer parameters can be found in the RR code by searching for a 28-byte record read (lw at +0/+4/+8/+0xC/+0x10 and lh at +0x14/+0x16 on one base) or for a cell side used twice as a divisor. |
| FW-0034 | partial | CC-93 dbd's command jump table (commands $2033..$2038) maps to handlers $c08, $c32, $b9e, $c64, $d0e, $cd0, with all six reachable. |
| FW-0035 | refuted | The dbd jump table in dbq/dbd.asm is byte-indexed (the table read has no x2 scale), so the command ids and handler offsets read from the asm text are correct. |
| FW-0036 | hypothesis | CC-93 rpmod and dbq share dbq's A6 global data pointer: rpmod's jsr -$73C6 / -$73AE / -$7318 / -$7240 (A6) land in 6-byte branch-island JMPs that dbq's data initialisation table fills, and the target at 0x00A118 in dbq is a 'restriction check' returning 0x1F3 for 'ok'. |
| FW-0037 | partial | CC-93 rpmod stores the 0x04 record size with 'move.w #$8, -$7e7a(a6)' in the factory-default subroutine 0x01af8a and looks house numbers up in 0x014134 with a btst #0 side choice, fill-in of 0x7FFF fields and a min <= n <= max test. |
| FW-0045 | partial | RR rpmod sub_047830 (file 0x158520, a0 = mode, a1 = A, a2 = B) returns 1 when sub_04e914(B) == 0 and sub_04e9ac(B) == 0; when B +0x1C == 0 it also returns 1 if A +0x1C != 0 or if sub_04e914(A) != 0 and sub_04e9ac(B) != 0; when B +0x1C != 0 and B +0x1D == 0 it returns 1 for a category in B +0x1E: mode 1: 1 or 4, or 3 or 6 with A +0x18 < B +0x18; other modes: 2, 3, 5 or 6. |
| FW-0053 | partial | The callers of the dbpa S12 matcher use bit 11 as a request-kind filter (kind 3 accepts clear, 4 set, 5 either), dbpa + 0x2abb8 selects the neighbouring location and its 0x17 seed handle from the request direction, and rpmod + 0x2296c reads bit 12 separately for DB-REL 23 and later when it builds the traffic key. |
| FW-0069 | unknown | Whether the unit compares the CD-ID of /BIBLIOGR with a value kept from an earlier disc, whether it refuses a disc with an older or the same-year edition, and what the layer above does with the error values 5 and 6 of FW-0068 and FW-0070, is not determined: no such comparison was found in the code read (FW-0070, FW-0071), but the consumers of the structure that 0xa1104 fills were not followed. |
| GEO-0005 | partial | The independent verifications of section 7.2 (westernmost POI tile in the Azores, southernmost at El Hierro, northernmost Shetland, the Canary POI clusters, bbox 0x01 at the Strait of Gibraltar) hold. |
| GEO-0016 | hypothesis | Layer parameter 1 is the lower scale bound of the layer (the RR picks the coarsest area layer whose 50 * param1 does not exceed the requested scale); the unit of the scale is not known. |
| GEO-0019 | partial | On DVD 21734 an unreferenced complete 512x512 0x08 grid (22 blocks at 0x32F1E060) reaches 1,476 0x09 blocks and 3,129 0x06 tiles that no layer of 0x07 references. |
| GEO-0020 | partial | On CD discs (2952, 21594) the same quadtree scheme holds with side 46 * 2^22 resp. 2^29 root squares, 8 resp. 11 layers, and on CD-ID 2952 an empty cell points to an empty 0x09 block instead of 0. |
| GEO-0024 | partial | On DB-REL 22 the 0x06 record is 20 bytes (T[0x32] = 20 on CD-ID 2952), the same fields without the trailing 8 zero bytes. |
| GEO-0028 | hypothesis | The category codes of the scale layers mean 0x00 land, 0x01 water/sea, 0x03 forest, 0x05 built-up, 0x06 industrial, 0x08 island, 0x61 canal, 0x62 river, 0x65 major river, 0x66 railway, 0x67 border, 0x68-0x6A coarse road classes. |
| GEO-0029 | hypothesis | The six scale layers 0x14, 0x15, 0x16, 0x1C, 0x1D, 0x1E are alternatives for different zoom levels, to be rendered one at a time, not composited. |
| GEO-0031 | partial | 0x16 anchors and POI positions agree with OpenStreetMap to tens of metres for distinctive names (median 52 m over 28 matches in one CD-ID 21594 parcel); 88.7 % of OSM road vertices of a test area have a decoded 0x00 segment within 40 m on CD-ID 21594. |
| GEO-0046 | partial | The 33,456 records of category 28 added to the image of DVD 21735 are speed cameras. |
| ROAD-0009 | partial | S4 +0x0A bits 0-4 are a speed category of roughly km/h divided by 4, and the value 0 means 'no speed stored', not 0 km/h. |
| ROAD-0010 | partial | S4 +0x0B & 0x0F is the form of way: 0 motorway, 1/8 on-slip, 2/9 off-slip, 3/0xA link, 4 dual carriageway, 0xB/0xC single carriageway. |
| ROAD-0011 | partial | S4 +0x0B bits 4-5 are the direction restriction: 0 two-way, 1 passable only along start to end, 2 only against it, 3 closed to vehicles. |
| ROAD-0012 | partial | S4 +0x0B bit 6 marks a toll road. |
| ROAD-0013 | partial | S4 +0x0E / +0x0F are the compass bearings leaving the start node and leaving the end node back into the segment, in 1/256 turn (0 = north, clockwise). |
| ROAD-0014 | partial | S4 +0x10 & 0x0F is the road class (0 motorway/trunk ... 6 pedestrian, service, private), and bits 4-6 are a subtype that is non-zero only on class 6. |
| ROAD-0015 | partial | S4 +0x10 bit 7 is the 'unattributed geometry' (UAG) placeholder: class 6 / subtype 1 where the source had no functional class; it has no routing or drawing effect. |
| ROAD-0016 | partial | S4 +0x11 & 0x0F is the junction type: 0 ordinary, 6 roundabout, 5 small roundabout (ring at most 66 m), 9 short connector inside a junction; 2 and 3 are rarer kinds with unknown meaning. |
| ROAD-0017 | partial | S4 +0x11 >> 4 is 2 on every CD segment and on 192,669 of 192,779 sampled DVD segments; values 1 and 4 occur only with junction type 3 (and 1 with 4). |
| ROAD-0018 | partial | S4 +0x18 & 3 is the segment's slip role (1 on-slip, 2 off-slip, 3 link) and +0x18 & 0x10 is a tunnel flag; both live in the record of plain tiles and in pass 0x1B of packed tiles. |
| ROAD-0019 | hypothesis | S4 +0x18 value 4 is a hint for unpaved tracks. |
| ROAD-0020 | hypothesis | S4 +0x1C bit 3 marks a bridge; value 0x18 = bridge / flyover, 0x16 = tunnel, underpass or covered main road. |
| ROAD-0021 | partial | S4 +0x1D bit 0 means the segment has house numbers (its 0x04 record has a side range). |
| ROAD-0022 | partial | S4 +0x1D bits 1-2 are a coarse width / lane category (0 one-lane one-way, 1 ordinary, 2 wide one-way, 3 wide two-way). |
| ROAD-0023 | unknown | The meaning of S4 +0x1D bits 4-6 (a 3-bit category read by the planner and by guidance) is not known. |
| ROAD-0024 | partial | Section 10 (8 B entries: u32 own-tile BLOCK_ID, u16 target segment offset, u16 flag) lists forbidden turns: an entry bans the turn from the owner segment into the target segment; flag 0 means the target meets the owner at its start node, flag 1 at its end node. |
| ROAD-0025 | unknown | Section 10 entries with flag 2 or 3 are not turn bans; their meaning is unknown. |
| ROAD-0026 | refuted | Section 10 entries with flag 2 or 3 mark dead ends. |
| ROAD-0027 | refuted | Section 13 entries (8 B, u32 own-tile BLOCK_ID, u16 segment offset, u16 flag with bit 12 set and bit 13 = end node) are toll points on every DB-REL 34 disc. |
| ROAD-0028 | partial | Section 11 (6 B entries: u16 destination text, u16 route-number text, u16 flag) holds signposts, and the flag is the direction of travel the sign is for (0 along start to end, 1 against). |
| ROAD-0029 | hypothesis | Section 14 (DB-REL >= 23) holds {u16 text offset, u8 length, u8 type} entries; type 0 are two-letter name prefixes forming a name search index. |
| ROAD-0030 | partial | Section 6 nodes (16 B) carry, at +8 / +12, the BLOCK_ID of the neighbouring same-type tile and the offset of a twin record that points back and sits at the same absolute position. |
| ROAD-0031 | partial | A coarse tile's section 8 is a column-major grid of u32 BLOCK_IDs linking it to the next level down (0x01 to 0x02 to 0x03 to 0x00), and every node of 0x01-0x03 lies exactly on a 0x00 node. |
| ROAD-0032 | partial | On the 2007 Master CD (DB-REL 34, 512-byte unit) a coarse S4 record is 26 bytes, the section holds n4 + 1 records (last one the sentinel) and S5 starts at the next 4-byte boundary, so a plain division of the section length is wrong for some tiles. |
| ROAD-0033 | partial | Each coarse level keeps the street roads of its classes (0x03 classes 0-2, 0x02 classes 0-1, 0x01 class 0); a coarse segment is the shortest same-class street path between its two nodes, with the sum of the street lengths. |
| ROAD-0034 | partial | Two bridge-crossing nodes at the same coordinates are distinguished by the node flag low byte 1 and 2, and each has its own next-segment ring. |
| ROAD-0035 | partial | The segments meeting at a node form a cycle (node first-segment offset, then each segment's +0x06 / +0x08) ordered clockwise by leaving bearing starting from the smallest bearing. |
| ROAD-0036 | partial | A segment's start node is the end with the lower (x, y), and the S5 nodes are (x, y)-sorted within each level group of section 3; breaking these rules crashed a CNI1 unit when the map loaded. |
| ROAD-0041 | partial | 0x0E S0 FLAGS bits 0-1 give the kind of the name (0 own name, 1 alternative name, 2 second-language name), bit 4 marks a word-reordered form, and B is the language code of the name. |
| ROAD-0042 | refuted | 0x0E S0 FLAGS bit 4 is a one-way flag (bit4 = 1 one-way, 0 bidirectional). |
| ROAD-0043 | partial | 0x0E S0 C, when non-zero, points to a locality string in the same text area (24,137 of 24,137 on 21708) and S0 records are in alphabetical order of name (97%). |
| ROAD-0044 | partial | 0x0E carries no road topology and no geometry; the router's graph is S4 of 0x00-0x03. |
| ROAD-0049 | partial | In a 0x04 record (f0 f1 f2 f3 f4), f0 / f1 are the numbers at the start node and f2 / f3 at the end node of the S4 segment, and (f0, f2) is the left, (f1, f3) the right side of the start-to-end direction. |
| ROAD-0050 | partial | 0x0D / 0x0F / 0x11 are letter tries in the 12-byte record format of 0x0B (BLOCK_ID, letter, leaf flag, offset, count, flags); the Destination chain is 0x0A to 0x0D to 0x0C to 0x0F to 0x0E to 0x00 run to 0x04. |
| ROAD-0051 | refuted | 0x0D / 0x0F / 0x11 carry an ASCII country / street-type code (B_hi) and a constant B_lo = 1, and the 0x0A country record holds a 32-bit NAME_PTR that can be truncated to 16 bits. |
| ROAD-0052 | refuted | Routing is precalculated: the route planner reads a precomputed hierarchy from 0x0E and never needs 0x00-0x03 records. |
| ROAD-0053 | partial | A 0x00 tile edited in place with the same record counts (node positions, shapes, ends, lengths, bearings, junction type, one-way bits, cycles) re-encodes and reads back identically; a 0x00 tile that grows round-trips through parse and build byte for byte on 62 tiles. |
| ROAD-0054 | partial | A map unit routes along our own plain 0x00 tiles and gives turn-by-turn guidance (arrows, speech, distance) when the next-segment rings, levels, flags, lengths and bearings are written to the documented rules. |
| ROAD-0055 | partial | The routable export (carin.export) of a 2007 Master CD area gives a graph whose routes match OSRM within a median distance ratio of 0.996, with S10 bans agreeing with OSM restriction relations. |
| TMC-0017 | hypothesis | Section 12 direction 8 names only line locations, while directions 6 and 7 name points and lines about equally often; 6 and 7 are the two travel directions and 8 both. |
| TMC-0018 | partial | On DB-REL 26 (North America 2002, CD-ID 5944) the 0x17 record is 56 bytes with a single location point at +0x20 / +0x24, and the disc has 20 0x17 and 3 0x18 blocks but no 0x19 / 0x1A / 0x1B. |
| TMC-0019 | partial | The 2007 Master CD (DB-REL 34, 512-byte unit) carries 1,164 0x17 blocks and 14 0x18 blocks with 189,973 location records in 14 tables, but no 0x19, 0x1A or 0x1B. |
| TMC-0020 | partial | The 13 table ids on the DVDs match the published TMC location table list (country, CC and LTN) for 12 of 13; the UK table has LTN 10 on the disc and 7 in the published list, and road tiles of the 2007 CD use both 0x0AC (LTN 10) and 0x07C (LTN 7). |
| TMC-0021 | unknown | The meaning of the 0x07 SECTION_1 +0x0A bytes, of the 0x1A constant 0x0104 and of the 0x1B constants 0x0104 / 0x1000 is not known. |
| TMC-0022 | unknown | The bits of 0x17 +0x02 and +0x05, which of the six 0x17 coordinate pairs is which, and the fields +0x1C / +0x1E are not decoded. |
| TMC-0023 | partial | Section 12 is populated on the 2007 Master CD (553,787 triples in 2,095 of 2,499 sampled tiles) and flags & 0x3FF is the table id there too (0x1D de, 0x20F fr, 0x11E es). |
| TMC-0024 | refuted | Section 12 of a road tile is empty on every CD. |
| TMC-0025 | unknown | The bits of S12 flags >> 10 (0-3 and 6-8 occur) and the relation of the S12 link to the DVD's 0x19 links are not decoded. |
| TMC-0027 | partial | CARINET text set 17 is American English; text sets are numbered like the LANGUAGE field of the 0x0A country records. |
| TMC-0028 | unknown | How the firmware combines a CARINET phrase, a quantifier and the 0x17 location, the 16 tag differences to the published event list, and CARINET root S4 are not known. |
| TMC-0029 | unknown | No firmware reader of the 0x17-0x1B blocks has been found; the RR hdltmc switch at +0x2f620 is not one. |
