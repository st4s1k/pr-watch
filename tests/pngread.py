"""A screenshot's pixels, for tests that measure what a page drew: Chrome's Page.captureScreenshot PNG (8 bits a
channel, RGB or RGBA, not interlaced) as rows of (r, g, b)."""
import struct
import zlib


def paeth(a, b, c):
    """PNG's Paeth guess: of left, up and up-left, the one nearest to left + up - up-left."""
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    return a if pa <= pb and pa <= pc else b if pb <= pc else c


UNDO = {0: lambda x, a, b, c: x, 1: lambda x, a, b, c: x + a, 2: lambda x, a, b, c: x + b,   # each row's filter
        3: lambda x, a, b, c: x + (a + b) // 2, 4: lambda x, a, b, c: x + paeth(a, b, c)}


def pixels(png):
    """The picture's rows, top to bottom, each a list of (r, g, b): the IDAT chunks inflated, each row's filter undone."""
    width, height, depth, colour = struct.unpack(">IIBB", png[16:26])
    assert depth == 8 and colour in (2, 6) and png[28] == 0, f"an 8-bit RGB or RGBA PNG, not interlaced: {png[24:29]}"
    step, data, at = 3 if colour == 2 else 4, b"", 8
    while at < len(png):                                  # the chunks: length, type, data, checksum
        size, kind = struct.unpack(">I4s", png[at:at + 8])
        if kind == b"IDAT":
            data += png[at + 8:at + 8 + size]
        at += 12 + size
    raw, rows, above, length = zlib.decompress(data), [], bytearray(width * step), width * step
    for y in range(height):
        start = y * (length + 1)
        undo, row = UNDO[raw[start]], bytearray(raw[start + 1:start + 1 + length])
        for i in range(length):
            left, corner = (row[i - step], above[i - step]) if i >= step else (0, 0)
            row[i] = undo(row[i], left, above[i], corner) & 0xFF
        rows.append([tuple(row[x:x + 3]) for x in range(0, length, step)])
        above = row
    return rows
