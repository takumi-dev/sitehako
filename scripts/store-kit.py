"""Assemble a local, unsigned Windows review kit from the verified v0.1.0 download."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from struct import unpack_from
from xml.etree import ElementTree
from zipfile import ZipFile, ZIP_DEFLATED
import sys

ROOT = Path(__file__).resolve().parents[1]
WIN = ROOT / "packaging/windows"
STORE = WIN / "store"
RELEASE = "SiteHako-0.1.0-windows-x64.zip"
EXPECTED = "22d718d2831e1fe7e06d5f64301d7883143c873f227df9a69d4b253f5fcb61bc"


def require(ok, message):
    if not ok:
        raise ValueError(message)


def check_release(raw):
    require(sha256(raw).hexdigest() == EXPECTED, "Windows release checksum mismatch")
    with ZipFile(BytesIO(raw)) as archive:
        require(archive.testzip() is None, "Invalid Windows archive")
        for file in ("LICENSE", "notices/rust-licenses.txt", "notices/SiteOne-Crawler-MIT.txt"):
            require(archive.read("SiteHako/" + file).strip(), "Missing notice")
        for file in ("SiteHako.exe", "siteone-crawler.exe"):
            data = archive.read("SiteHako/" + file)
            start = unpack_from("<I", data, 60)[0]
            require(data[:2] == b"MZ" and data[start:start+6] == b"PE\0\0\x64\x86", "Expected x64 PE")


def check_manifest(raw):
    root = ElementTree.fromstring(raw)
    identity = root.find("{*}Identity")
    require(identity.get("Name") == "SiteHako.LocalPreview" and
            identity.get("Publisher") == "CN=SiteHako Preview" and
            identity.get("ProcessorArchitecture") == "x64", "Expected x64 preview identity")
    require(root.findtext("{*}Properties/{*}DisplayName") == "SiteHako", "Unexpected display name")
    require(root.find("{*}Applications/{*}Application").get("Executable") == "SiteHako.exe", "Wrong app")
    require({x.get("Language") for x in root.findall("{*}Resources/{*}Resource")} ==
            {"ja-JP", "en-US"}, "Missing language")
    require([x.get("Name") for x in root.find("{*}Capabilities")] == ["runFullTrust"], "Check capabilities")
    require(any(x.get("Name") == "Microsoft.VCLibs.140.00.UWPDesktop" for x in
                root.findall("{*}Dependencies/{*}PackageDependency")), "Missing VC runtime")


def assemble(path):
    data = path.read_bytes()
    check_release(data)
    files = {RELEASE: data}
    for p in [ROOT/"PRIVACY.md", ROOT/"scripts/windows-msix.ps1", WIN/"AppxManifest.xml",
              STORE/"listing.md", STORE/"prepare.ps1", STORE/"README.ja.md", STORE/"StoreLogo.png",
              *(WIN/f"Assets/Logo{n}.png" for n in (44, 50, 150))]:
        require(p.is_file() and not p.is_symlink(), "Expected regular file")
        key = p.name if p.parent == STORE else p.relative_to(ROOT).as_posix()
        files[key] = p.read_bytes()
        if p.suffix == ".png":
            size = 300 if p.parent == STORE else int(p.stem[4:])
            require(files[key].startswith(b"\x89PNG\r\n\x1a\n") and
                    unpack_from(">II", files[key], 16) == (size, size), "Unexpected logo")
    check_manifest(files["packaging/windows/AppxManifest.xml"])
    require(EXPECTED.encode() in files["scripts/windows-msix.ps1"], "Inconsistent ZIP verification")
    out = ROOT/"build/store/SiteHako-0.1.0-StoreKit.zip"
    out.parent.mkdir(parents=True, exist_ok=True)
    with ZipFile(out, "w", ZIP_DEFLATED) as z:
        for key, value in files.items():
            z.writestr(key, value)
    with ZipFile(out) as z:
        require(set(z.namelist()) == set(files) and all(z.read(k) == v for k, v in files.items()),
                "Kit verification failed")
    print(out.name, sha256(out.read_bytes()).hexdigest())


if __name__ == "__main__":
    assemble(Path(sys.argv[1]) if len(sys.argv) == 2 else ROOT/"build/release/v0.1.0"/RELEASE)
