import unittest

from run import APP, check_build, select_device
from verify import magenta, pink_text, river_visible


class GuardTests(unittest.TestCase):
    def test_only_one_supported_phone(self):
        phone = {"hardwareProperties": {"productType": "iPhone17,1"},
                 "connectionProperties": {"transportType": "wired"}}
        self.assertEqual(select_device([{}, phone]), phone)
        for devices in [[], [phone, phone], [dict(phone, connectionProperties={"transportType": "localNetwork"})]]:
            with self.assertRaises(SystemExit):
                select_device(devices)

    def test_installed_release_only(self):
        app = dict(bundleIdentifier=APP, version="0.48.0", bundleVersion="24")
        check_build([app])
        for other in [dict(app, bundleIdentifier="space.ekza.omoba.dev"),
                      dict(app, version="0.49.0"), dict(app, bundleVersion="25"), {}]:
            with self.assertRaises(SystemExit):
                check_build([other])

    def test_preview_requires_explicit_matching_bundle_and_build(self):
        name = "org.example.OMOBAPracticePreview"
        app = dict(bundleIdentifier=name, version="0.48.0", bundleVersion="1")
        check_build([app], name)
        with self.assertRaises(SystemExit):
            check_build([app])
        with self.assertRaises(SystemExit):
            check_build([dict(app, bundleVersion="24")], name)
        with self.assertRaises(SystemExit):
            check_build([dict(app, bundleIdentifier="org.example.Other")], "org.example.Other")

    def test_reject_large_magenta_regions(self):
        pink = bytes([230, 30, 220])
        background = bytes([50, 80, 70])
        self.assertTrue(magenta(pink * 70 + background * 30))
        self.assertFalse(magenta(pink * 4 + background * 96))

    def test_small_pink_glyph_regions(self):
        pink = bytes([250, 5, 240])
        background = bytes([50, 80, 70])
        self.assertTrue(pink_text(pink * 4 + background * 996))
        self.assertFalse(pink_text(pink + background * 999))

    def test_river_signal(self):
        water = bytes([5, 150, 160])
        background = bytes([90, 90, 90])
        self.assertTrue(river_visible(water * 6 + background * 94))
        self.assertFalse(river_visible(water * 2 + background * 98))
