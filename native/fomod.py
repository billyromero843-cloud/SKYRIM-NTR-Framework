"""Build a bilingual MO2 installer from the three named release archives (Python 3.9+)."""
import argparse
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import xml.etree.ElementTree as ET
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
VERSION = (ROOT / "native/version.h").read_text().split('"')[1]
INSTALLER = VERSION + ".2"  # Packaging revision only. Runtime and content API stay at 0.5.0.
ESP = "NTRFramework.esp"
PACKS = "SKSE/Plugins/NTRFrameworkPacks/"
IDS = ("learn.ferry", "ntr.inn.night", "demo.letters", "demo.beacon", "demo.crossroads",
       "demo.meeting", "demo.resident", "demo.drill", "demo.payday", "demo.rally")
LEGACY_SHA = "de9dd276e358ef5f349bbdd163d96f61dc0157d5ae00551c58613e38387304bc"
SUB = ET.SubElement


def xml(root):
    ET.indent(root)
    return ET.tostring(root, encoding="utf-8", xml_declaration=True)


def page(steps, name, title, multiple=False, custom=False):
    step = SUB(steps, "installStep", name=name)
    if custom:
        SUB(SUB(step, "visible", operator="And"), "flagDependency", flag="examples", value="custom")
    groups = SUB(step, "optionalFileGroups", order="Explicit")
    group = SUB(groups, "group", name=title, type="SelectAny" if multiple else "SelectExactlyOne")
    return SUB(group, "plugins", order="Explicit")


def option(group, name, text, folders=(), *, default=False, mode=None, image=None):
    plugin = SUB(group, "plugin", name=name)
    SUB(plugin, "description").text = text
    if image:
        SUB(plugin, "image", path="fomod\\images\\" + image)
    if folders:
        files = SUB(plugin, "files")
        for src, dest in folders:
            SUB(files, "folder", source=src.replace("/", "\\"), destination=dest.replace("/", "\\"))
    if mode:
        SUB(SUB(plugin, "conditionFlags"), "flag", name="examples").text = mode
    SUB(SUB(plugin, "typeDescriptor"), "type", name="Recommended" if default else "Optional")


