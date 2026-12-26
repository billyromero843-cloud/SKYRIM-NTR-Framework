"""Run in an x64 MSVC developer shell, with Skyrim closed. Never run in the game directory."""
from pathlib import Path
import os
import struct
import subprocess
import sys
import tempfile

source = Path(__file__).with_suffix(".cpp").resolve()
dll = Path(sys.argv[1]).resolve(strict=True)
env = os.environ.copy()
env.pop("SKSE_RUNTIME", None)
if b"skyrimse.exe" in subprocess.check_output(["tasklist", "/fo", "csv", "/nh"]).lower():
    sys.exit("Close SkyrimSE before testing: CommonLib uses shared address mappings.")
with tempfile.TemporaryDirectory(prefix="ntr-host-") as scratch:
    root = Path(scratch)
    def run(*args):
        subprocess.run(args, cwd=root, env=env, check=True, timeout=45)

    run("cl", "/nologo", "/std:c++20", "/EHsc", "/c", str(source))
    for minor, patch, skse in [(5, 97, 0x02000140), (6, 640, 0x02020030), (6, 1170, 0x02020060)]:
        version = (1, minor, patch, 0)
        dotted = ".".join(map(str, version))
        resource = f"""1 VERSIONINFO
FILEVERSION 1,{minor},{patch},0
PRODUCTVERSION 1,{minor},{patch},0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "ProductVersion", "{dotted}\\0"
  END
 END
END
"""
        (root / "test.rc").write_text(resource, encoding="ascii")
        run("rc", "/nologo", "test.rc")
        run("link", "/nologo", "/out:SkyrimSE.exe", "skse_host.obj", "test.res")
        # A single dummy entry exercises the runtime-specific database reader.
        # The fixture is never installed and no relocated game function is called.
        prefix, fmt = ("version", 1) if minor == 5 else ("versionlib", 2)
        path = root / "Data/SKSE/Plugins" / (prefix + "-" + dotted.replace(".", "-") + ".bin")
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(struct.pack("<8IBQQ", fmt, *version, 0, 8, 1, 0, 1, 0))
        run(str(root / "SkyrimSE.exe"), str(dll), hex(1 << 24 | minor << 16 | patch << 4), hex(skse))
        path.unlink()
