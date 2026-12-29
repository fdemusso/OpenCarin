import struct
from types import SimpleNamespace

import pytest

from carin.parser.iso import CarinVolume, IsoFile
from carin.parser.cf1.probe import name_pointer_score, shape_pointer_score


def _image(*paths):
    return SimpleNamespace(files={p: IsoFile(p, 0, 4096) for p in paths})


def test_detects_dvd_split_layout():
    paths, unit = CarinVolume._detect_layout(_image("/DB/DB_0", "/DB/DB_1", "/X"))
    assert paths == ("/DB/DB_0", "/DB/DB_1") and unit == 512


def test_detects_cd_single_file_layout():
    paths, unit = CarinVolume._detect_layout(_image("/ABSTRACT", "/carindb"))
    assert paths == ("/carindb",) and unit == 2048


def test_no_database_raises():
    with pytest.raises(ValueError):
        CarinVolume._detect_layout(_image("/ABSTRACT"))


def _type00_block(pointers, s4=64, rec4=32, s7=256, n7=10):
    data = bytearray(512)
    struct.pack_into(">HH", data, 8 + 4 * 4, s4, len(pointers))
    struct.pack_into(">HH", data, 8 + 7 * 4, s7, n7)
    for i, p in enumerate(pointers):
        struct.pack_into(">H", data, s4 + rec4 * i + 4, p)
    return bytes(data)


TABLE = {0x05: 8, 0x08: 32, 0x0C: 6}


def test_shape_pointer_score_accepts_consistent_pointers():
    assert shape_pointer_score(_type00_block([256, 262, 274, 280]), TABLE) == 1.0


def test_shape_pointer_score_rejects_misaligned_pointers():
    assert shape_pointer_score(_type00_block([256, 259, 5000, 12]), TABLE) < 0.5


def _named_block(pointers, text=b"\0high street\0mill lane\0station road\0", s2=40, rec2=10, t=400):
    data = bytearray(512)
    struct.pack_into(">HH", data, 8 + 2 * 4, s2, len(pointers))
    data[t:t + len(text)] = text
    for i, p in enumerate(pointers):
        struct.pack_into(">H", data, s2 + rec2 * i, p and t + p)
    return bytes(data)


NAME_TABLE = {0x05: 8, 0x40: 10}


def test_name_pointer_score_accepts_real_strings():
    assert name_pointer_score(_named_block([1, 13, 0, 23]), NAME_TABLE) == 1.0


def test_name_pointer_score_rejects_pointers_into_the_middle_of_text():
    assert name_pointer_score(_named_block([3, 15, 26]), NAME_TABLE) == 0.0


def test_name_pointer_score_needs_three_named_records():
    assert name_pointer_score(_named_block([1, 0, 13]), NAME_TABLE) is None


def test_0e_s2_offset_width_follows_subrel():
    from carin.parser.cf1.decoder_0e import s2_offset_bits
    assert s2_offset_bits(8) == 13
    assert s2_offset_bits(9) == 15