def config(intro, images):
    info = ET.Element("fomod")
    SUB(info, "Name").text = "NTR Framework"
    SUB(info, "Author").text = "billyromero843-cloud"
    SUB(info, "Version").text = INSTALLER
    SUB(info, "Website").text = "https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework"
    SUB(info, "Description").text = "Relationship stories and visual quest editor / 人物关系剧情与可视化任务编辑器"
    cfg = ET.Element("config", {
        "xmlns:xsi": "http://www.w3.org/2001/XMLSchema-instance",
        "xsi:noNamespaceSchemaLocation": "http://qconsulting.ca/fo3/ModConfig5.0.xsd"})
    SUB(cfg, "moduleName").text = "NTR Framework " + INSTALLER
    if images:
        SUB(cfg, "moduleImage", path="fomod\\images\\Banner.jpg", showFade="false", height="90")
    SUB(SUB(cfg, "requiredInstallFiles"), "folder", source="Core", destination="")
    steps = SUB(cfg, "installSteps", order="Explicit")
    base = page(steps, "Framework / 框架本体", "Keep the same type on a save / 续档请保持原插件类型")
    requirements = (
        "\n\nSteam SE 1.5.97 / AE 1.6.640 / 1.6.1170\n"
        "SKSE64 2.0.20 / 2.2.3 / 2.2.6 · Address Library SE / AE · Magelight UI 1.7.1+ (API v4) · VC++ x64 v14\n"
        "SexLab: optional, off by default / 可选，默认关闭。"
        "\n\nEnable NTRFramework.esp → SKSE → F8 → General → Enable framework → Content packs."
        "\n启用 NTRFramework.esp → SKSE 启动 → F8 → 常规 → 启用框架 → 内容包。")
    option(base, "ESPFE · New game / 新档",
           "Light plugin. Saves one regular slot. Back up both .ess and .skse. Keep a regular ESP save on the other option.\n"
           "轻量插件，节省一个常规槽位。备份配套的 .ess 和 .skse。用过普通 ESP 的存档请选择下一项。"
           "\n\nAfter the Journey: ask a follower about a visitor, look for evidence and see how your choices change their next meeting.\n"
           "内含《同行之后》：向随从打听访客的行程，寻找线索，亲眼见证会面。你上次的选择会影响下一次重逢。"
           + requirements, [("ESPFE", "")], default=True, image=images.get("decision"))
    option(base, "ESP · Existing regular ESP save / 普通 ESP 旧档",
           "Original regular plugin. Uses one full slot. Same features and quests. Do not switch types mid-save. "
           "Finish active scenes, back up .ess and .skse, then disable older copies and patches.\n"
           "保留原来的普通插件，占用一个常规槽位，功能和任务相同。续档不要切换类型。先结束场景、备份存档对，再停用旧框架和补丁。"
           + requirements, [("Legacy", "")], image=images.get("decision"))

    mode = page(steps, "Examples / 示例任务", "Choose a set / 选择安装范围")
    option(mode, "Core only / 仅框架与《同行之后》",
           "Play After the Journey or install community quests separately. No extra examples. You can still select author tools later.\n"
           "保留框架内置剧情，也可另装第三方任务。跳过十个示例，之后仍可选择编辑器和教程。",
           default=True, mode="none", image=images.get("packs"))
    option(mode, "All 10 quests / 安装全部十个示例",
           "Enable quests individually in F8 → Content packs. Disable duplicate standalone copies first. "
           "Start with A Message from the Ferry. Combat and rewards affect your save.\n"
           "请先停用重复的单包。安装后在 F8 → 内容包中逐个启用，不增加插件。建议先玩《渡口的口信》。战斗和奖励会改变存档。"
           "\n\n" + intro, [("Quests", PACKS.rstrip("/"))], mode="all", image=images.get("packs"))
    option(mode, "Choose individually / 自选任务",
           "On the next page, select any combination. Point to a title for its story, starting conditions and risks. "
           "Enable installed quests under F8 → Content packs.\n"
           "下一页可多选。指向任务名查看剧情、启动条件和注意事项。先停用重复单包，装好后到 F8 → 内容包逐个开启。",
           mode="custom", image=images.get("packs"))
    quests = page(steps, "Quest selection / 自选任务", "Select any / 可多选", multiple=True, custom=True)
    lines = [s.strip().split(" · ", 1) for s in intro.splitlines() if s.strip()]
    if len(lines) != 2 * len(IDS):
        raise ValueError("Expected English and Chinese notes for each example")
    for i, key in enumerate(IDS):
        (en, a), (zh, b) = lines[i], lines[i + len(IDS)]
        option(quests, f"{i+1:02}  {en} / {zh}", f"{a}\n\n{b}\n\nF8 → Content packs / 内容包 · {key}",
               [("Quests/" + key, PACKS + key)])

    tools = page(steps, "For authors / 创作工具", "Optional · MO2 → Open in Explorer / 可选 · 右键模组打开目录", multiple=True)
    option(tools, "Visual Quest Editor + AI preview / 可视化编辑器与 AI 助手预览版",
           "NTR-Extras/Author-Kit/quest-editor/\n\n"
           "Open index.html for offline editing, six projects and MO2 ZIP export. "
           "Optional: run Start-AI.cmd with Node.js 22+ to draft, revise or translate quests with your model. "
           "Review changes before applying. See ../AI-Assistant.md for model setup and MCP.\n\n"
           "双击 index.html 离线编辑，附六份工程和校验器，可导出 MO2 ZIP。"
           "可选：用 Node.js 22+ 运行 Start-AI.cmd，连接自己的模型，生成、修改或翻译剧情，确认预览后应用。"
           "模型与 MCP 配置见上级目录 AI-Assistant.md。请将自己的工程保存在模组目录外。",
           [("Extras/Author-Kit", "NTR-Extras/Author-Kit")], image=images.get("branch"))
    option(tools, "Illustrated tutorial / 图文教程与练习工程",
           "NTR-Extras/Editor-Tutorial/README.en.md · README.md\n\n"
           "Build a branching ferry quest, then link two scenes and recover after an interruption. "
           "Includes five projects and eight screenshots. Select the editor too if you want to follow along.\n\n"
           "从信使登场到借船、留船两种结局，再进阶学习场景衔接与中断恢复。含五份工程和八张中英文截图。"
           "中文从 README.md 开始，想动手练习请同时勾选编辑器。",
           [("Extras/Editor-Tutorial", "NTR-Extras/Editor-Tutorial")], image=images.get("rules"))
    return {"fomod/info.xml": xml(info), "fomod/ModuleConfig.xml": xml(cfg)}


def read_zip(path):
    result = {}
    seen = set()
    with ZipFile(path) as z:
        for entry in z.infolist():
            if entry.is_dir():
                continue
            name = entry.filename.replace("\\", "/")
            if (name.startswith("/") or ":" in name or ".." in name.split("/") or
                    str(PurePosixPath(name)) != name or name.lower() in seen):
                raise ValueError(name)
            seen.add(name.lower())
            result[name] = z.read(entry)
    return result


