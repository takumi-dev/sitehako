"""Offline checks for Store identity, versioning and downloaded build artifacts."""
from pathlib import Path
import hashlib
import runpy
import tempfile
import unittest
from zipfile import ZipFile

api = runpy.run_path(str(Path(__file__).resolve().parents[1] / 'scripts/store-update.py'))
update, verify = api['update'], api['verify']


class StoreUpdate(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.package = self.root / 'SiteHako-store-x64.msix'
        self.make()

    def make(self, number='1.0.2.0', name='Example.SiteHako', publisher='CN=12345678-0000-0000-0000-000000000000',
             engine=True, notices=True):
        xml = f"""<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10">
          <Identity Name="{name}" Publisher="{publisher}" ProcessorArchitecture="x64" Version="{number}"/>
          <Properties><PublisherDisplayName>Example</PublisherDisplayName></Properties>
          <Applications><Application Executable="SiteHako.exe"/></Applications>
        </Package>"""
        with ZipFile(self.package, 'w') as z:
            z.writestr('AppxManifest.xml', xml)
            z.writestr('SiteHako.exe', b'fixture')
            if engine:
                z.writestr('siteone-crawler.exe', b'fixture')
            if notices:
                z.writestr('notices/rust-licenses.txt', 'fixture')
        digest = hashlib.sha256(self.package.read_bytes()).hexdigest()
        (self.root / 'SHA256SUMS').write_text(digest + '  ' + self.package.name + '\n')
        (self.root / 'commit.txt').write_text('revision\n')

    def test_increment(self):
        self.assertEqual(update(self.package)['store_version'], '1.0.3.0')
        self.assertEqual(update(self.package, '2.0.0.0')['store_version'], '2.0.0.0')

    def test_invalid_versions(self):
        for v in ('1.0.2.0', '1.0.1.0', '0.1.4.0', '1.0.03.0', '1.0.4.1', '1.65536.0.0', '1.1', '1.0.4.0\n'):
            with self.subTest(v=v), self.assertRaises(ValueError):
                update(self.package, v)
        self.make('1.0.65535.0')
        with self.assertRaises(ValueError):
            update(self.package)
        self.assertEqual(update(self.package, '1.1.0.0')['store_version'], '1.1.0.0')

    def test_reject_preview_or_incomplete(self):
        for args in [dict(name='SiteHako.LocalPreview'), dict(publisher='CN=Example'), dict(engine=False)]:
            self.make(**args)
            with self.assertRaises(ValueError):
                update(self.package)

    def test_require_exact_artifact(self):
        fields = update(self.package)
        self.make('1.0.3.0')
        self.assertEqual(verify(self.root, fields, 'revision'), self.package)
        with self.assertRaises(ValueError):
            verify(self.root, fields, 'wrong-commit')
        (self.root / 'SHA256SUMS').write_text('incorrect')
        with self.assertRaises(ValueError):
            verify(self.root, fields, 'revision')
        for args in [dict(number='1.0.2.0'), dict(number='1.0.3.0', name='Example.Other'),
                     dict(number='1.0.3.0', notices=False)]:
            self.make(**args)
            with self.assertRaises(ValueError):
                verify(self.root, fields, 'revision')


if __name__ == '__main__':
    unittest.main()
