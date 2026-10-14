#!/usr/bin/env python3
"""A small QR code encoder: one text (a URL) in byte mode, error correction level M, versions 1 to 10 (up to 213
bytes), as an SVG. No network, no library: Settings shows the phone address as a code to scan.

    qr.py "<text>"          prints the SVG

The method is the standard one (ISO/IEC 18004): data bits, Reed-Solomon error correction per block, interleaved,
laid in the matrix around the function patterns, then the mask with the lowest penalty.
"""
import sys

# per version 1..10, level M: error correction codewords per block, and the number of blocks
ECC_PER_BLOCK = (None, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26)
BLOCKS = (None, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5)
MAX_VERSION = 10
FORMAT_M = 0                                           # level M's two format bits


def raw_modules(version):
    """The modules left for data and error correction in a version (all but the function patterns)."""
    result = (16 * version + 128) * version + 64
    if version >= 2:
        count = version // 7 + 2
        result -= (25 * count - 10) * count - 55
        if version >= 7:
            result -= 36
    return result


def data_codewords(version):
    return raw_modules(version) // 8 - ECC_PER_BLOCK[version] * BLOCKS[version]


def gf_multiply(x, y):
    z = 0
    for i in reversed(range(8)):
        z = (z << 1) ^ ((z >> 7) * 0x11D)
        z ^= ((y >> i) & 1) * x
    return z


def rs_divisor(degree):
    result = [0] * (degree - 1) + [1]
    root = 1
    for _ in range(degree):
        for j in range(degree):
            result[j] = gf_multiply(result[j], root)
            if j + 1 < degree:
                result[j] ^= result[j + 1]
        root = gf_multiply(root, 0x02)
    return result


def rs_remainder(data, divisor):
    result = [0] * len(divisor)
    for byte in data:
        factor = byte ^ result.pop(0)
        result.append(0)
        for i, coefficient in enumerate(divisor):
            result[i] ^= gf_multiply(coefficient, factor)
    return result


def codewords(data, version):
    """The data codewords (mode, length, bytes, terminator, padding), split into blocks, each with its error
    correction, interleaved."""
    bits = [0, 1, 0, 0]                                  # byte mode
    count_bits = 8 if version <= 9 else 16
    bits += [(len(data) >> i) & 1 for i in reversed(range(count_bits))]
    for byte in data:
        bits += [(byte >> i) & 1 for i in reversed(range(8))]
    capacity = data_codewords(version) * 8
    bits += [0] * min(4, capacity - len(bits))
    bits += [0] * (-len(bits) % 8)
    words = [int("".join(map(str, bits[i:i + 8])), 2) for i in range(0, len(bits), 8)]
    pad = 0xEC
    while len(words) < capacity // 8:
        words.append(pad)
        pad ^= 0xEC ^ 0x11
    count, ecc_len = BLOCKS[version], ECC_PER_BLOCK[version]
    raw = raw_modules(version) // 8
    short = count - raw % count
    short_len = raw // count
    divisor = rs_divisor(ecc_len)
    blocks, k = [], 0
    for i in range(count):
        part = words[k:k + short_len - ecc_len + (0 if i < short else 1)]
        k += len(part)
        ecc = rs_remainder(part, divisor)
        if i < short:
            part.append(0)                               # a place holder, skipped below
        blocks.append(part + ecc)
    result = []
    for i in range(len(blocks[0])):
        for j, block in enumerate(blocks):
            if i != short_len - ecc_len or j >= short:
                result.append(block[i])
    return result


