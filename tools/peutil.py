"""PE reading for the research tools: the header fields that tell builds
apart, the section table, the fixed version resource and address mapping.
Standard library only; nothing here identifies a file beyond its bytes."""
import struct

SECTIONS = ("name", "virtual_address", "virtual_size", "raw_bytes", "raw_offset")


def is_pe(data):
    try:
        if data[:2] != b"MZ":
            return False
        pe = struct.unpack_from("<I", data, 0x3C)[0]
        return data[pe:pe + 4] == b"PE\0\0"
    except (struct.error, IndexError):
        return False


def sections(data):
    """The section table as a list of dicts, in file order."""
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    count = struct.unpack_from("<H", data, pe + 6)[0]
    opt_size = struct.unpack_from("<H", data, pe + 20)[0]
    out = []
    for i in range(count):
        s = pe + 24 + opt_size + 40 * i
        name = data[s:s + 8].rstrip(b"\0").decode("latin-1")
        vs, vaddr, rsize, roff = struct.unpack_from("<IIII", data, s + 8)
        out.append(dict(zip(SECTIONS, (name, vaddr, vs, rsize, roff))))
    return out


def header(data):
    """The PE fields that tell builds apart, or None when `data` is not a PE image.
    A digest is never derived here: two builds may share every one of these
    fields (an in-place patch keeps the whole header)."""
    if not is_pe(data):
        return None
    try:
        pe = struct.unpack_from("<I", data, 0x3C)[0]
        machine, nsec, stamp, _, _, opt_size, characteristics = struct.unpack_from("<HHIIIHH", data, pe + 4)
        opt = pe + 24
        magic = struct.unpack_from("<H", data, opt)[0]
        if magic not in (0x10B, 0x20B):
            return {"machine": machine, "optional_magic": magic}
        linker = struct.unpack_from("<BB", data, opt + 2)
        entry = struct.unpack_from("<I", data, opt + 16)[0]
        base = struct.unpack_from("<I" if magic == 0x10B else "<Q", data, opt + (28 if magic == 0x10B else 24))[0]
        sect_align, file_align = struct.unpack_from("<II", data, opt + 32)
        size_image, size_headers, checksum = struct.unpack_from("<III", data, opt + 56)
        subsystem, dll_chars = struct.unpack_from("<HH", data, opt + 68)
        return {
            "machine": machine, "sections": nsec, "time_date_stamp": stamp,
            "characteristics": characteristics, "optional_magic": magic,
            "linker_version": f"{linker[0]}.{linker[1]}",
            "entry_point": entry, "image_base": base,
            "section_alignment": sect_align, "file_alignment": file_align,
            "size_of_image": size_image, "size_of_headers": size_headers,
            "checksum": checksum, "subsystem": subsystem, "dll_characteristics": dll_chars,
        }
    except (struct.error, IndexError):
        return None


def version_info(data):
    """The fixed (numeric) version resource as two strings, or None when the
    image holds none. The string fields beside it are left to the caller:
    they are not diagnostic for this game."""
    i = data.find(struct.pack("<I", 0xFEEF04BD))
    if i < 0 or i + 52 > len(data):
        return None
    f = struct.unpack_from("<13I", data, i)
    quad = lambda ms, ls: ".".join(str(x) for x in (ms >> 16, ms & 0xFFFF, ls >> 16, ls & 0xFFFF))
    return {
        "file_version": quad(f[2], f[3]),
        "product_version": quad(f[4], f[5]),
        "file_flags": f[7], "file_os": f[8], "file_type": f[9],
    }


def image_base(data):
    return struct.unpack_from("<I", data, struct.unpack_from("<I", data, 0x3C)[0] + 24 + 28)[0]


def va_to_offset(data_or_sections, va, base=None):
    """File offset of virtual address `va`, or None when no section holds it.
    `data_or_sections` is the image bytes (whose base is read) or the list
    `sections()` returned, with `base` then required."""
    if isinstance(data_or_sections, (bytes, bytearray)):
        base = image_base(data_or_sections)
    secs = sections(data_or_sections) if isinstance(data_or_sections, (bytes, bytearray)) else data_or_sections
    rva = va - base
    for s in secs:
        if s["virtual_address"] <= rva < s["virtual_address"] + s["raw_bytes"]:
            return s["raw_offset"] + (rva - s["virtual_address"])
    return None


def section_of(secs, va, image_base):
    """`(section name, address)` for `va`; the header has the name `header`."""
    rva = va - image_base
    for s in secs:
        if s["virtual_address"] <= rva < s["virtual_address"] + s["raw_bytes"]:
            return s["name"], va
    return "header", va


def read_immediates(data, value):
    """Virtual addresses where the little-endian dword `value` occurs in the
    image's raw sections. A constant the compiler computes (an add, a mask)
    is not found by this: absence here is not absence in the code."""
    secs = sections(data)
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    base = struct.unpack_from("<I", data, pe + 24 + 28)[0]
    needle = struct.pack("<I", value)
    out = []
    for s in secs:
        blob = data[s["raw_offset"]:s["raw_offset"] + s["raw_bytes"]]
        i = blob.find(needle)
        while i >= 0:
            out.append((s["name"], base + s["virtual_address"] + i))
            i = blob.find(needle, i + 1)
    return out
