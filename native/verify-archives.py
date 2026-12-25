"""Read-only checks for the beta3 to alpha8 release series."""
from pathlib import Path
from hashlib import sha256
from zipfile import ZipFile
import json

root = Path(__file__).resolve().parents[1] / "release"
versions = [f"0.3.0-beta{i}" for i in range(3, 6)] + [f"0.4.0-alpha{i}" for i in range(1, 9)]


def check(name, required, version=None):
    path = root / (name + ".zip")
    with ZipFile(path) as z:
        entries = z.namelist()
        assert len({x.lower() for x in entries}) == len(entries)
        assert z.testzip() is None
        for entry in entries:
            assert not entry.startswith(("/", "\\")) and ".." not in Path(entry).parts
            if entry.endswith("/"):
                continue
            data = z.read(entry)
            assert data == (root / name / entry).read_bytes(), entry
            if entry.endswith(".json"):
                json.loads(data)
        assert set(required).issubset(entries)
        if version:
            assert ("NTRFramework " + version + " Skyrim").encode() in z.read(required[0])
        print(name, len(entries), sha256(path.read_bytes()).hexdigest())


for version in versions:
    check("NTRFramework-" + version, ["SKSE/Plugins/NTRFramework.dll", "NTRFramework.esp",
          "Magelight/NTRFramework/settings.js", "Scripts/NTRTravelBridge.pex"], version)
check("NTRFramework-Authors-" + versions[-1], ["API-0.4.md", "packcheck.exe", "Check-Packs.cmd"])
check("Letters-from-Whiterun-" + versions[-1], ["SKSE/Plugins/NTRFrameworkPacks/demo.letters/manifest.json"])