class Matrix:
    def __init__(self, version):
        self.version = version
        self.size = version * 4 + 17
        self.dark = [[False] * self.size for _ in range(self.size)]
        self.function = [[False] * self.size for _ in range(self.size)]

    def put(self, x, y, dark):
        self.dark[y][x] = dark
        self.function[y][x] = True

    def functions(self):
        size = self.size
        for i in range(size):
            self.put(6, i, i % 2 == 0)
            self.put(i, 6, i % 2 == 0)
        for cx, cy in ((3, 3), (size - 4, 3), (3, size - 4)):
            for dy in range(-4, 5):
                for dx in range(-4, 5):
                    x, y = cx + dx, cy + dy
                    if 0 <= x < size and 0 <= y < size:
                        self.put(x, y, max(abs(dx), abs(dy)) not in (2, 4))
        positions = self.alignment()
        last = len(positions) - 1
        for i, cx in enumerate(positions):
            for j, cy in enumerate(positions):
                if (i, j) in ((0, 0), (0, last), (last, 0)):
                    continue
                for dy in range(-2, 3):
                    for dx in range(-2, 3):
                        self.put(cx + dx, cy + dy, max(abs(dx), abs(dy)) != 1)
        self.format_bits(0)
        if self.version >= 7:
            rem = self.version
            for _ in range(12):
                rem = (rem << 1) ^ ((rem >> 11) * 0x1F25)
            bits = self.version << 12 | rem
            for i in range(18):
                bit = (bits >> i) & 1 == 1
                a, b = size - 11 + i % 3, i // 3
                self.put(a, b, bit)
                self.put(b, a, bit)

    def alignment(self):
        if self.version == 1:
            return []
        count = self.version // 7 + 2
        step = (self.version * 8 + count * 3 + 5) // (count * 4 - 4) * 2
        return [6] + list(reversed([self.size - 7 - i * step for i in range(count - 1)]))

    def format_bits(self, mask):
        data = FORMAT_M << 3 | mask
        rem = data
        for _ in range(10):
            rem = (rem << 1) ^ ((rem >> 9) * 0x537)
        bits = (data << 10 | rem) ^ 0x5412
        bit = lambda i: (bits >> i) & 1 == 1
        size = self.size
        for i in range(6):
            self.put(8, i, bit(i))
        self.put(8, 7, bit(6))
        self.put(8, 8, bit(7))
        self.put(7, 8, bit(8))
        for i in range(9, 15):
            self.put(14 - i, 8, bit(i))
        for i in range(8):
            self.put(size - 1 - i, 8, bit(i))
        for i in range(8, 15):
            self.put(8, size - 15 + i, bit(i))
        self.put(8, size - 8, True)

    def place(self, words):
        i, right, size = 0, self.size - 1, self.size
        while right >= 1:
            if right == 6:
                right = 5
            for vert in range(size):
                for j in range(2):
                    x = right - j
                    upward = (right + 1) & 2 == 0
                    y = size - 1 - vert if upward else vert
                    if not self.function[y][x] and i < len(words) * 8:
                        self.dark[y][x] = (words[i >> 3] >> (7 - (i & 7))) & 1 == 1
                        i += 1
            right -= 2

    def apply(self, mask):
        test = MASKS[mask]
        for y in range(self.size):
            for x in range(self.size):
                if not self.function[y][x] and test(x, y):
                    self.dark[y][x] = not self.dark[y][x]

    def penalty(self):
        size, grid, score = self.size, self.dark, 0
        lines = [row for row in grid] + [[grid[y][x] for y in range(size)] for x in range(size)]
        finder = ([True, False, True, True, True, False, True] + [False] * 4,
                  [False] * 4 + [True, False, True, True, True, False, True])
        for line in lines:
            run = 1
            for i in range(1, size + 1):
                if i < size and line[i] == line[i - 1]:
                    run += 1
                    continue
                if run >= 5:
                    score += 3 + run - 5
                run = 1
            for i in range(size - 10):
                if line[i:i + 11] in finder:
                    score += 40
        for y in range(size - 1):
            for x in range(size - 1):
                if grid[y][x] == grid[y][x + 1] == grid[y + 1][x] == grid[y + 1][x + 1]:
                    score += 3
        dark = sum(sum(row) for row in grid)
        total = size * size
        score += ((abs(dark * 20 - total * 10) + total - 1) // total - 1) * 10
        return score


MASKS = (lambda x, y: (x + y) % 2 == 0, lambda x, y: y % 2 == 0, lambda x, y: x % 3 == 0,
         lambda x, y: (x + y) % 3 == 0, lambda x, y: (x // 3 + y // 2) % 2 == 0,
         lambda x, y: x * y % 2 + x * y % 3 == 0, lambda x, y: (x * y % 2 + x * y % 3) % 2 == 0,
         lambda x, y: ((x + y) % 2 + x * y % 3) % 2 == 0)


def matrix(text):
    """The modules of the code for `text`, rows of booleans (True: dark). ValueError when it is too long."""
    data = text.encode("utf-8")
    version = next((v for v in range(1, MAX_VERSION + 1) if len(data) <= data_codewords(v) - (2 if v <= 9 else 3)),
                   None)
    if version is None:
        raise ValueError(f"too long for a QR code here ({len(data)} bytes)")
    words = codewords(data, version)
    return min((masked(version, words, mask) for mask in range(8)), key=lambda found: found[0])[1].dark


def masked(version, words, mask):
    """The matrix of `words` with `mask` applied: (its penalty, it). The lowest penalty wins, the first of equals."""
    grid = Matrix(version)
    grid.functions()
    grid.place(words)
    grid.apply(mask)
    grid.format_bits(mask)
    return grid.penalty(), grid


def svg(text, border=4):
    """The code as an SVG: one path of dark squares, with a quiet zone of `border` modules."""
    rows = matrix(text)
    size = len(rows) + border * 2
    cells = "".join(f"M{x + border},{y + border}h1v1h-1z" for y, row in enumerate(rows) for x, dark in enumerate(row)
                    if dark)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" shape-rendering="crispEdges">'
            f'<rect width="{size}" height="{size}" fill="#fff"/><path d="{cells}" fill="#000"/></svg>')


if __name__ == "__main__":
    print(svg(sys.argv[1]))
