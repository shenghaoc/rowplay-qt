# SPDX-License-Identifier: GPL-3.0-or-later
"""The baked SkiErg and BikeErg skies (issue #67): the port of Qt's procedural
sky and the HDR reader that checks what Blender writes. Run with
python3 -m unittest discover -s tools/blender."""

import math
from pathlib import Path
import tempfile
import unittest

import numpy as np

import sport_skies


def encode_rgbe(pixels):
    """Flat RGBE texels the way Qt's own `toRGBE8` makes them (truncating)."""
    peak = pixels.max(axis=-1)
    mantissa, exponent = np.frexp(peak)
    scale = np.where(peak > 0, mantissa * 256.0 / np.maximum(peak, 1e-30), 0.0)
    rgbe = np.zeros(pixels.shape[:-1] + (4,), dtype=np.uint8)
    rgbe[..., :3] = (pixels * scale[..., None]).astype(np.uint8)
    rgbe[..., 3] = np.where(peak > 0, exponent + 128, 0)
    return rgbe


def write_hdr(path, rgbe, run_length):
    height, width, _ = rgbe.shape
    out = bytearray(b"#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n")
    out += f"-Y {height} +X {width}\n".encode()
    for row in rgbe:
        if not run_length:
            out += row.tobytes()
            continue
        out += bytes((2, 2, width >> 8, width & 0xFF))
        for channel in range(4):
            values = row[:, channel]
            col = 0
            while col < width:
                run = 1
                while col + run < width and run < 127 and values[col + run] == values[col]:
                    run += 1
                if run > 2:
                    out += bytes((128 + run, values[col]))
                else:
                    run = min(width - col, 128)
                    out += bytes((run,)) + values[col:col + run].tobytes()
                col += run
    path.write_bytes(bytes(out))


class SportSkyTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.skies = {sky["name"]: sky for sky in sport_skies.SKIES}
        cls.images = {name: sport_skies.radiance(sky) for name, sky in cls.skies.items()}

    def test_four_skies_one_per_sport_and_scheme(self):
        self.assertEqual(sorted((s["sport"], s["scheme"]) for s in sport_skies.SKIES),
                         [("bike", "dark"), ("bike", "light"), ("ski", "dark"), ("ski", "light")])
        for name, image in self.images.items():
            self.assertEqual(image.shape, (512, 1024, 3), name)
            self.assertEqual(image.dtype, np.float32)
            self.assertTrue(np.isfinite(image).all())
            self.assertGreater(image.min(), 0.0)

    def test_regeneration_is_identical(self):
        for name, sky in self.skies.items():
            self.assertTrue(np.array_equal(sport_skies.radiance(sky), self.images[name]), name)

    def test_qt_colour_conversion(self):
        # QColor(#808080).redF() is 128/255: above Qt's 0.04045 threshold.
        self.assertAlmostEqual(sport_skies.linear_color("#808080")[0],
                               ((128 / 255 + 0.055) / 1.055) ** 2.4, places=12)
        self.assertAlmostEqual(sport_skies.linear_color("#0a0000")[0], 10 / 255 / 12.92, places=12)

    def test_ground_is_the_palette_ground(self):
        # Every row below the horizon is the ground colour, unscaled.
        for name, image in self.images.items():
            ground = sport_skies.linear_color(self.skies[name]["ground"])
            np.testing.assert_allclose(image[260:], np.broadcast_to(ground, image[260:].shape),
                                       rtol=1e-6, err_msg=name)

    def test_horizon_and_zenith_away_from_the_sun(self):
        # The column opposite the sun (beyond its 100-degree glow at the
        # horizon) runs from the horizon colour up to the top colour.
        for name, image in self.images.items():
            sky = self.skies[name]
            longitude = float(sky["sunLongitude"])
            # Column i sits at phi = 2 pi i / (w - 1), where the normal is
            # (-sin phi sin theta, ., -cos phi sin theta); the sun's direction
            # (-cos a sin b, ., -cos a cos b) puts it at phi = b.
            opposite = int(round(((longitude + 180.0) % 360.0) / 360.0 * 1023))
            horizon = sport_skies.linear_color(sky["skyHorizon"])
            top = sport_skies.linear_color(sky["skyTop"])
            # Row 255 is 0.18 degrees above the horizon, a few per cent of
            # the way to the top colour.
            gap = np.abs(top - horizon).max()
            self.assertLess(np.abs(image[255, opposite] - horizon).max(), 0.05 * gap, name)
            # The zenith is 34-38 degrees from the sun: the glow leaves
            # (1 - x)^20 of the sun there, x near 1/3, about 0.03 %.
            self.assertLess(np.abs(image[0, opposite] - top).max(), 1e-3, name)

    def test_the_sun_disc_sits_at_the_sun_direction(self):
        for name, image in self.images.items():
            sky = self.skies[name]
            latitude, longitude = float(sky["sunLatitude"]), float(sky["sunLongitude"])
            row = int(round((90.0 - latitude) / 180.0 * 511))
            col = int(round((longitude % 360.0) / 360.0 * 1023))
            sun = sport_skies.linear_color(sky["sun"])
            np.testing.assert_allclose(image[row, col], sun, rtol=1e-6, err_msg=name)
            # The disc is one degree wide: 3 texels across at 1024 columns.
            self.assertLess(np.abs(image[row, (col + 8) % 1024] - sun).max() / sun.max(), 1.0)
            self.assertGreater(np.abs(image[row, (col + 8) % 1024] - sun).max(), 0.0)

    def test_sun_direction_matches_the_palette_derivation(self):
        # palette.rs: elevation asin(y / |o|), azimuth atan2(-x, -z) of the
        # web offsets; the direction must point back along each offset.
        offsets = {"ski": (16.0, 28.0, 10.0), "bike": (12.0, 20.0, -10.0)}
        for sky in sport_skies.SKIES:
            offset = np.array(offsets[sky["sport"]])
            direction = sport_skies.sun_direction(float(sky["sunLatitude"]),
                                                  float(sky["sunLongitude"]))
            np.testing.assert_allclose(direction, offset / np.linalg.norm(offset), atol=1e-6)

    def test_ease_is_qts(self):
        self.assertEqual(sport_skies.ease(np.array(0.0), 0.5), 0.0)
        self.assertEqual(sport_skies.ease(np.array(1.0), 0.5), 1.0)
        self.assertAlmostEqual(float(sport_skies.ease(np.array(0.5), 0.25)), 1 - 0.5 ** 4)
        self.assertEqual(float(sport_skies.ease(np.array(2.0), 0.25)), 1.0)
        with self.assertRaises(ValueError):
            sport_skies.ease(np.array(0.5), 2.0)

    def test_hdr_reader_round_trips_flat_and_run_length_files(self):
        image = self.images["sky-bike-light"][::16, ::16].copy()
        rgbe = encode_rgbe(image)
        with tempfile.TemporaryDirectory() as temp:
            for run_length in (False, True):
                path = Path(temp) / f"sky-{run_length}.hdr"
                write_hdr(path, rgbe, run_length)
                decoded = sport_skies.read_hdr(path)
                self.assertEqual(decoded.shape, image.shape)
                error = sport_skies.check_written(path, image)
                self.assertLess(error, 2.0 ** -7)
                self.assertTrue(np.array_equal(decoded, sport_skies.read_hdr(path)))

    def test_hdr_check_rejects_another_sky(self):
        image = self.images["sky-ski-light"][::16, ::16].copy()
        other = self.images["sky-ski-dark"][::16, ::16].copy()
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "sky.hdr"
            write_hdr(path, encode_rgbe(image), True)
            with self.assertRaises(ValueError):
                sport_skies.check_written(path, other)
            with self.assertRaises(ValueError):
                sport_skies.check_written(path, image[:-1])
            path.write_bytes(b"not an HDR")
            with self.assertRaisesRegex(ValueError, "header"):
                sport_skies.read_hdr(path)


if __name__ == "__main__":
    unittest.main()
