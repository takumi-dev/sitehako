"""Local store kit checks. No sign-in, network or Windows SDK needed."""
import runpy
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
kit = runpy.run_path(str(ROOT / "scripts/store-kit.py"))
manifest = (ROOT / "packaging/windows/AppxManifest.xml").read_bytes()


class StoreTests(unittest.TestCase):
    def test_preview(self):
        kit["check_manifest"](manifest)

    def test_reject_changes(self):
        for field in (b"SiteHako.LocalPreview", b"CN=SiteHako Preview", b"x64", b"SiteHako.exe",
                      b"ja-JP", b"en-US", b"runFullTrust", b"Microsoft.VCLibs.140.00.UWPDesktop"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                kit["check_manifest"](manifest.replace(field, b"unexpected"))

    def test_zip_rejected_before_unpack(self):
        for raw in (b"", b"PK", b"PK\x03\x04unexpected"):
            with self.assertRaisesRegex(ValueError, "checksum mismatch"):
                kit["check_release"](raw)


if __name__ == "__main__":
    unittest.main()
