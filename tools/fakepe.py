"""A synthetic PE32 image for the research tools' tests: never a game file.

Layout: a 0x200-byte header, `.text` at file offset 0x200 (virtual 0x1000),
`.rsrc` at 0x400 (virtual 0x2000) holding a fixed version record. It has the
header fields the tools read and nothing else: no imports, no entry code."""
import struct

TEXT_VA, TEXT_OFF, TEXT_BYTES = 0x1000, 0x200, 0x200
RSRC_VA, RSRC_OFF = 0x2000, 0x400
IMAGE_BASE, SIZE_OF_IMAGE = 0x400000, 0x3000


def fixed_version(file_version=(1, 0, 0, 1), product_version=(0, 5, 0, 1)):
    """The 52-byte fixed (numeric) version record: signature, structure
    version, four version words, flags mask, flags, OS, type, subtype, date."""
    join = lambda w: ((w[0] & 0xFFFF) << 16) | (w[1] & 0xFFFF)
    words = [join(file_version[:2]), join(file_version[2:]), join(product_version[:2]), join(product_version[2:])]
    return struct.pack("<13I", 0xFEEF04BD, 0x00010000, *words, 0x3F, 0, 0x40004, 1, 0, 0, 0)


def image(text=b"\x90" * 64, product_version=(0, 5, 0, 1), stamp=1094653622, entry=0x1A313B):
    if len(text) > TEXT_BYTES:
        raise ValueError("text does not fit the section")
    head = bytearray(TEXT_OFF)
    head[0:2] = b"MZ"
    struct.pack_into("<I", head, 0x3C, 0x40)                                        # e_lfanew
    head[0x40:0x44] = b"PE\0\0"
    struct.pack_into("<HHIIIHH", head, 0x44, 0x14C, 2, stamp, 0, 0, 0xE0, 0x102)   # COFF: i386, 2 sections
    o = 0x58                                                                        # optional header
    struct.pack_into("<HBB", head, o, 0x10B, 7, 0)                                  # PE32, linker 7.0
    struct.pack_into("<III", head, o + 4, len(text), 0x400, 0)                     # sizes of code and data
    struct.pack_into("<III", head, o + 16, entry, TEXT_VA, RSRC_VA)                # entry point, code, data
    struct.pack_into("<II", head, o + 28, IMAGE_BASE, 0x1000)                      # image base, section alignment
    struct.pack_into("<I", head, o + 36, 0x200)                                     # file alignment
    struct.pack_into("<HHHHHH", head, o + 40, 4, 0, 0, 0, 4, 0)                    # OS, image, subsystem 4.0
    struct.pack_into("<III", head, o + 56, SIZE_OF_IMAGE, TEXT_OFF, 0)             # image size, header size, checksum
    struct.pack_into("<HH", head, o + 68, 2, 0)                                     # Windows GUI, no DLL flags
    struct.pack_into("<IIII", head, o + 72, 0x100000, 0x1000, 0x100000, 0x1000)    # stack and heap
    struct.pack_into("<II", head, o + 88, 0, 16)                                    # loader flags, 16 directories
    struct.pack_into("<II", head, o + 96 + 16, RSRC_VA, 0x200)                      # directory 2: resources
    s = o + 0xE0                                                                   # the section table
    for i, (name, vaddr, vsize, roff, chars) in enumerate((
            (".text", TEXT_VA, len(text), TEXT_OFF, 0x60000020),
            (".rsrc", RSRC_VA, 0x200, RSRC_OFF, 0x40000040))):
        struct.pack_into("<8sIIIIIIHHI", head, s + 40 * i, name.encode(), vsize, vaddr, 0x200, roff, 0, 0, 0, 0, chars)
    rsrc = fixed_version(product_version=product_version).ljust(0x200, b"\0")
    return bytes(head) + text.ljust(TEXT_BYTES, b"\x90") + rsrc