def anonymize_pex(data):
    # PEX header: source name, compiler user, machine (big-endian length prefixes).
    if data[:4] != bytes.fromhex("FA57C0DE"):
        raise ValueError("Unexpected PEX format")
    pos = 16
    for field in range(3):
        size = int.from_bytes(data[pos:pos+2], "big")
        pos += 2
        if field:
            data = data[:pos] + b"NTRFramework"[:size].ljust(size, b"_") + data[pos+size:]
        pos += size
    return data


def build(public, output, artwork):
    def archive(folder, suffix):
        return read_zip((public / folder if public else ROOT / "release") / f"NTRFramework{suffix}-{VERSION}.zip")

    core = archive("01-Framework", "")
    quests = archive("02-Quests", "-Quests")
    kit = archive("03-Authors", "-Authors")
    light = (ROOT / ESP).read_bytes()
    legacy = light[:8] + bytes(4) + light[12:]
    if (light[8:12] != b"\x00\x02\x00\x00" or sha256(legacy).hexdigest() != LEGACY_SHA
            or core.pop(ESP) not in (light, legacy)):
        raise ValueError("Travel plugin changed; audit before issuing the compatibility option")
    files = {"ESPFE/" + ESP: light, "Legacy/" + ESP: legacy}
    for name, data in core.items():
        if name.startswith(PACKS) and not name.startswith(PACKS + "ntr.relationships/"):
            raise ValueError(name)
        files["Core/" + name] = anonymize_pex(data) if name.endswith(".pex") else data
    intro = quests.pop("introduce.txt").decode("utf-8-sig").replace("\r\n", "\n").strip()
    for key in IDS:
        if json.loads(quests[PACKS + key + "/manifest.json"])["id"] != key:
            raise ValueError(key)
    for name, data in quests.items():
        if not name.startswith(PACKS) or name[len(PACKS):].split("/")[0] not in IDS:
            raise ValueError(name)
        files["Quests/" + name[len(PACKS):]] = data
    # The staged 0.5.0 kit supplies the verified checker and examples. Refresh only editor sources and guides.
    for name in ("Pack-Layout.md", "AI-Assistant.md", "README.md"):
        kit[name] = (ROOT / "docs/author" / name).read_bytes()
    for name in ("index.html", "editor.js", "actions.js", "model.js", "assistant.js", "ai-panel.css",
                 "ai-panel.js", "provider.js", "mcp.cjs", "bridge.cjs", "Start-AI.cmd"):
        data = (ROOT / "tools/quest-editor" / name).read_bytes()
        if name.endswith(".cmd"):
            data = data.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n")
        kit["quest-editor/" + name] = data
    files.update({"Extras/Author-Kit/" + n: b for n, b in kit.items()})
    tutorial = ROOT / "Editor-Tutorial"
    # Use the public two-scene exercise here; the standalone walkthrough references a separate pack.
    for lang in ("", ".en"):
        name = f"Advanced{lang}.md"
        files["Extras/Editor-Tutorial/" + name] = (ROOT / "docs/public/fomod" / name).read_bytes()
    for pattern in ("README*.md", "images/*.png", "images/en/*.png", "projects/*.quest.json"):
        for p in tutorial.glob(pattern):
            files["Extras/Editor-Tutorial/" + p.relative_to(tutorial).as_posix()] = p.read_bytes()
    images = {}
    if artwork:
        files["fomod/images/Banner.jpg"] = (artwork / "Nexus/en-US/Banner.jpg").read_bytes()
        images = dict(decision="02-Decision.png", packs="03-Packs.png", branch="04-Branch.png", rules="07-Rules.png")
        for name in images.values():
            files["fomod/images/" + name] = (artwork / "Gallery/en-US" / name).read_bytes()
    files.update(config(intro, images))
    for key in ("Core/SKSE/Plugins/NTRFramework.dll", "Core/" + PACKS + "ntr.relationships/manifest.json",
                "Extras/Author-Kit/packcheck.exe", "Extras/Author-Kit/quest-editor/index.html",
                "Extras/Editor-Tutorial/README.md", "Extras/Editor-Tutorial/README.en.md"):
        if not files.get(key):
            raise ValueError(key)
    output.parent.mkdir(parents=True, exist_ok=True)
    with ZipFile(output, "x") as z:
        for name, data in sorted(files.items()):
            z.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED, compresslevel=9)
    print(output, len(files), sha256(output.read_bytes()).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--public", type=Path, help="Use the three staged Public-* subfolders")
    parser.add_argument("--artwork", type=Path, help="Optional Publishing-* directory for previews")
    parser.add_argument("--output", type=Path, default=ROOT / f"release/NTRFramework-FOMOD-{INSTALLER}.zip")
    args = parser.parse_args()
    build(args.public, args.output, args.artwork)
