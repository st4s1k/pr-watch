"""The QR code Settings shows for the phone's address (qr.py): known codes, every size, the finder patterns. Seconds."""
import hashlib
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from phone import qr  # noqa: E402


def fingerprint(rows):
    return hashlib.sha256("".join("1" if dark else "0" for row in rows for dark in row).encode()).hexdigest()[:16]


class QrCode(unittest.TestCase):
    def test_known_codes(self):
        """Both were read back by macOS's own QR reader (CoreImage) when the encoder was written: version 5 and 4,
        so two blocks, and the mask chosen by penalty."""
        self.assertEqual((len(qr.matrix("https://macbook-pro.tail1234.ts.net/?t=AbCdEfGhIjKlMnOpQrStUvWx")),
                          fingerprint(qr.matrix("https://macbook-pro.tail1234.ts.net/?t=AbCdEfGhIjKlMnOpQrStUvWx"))),
                         (37, "fc9d01eef1420fea"))
        self.assertEqual(fingerprint(qr.matrix("c" * 60)), "5c92f7bd59febdf7")

    def test_sizes_and_finder_patterns(self):
        for length, size in ((1, 21), (14, 21), (15, 25), (84, 37), (213, 57)):
            rows = qr.matrix("x" * length)
            self.assertEqual(len(rows), size, length)
            for x, y in ((0, 0), (size - 7, 0), (0, size - 7)):   # the three corners: 7x7, dark ring, light, dark 3x3
                self.assertTrue(all(rows[y][x + i] and rows[y + 6][x + i] and rows[y + i][x] for i in range(7)))
                self.assertFalse(rows[y + 1][x + 1])
                self.assertTrue(rows[y + 3][x + 3])
        with self.assertRaises(ValueError):
            qr.matrix("x" * 214)
        self.assertTrue(qr.svg("hi").startswith('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 29"'))


if __name__ == "__main__":
    unittest.main()