def _chain_file(path, unit, n_blocks=40):
    """A bare carindb whose block headers count sectors in `unit`-byte sectors."""
    lengths = [2] + [1, 2, 3] * (n_blocks // 3 + 1)
    buf = bytearray()
    sector = 0
    starts = []
    for length in lengths[:n_blocks]:
        buf += bytes(sector * unit - len(buf))          # zero padding up to the block start
        buf += struct.pack(">IHBB", sector << 8 | length, 0x12 if sector == 0 else 0x04, 0, 1)
        starts.append((sector, length))
        sector += length
    buf += bytes(sector * unit - len(buf))
    path.write_bytes(bytes(buf))
    return starts


@pytest.mark.parametrize("unit", [512, 2048])
def test_probe_sector_size_follows_the_block_chain(tmp_path, unit):
    from carin.parser.iso import RawImage
    f = tmp_path / "carindb"
    _chain_file(f, unit)
    img = RawImage(str(f))
    assert CarinVolume.probe_sector_size(img, img.files["/carindb"]) == unit


def test_raw_carindb_opens_and_walks_with_a_512_byte_unit(tmp_path):
    from carin.parser.iso import RawImage, open_image
    f = tmp_path / "carindb"
    starts = _chain_file(f, 512)
    img = open_image(str(f))
    assert isinstance(img, RawImage)           # not an ISO 9660 image
    vol = CarinVolume(img)
    assert vol.sector_size == 512
    walked = [(b.sector, b.length) for b in vol.walk()]
    assert walked == starts
    assert vol.block(starts[3][0]).type == 0x04


def _iso_with(carindb):
    """A plain ISO 9660 image (2048-byte sectors): PVD at LBA 16, root directory at 17, /carindb from 18."""
    def record(name, lba, size, flags=0):
        r = bytearray(33 + len(name) + (len(name) + 1) % 2)
        r[0], r[25], r[32] = len(r), flags, len(name)
        struct.pack_into("<I", r, 2, lba)
        struct.pack_into("<I", r, 10, size)
        r[33:33 + len(name)] = name
        return bytes(r)

    pvd = bytearray(2048)
    pvd[:6] = b"\x01CD001"
    pvd[8:40], pvd[40:72] = b"CD_99999_5001".ljust(32), b"NAV_DB".ljust(32)
    pvd[156:190] = record(b"\0", 17, 2048, 2)
    root = record(b"\0", 17, 2048, 2) + record(b"\1", 17, 2048, 2) + record(b"carindb;1", 18, len(carindb))
    return bytes(16 * 2048) + bytes(pvd) + root.ljust(2048, b"\0") + carindb.ljust(-(-len(carindb) // 2048) * 2048, b"\0")


def _raw_cd(iso, mode):
    """The same image as raw 2352-byte sectors, with sync, address, mode byte and 0xEE for the EDC/ECC."""
    out = bytearray()
    for i in range(0, len(iso), 2048):
        subheader = b"\x00\x00\x08\x00" * 2 if mode == 2 else b""
        sector = b"\x00" + b"\xff" * 10 + b"\x00" + b"\x00\x02\x00" + bytes([mode]) + subheader + iso[i:i + 2048]
        out += sector.ljust(2352, b"\xee")
    return bytes(out)


@pytest.mark.parametrize("mode", [1, 2])
def test_raw_cd_image_reads_like_the_plain_iso(tmp_path, mode):
    from carin.parser.iso import IsoImage, open_image
    db = tmp_path / "carindb"
    starts = _chain_file(db, 2048)
    carindb = db.read_bytes()
    plain, raw = tmp_path / "disc.iso", tmp_path / "disc.img"
    plain.write_bytes(_iso_with(carindb))
    raw.write_bytes(_raw_cd(plain.read_bytes(), mode))
    a, b = IsoImage(str(plain)), open_image(str(raw))
    assert (a.raw_mode, b.raw_mode) == (None, mode)
    assert (b.system_id, b.volume_id) == ("CD_99999_5001", "NAV_DB") == (a.system_id, a.volume_id)
    assert a.files == b.files
    f = b.files["/carindb"]
    for offset, length in [(0, 8), (2040, 16), (2048, 2048), (100, 9000), (f.size - 5, 100), (f.size, 1)]:
        assert b.read(f, offset, length) == a.read(f, offset, length) == carindb[offset:offset + length]
    vol = CarinVolume(b)
    assert vol.sector_size == 2048
    assert [(x.sector, x.length) for x in vol.walk()] == starts


def test_raw_cd_image_with_another_mode_is_refused(tmp_path):
    from carin.parser.iso import IsoImage
    f = tmp_path / "disc.img"
    f.write_bytes(_raw_cd(_iso_with(bytes(4096)), 0))
    with pytest.raises(ValueError, match="mode 0"):
        IsoImage(str(f))


def test_write_block_refuses_a_raw_cd_image(tmp_path):
    from carin.parser.iso import IsoImage
    from carin.parser.volume_edit import write_block
    db, img = tmp_path / "carindb", tmp_path / "disc.img"
    _chain_file(db, 2048)
    img.write_bytes(_raw_cd(_iso_with(db.read_bytes()), 2))
    before = img.read_bytes()
    with pytest.raises(ValueError, match="EDC/ECC"):
        write_block(CarinVolume(IsoImage(str(img))), str(img), 0, bytes(2048))
    assert img.read_bytes() == before


def test_explicit_sector_size_overrides_the_probe(tmp_path):
    from carin.parser.iso import RawImage
    f = tmp_path / "carindb"
    _chain_file(f, 512)
    assert CarinVolume(RawImage(str(f)), sector_size=2048).sector_size == 2048


def test_empty_file_defaults_to_the_cd_unit(tmp_path):
    from carin.parser.iso import RawImage
    f = tmp_path / "carindb"
    f.write_bytes(bytes(8192))
    assert CarinVolume(RawImage(str(f))).sector_size == 2048


def test_subrel_is_read_from_superblock():
    sb = bytearray(4096)
    struct.pack_into(">H", sb, 0x22, 8)
    vol = CarinVolume.__new__(CarinVolume)
    vol._subrel = None
    vol.read_sectors = lambda sector, count: bytes(sb)
    assert vol.subrel == 8
    vol.subrel = 16
    assert vol.subrel == 16
