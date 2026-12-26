"""Resolve every option combination in this project's FOMOD without running MO2."""
from hashlib import sha256
from itertools import product
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
from zipfile import ZipFile

archive = Path(sys.argv[1])
with ZipFile(archive) as z:
    assert z.testzip() is None
    files = {n: z.read(n) for n in z.namelist()}
    assert len({n.lower() for n in files}) == len(z.namelist())
for path, data in files.items():
    assert not path.startswith(("/", "\\")) and ".." not in Path(path).parts
    assert not any(x in (path.encode() + data).lower() for x in
                   (b"demo.wives", b"ntr.harem", b"c:\\users\\", b"file:///")), path

cfg = ET.fromstring(files["fomod/ModuleConfig.xml"])
version = ET.fromstring(files["fomod/info.xml"]).findtext("Version")
assert version == "0.5.0.2" and cfg.findtext("moduleName").endswith(version)
for image in cfg.findall(".//image") + cfg.findall("moduleImage"):
    assert image.get("path").replace("\\", "/") in files


def resolve(folders):
    mapped = {}
    for f in folders:
        assert f.tag == "folder"
        prefix = f.get("source").replace("\\", "/") + "/"
        dest = f.get("destination").replace("\\", "/")
        paths = [p for p in files if p.startswith(prefix)]
        assert paths, prefix
        for src in paths:
            name = (dest + "/" if dest else "") + src[len(prefix):]
            assert name not in mapped
            mapped[name] = src
    return mapped


steps = cfg.findall("./installSteps/installStep")
groups = [s.find("./optionalFileGroups/group") for s in steps]
assert [g.get("type") for g in groups] == ["SelectExactlyOne"] * 2 + ["SelectAny"] * 2
options = [g.findall("plugins/plugin") for g in groups]
assert [len(o) for o in options] == [2, 3, 10, 2]
for group in options:
    for p in group:
        assert "/" in p.get("name") and any("\u4e00" <= ch <= "\u9fff" for ch in p.findtext("description"))
defaults = [[i for i, p in enumerate(g) if p.find("typeDescriptor/type").get("name") == "Recommended"]
            for g in options]
assert defaults == [[0], [0], [], []]
mapping = {p: resolve(p.findall("files/*")) for g in options for p in g}
core = resolve(cfg.find("requiredInstallFiles"))
assert all(s.find("visible") is None for s in (steps[0], steps[1], steps[3]))
visible = steps[2].find("visible/flagDependency")
base, modes, quests, extras = options
pack = "SKSE/Plugins/NTRFrameworkPacks/"
ids = ("learn.ferry", "ntr.inn.night", "demo.letters", "demo.beacon", "demo.crossroads",
       "demo.meeting", "demo.resident", "demo.drill", "demo.payday", "demo.rally")
expected_core = {n[5:]: n for n in files if n.startswith("Core/")}
assert core == expected_core
assert "SKSE/Plugins/NTRFramework.dll" in core and pack + "ntr.relationships/manifest.json" in core
assert {p.split("/")[3] for p in core if p.startswith(pack)} == {"ntr.relationships"}
expected_quests = [{pack + n[7:]: n for n in files if n.startswith("Quests/" + key + "/")} for key in ids]
expected_tools = [{"NTR-" + n: n for n in files if n.startswith("Extras/" + key + "/")}
                  for key in ("Author-Kit", "Editor-Tutorial")]
assert len(expected_tools[1]) == 17
kit = "NTR-Extras/Author-Kit/"
assert kit + "AI-Assistant.md" in expected_tools[0] and kit + "packcheck.exe" in expected_tools[0]
for name in ("index.html", "editor.js", "actions.js", "model.js", "assistant.js", "ai-panel.css",
             "ai-panel.js", "provider.js", "mcp.cjs", "bridge.cjs", "Start-AI.cmd"):
    assert kit + "quest-editor/" + name in expected_tools[0]
assert "Start-AI.cmd" in extras[0].findtext("description")
assert all(pack + key + "/manifest.json" in d for key, d in zip(ids, expected_quests))
esp = "NTRFramework.esp"
old = files["Legacy/" + esp]
assert sha256(old).hexdigest() == "de9dd276e358ef5f349bbdd163d96f61dc0157d5ae00551c58613e38387304bc"
assert files["ESPFE/" + esp] == old[:8] + b"\0\2\0\0" + old[12:]
count = 0
used = set()
for b, m, tools in product(range(2), range(3), range(4)):
    flag = modes[m].find("conditionFlags/flag")
    show = flag.get("name") == visible.get("flag") and flag.text == visible.get("value")
    assert show == (m == 2)
    for mask in (range(1024) if show else [0 if m == 0 else 1023]):
        actual = core.copy()
        expected = {**core, esp: ("ESPFE/", "Legacy/")[b] + esp}
        selected = [base[b], modes[m]]
        for i, q in enumerate(quests):
            if mask & (1 << i):
                expected.update(expected_quests[i])
                if show:
                    selected.append(q)
        for i, extra in enumerate(extras):
            if tools & (1 << i):
                selected.append(extra)
                expected.update(expected_tools[i])
        for p in selected:
            assert actual.keys().isdisjoint(mapping[p])
            actual.update(mapping[p])
        assert actual == expected, (b, m, tools, mask)
        used.update(actual.values())
        count += 1
assert used == {n for n in files if not n.startswith("fomod/")}
print(f"{count} combinations OK; {len(files)} archive entries; all payloads reachable")
