import struct

from carin.parser.countries import COUNTRY_IDS, parse_country_block

NUL = bytes([0])


def _block(records, rec_size=56):
    """Build a decoded 0x0A block: 8 B header, descriptors, S0 (8 B each), names, S1 records."""
    n = len(records)
    o0 = 0x30
    names_off = o0 + 8 * n
    names, name_offs = b"", []
    for name, *_ in records:
        name_offs.append(names_off + len(names))
        names += name.encode("latin-1") + NUL
    o1 = (names_off + len(names) + 3) & ~3
    s0, s1 = b"", b""
    for i, (name, lang, cid, iso, left) in enumerate(records):
        rec = bytearray(rec_size)
        struct.pack_into(">H", rec, 0x24, 1 if left else 0)
        struct.pack_into(">H", rec, 0x28, cid)
        if rec_size >= 0x30:
            rec[0x2E:0x30] = iso.encode()
        s1 += bytes(rec)
        s0 += struct.pack(">HHI", name_offs[i], lang, o1 + rec_size * i)
    out = bytearray(struct.pack(">IHBB", 0x904, 0x0A, 0, 1))
    out += struct.pack(">HHHHHHHH", o0, n, o1, n, 0, 0, 0, 0)
    out += NUL * (o0 - len(out))
    out += s0 + names
    out += NUL * (o1 - len(out))
    return bytes(out + s1)


def test_parse_two_countries():
    data = _block([("deutschland", 4, 0x51, "de", False), ("united kingdom", 2, 0xDF, "gb", True)])
    got = parse_country_block(data)
    assert [(c.name, c.country_id, c.iso, c.left_hand) for c in got] == [
        ("deutschland", 0x51, "de", False),
        ("united kingdom", 0xDF, "gb", True),
    ]


def test_db_rel_26_record_has_no_iso():
    data = _block([("estados unidos", 6, 0xE0, "", False), ("canada", 2, 0x20, "", False)], rec_size=44)
    assert all(c.iso is None for c in parse_country_block(data))


def test_table_is_consistent():
    assert COUNTRY_IDS[0xDF] == "gb" and COUNTRY_IDS[0xE0] == "us" and COUNTRY_IDS[0x400] == "eu"
    assert len(set(COUNTRY_IDS.values())) == len(COUNTRY_IDS)
