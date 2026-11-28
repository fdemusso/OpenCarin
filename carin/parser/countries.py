"""Country table of a CARiN disc: the `0x0A` block and the `COUNTRY_ID` code.

`COUNTRY_ID` (`0x0A` record `+0x28`) is the country's position in the English-name order of ISO 3166
(`docs/carindb/01-architecture.md` section 4.4, issue #26). It is observed, not documented by the
vendor: the table below was read from the `0x0A` blocks of DVD 21708 (44 countries plus the
pseudo-country `eu`) and matches the CD discs reported in issue #26 (CD-ID 2952, 21594, the 2007
BeNeLux CD). `us` (`0xE0`) comes from the DB-REL 26 CD-ID 5944 (issue #26, daglitch), whose record has
no ISO field; it is not on a DVD. A code missing from the table is not an error: use `.get()`.
"""
from __future__ import annotations

import struct
from dataclasses import dataclass

# COUNTRY_ID -> ISO 3166-1 alpha-2 (lowercase, as the disc writes it). `eu` is the pseudo-country Europe.
COUNTRY_IDS: dict[int, str] = {
    0x002: "al", 0x005: "ad", 0x00E: "at", 0x014: "by", 0x015: "be", 0x01B: "ba", 0x021: "bg",
    0x035: "hr", 0x038: "cz", 0x039: "dk", 0x043: "ee", 0x048: "fi", 0x049: "fr", 0x051: "de",
    0x053: "gi", 0x054: "gr", 0x061: "hu", 0x067: "ie", 0x069: "it", 0x075: "lv", 0x07A: "li",
    0x07B: "lt", 0x07C: "lu", 0x07E: "mk", 0x08C: "md", 0x08D: "mc", 0x096: "nl", 0x0A0: "no",
    0x0AB: "pl", 0x0AC: "pt", 0x0B0: "ro", 0x0B1: "ru", 0x0B7: "sm", 0x0BE: "sk", 0x0BF: "si",
    0x0C4: "es", 0x0CC: "se", 0x0CD: "ch", 0x0DD: "ua", 0x0DF: "gb", 0x0E0: "us", 0x0E5: "va",
    0x0F5: "rs", 0x0F6: "me", 0x400: "eu",
}


@dataclass(frozen=True)
class Country:
    name: str            # as stored on the disc: lowercase Latin-1, local language
    language: int        # LANGUAGE of the S0 entry
    country_id: int      # COUNTRY_ID, record +0x28
    iso: str | None      # record +0x2E; None when the record is the 44-byte DB-REL <= 26 form
    left_hand: bool      # record +0x24


def parse_country_block(data: bytes) -> list[Country]:
    """Parse one decoded `0x0A` block (8-byte block header included, zlib already inflated)."""
    (o0, n0), (o1, n1) = (struct.unpack_from(">HH", data, 8 + 4 * k) for k in (0, 1))
    entries = []
    for i in range(n0):
        name_off, language, rec_off = struct.unpack_from(">HHI", data, o0 + 8 * i)
        end = data.index(b"\0", name_off)
        entries.append((data[name_off:end].decode("latin-1"), language, rec_off))
    offsets = sorted({e[2] for e in entries})
    gaps = [b - a for a, b in zip(offsets, offsets[1:])]
    rec_size = min(gaps) if gaps else 56
    out = []
    for name, language, rec_off in entries:
        left_hand = struct.unpack_from(">H", data, rec_off + 0x24)[0] == 1
        country_id = struct.unpack_from(">H", data, rec_off + 0x28)[0]
        iso = data[rec_off + 0x2E: rec_off + 0x30].decode("latin-1") if rec_size >= 0x30 else None
        out.append(Country(name, language, country_id, iso, left_hand))
    return out
