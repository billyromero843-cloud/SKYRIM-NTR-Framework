# 测试与诊断 / Testing and diagnostics

双击作者工具包中的 `Check-Packs.cmd` 验证 `samples` 和 `stories`。可把单个包目录或多个包的父目录拖到脚本上。含依赖时请传入包含所有依赖的父目录。先解压 ZIP。工具只读，不启动游戏。

Double-click `Check-Packs.cmd` in the author kit to check `samples` and `stories`. Drop a single extracted pack folder or its parent onto the script. Include sibling dependencies by passing their common parent. Checks are read-only and do not launch Skyrim.

```powershell
.\packcheck.exe .\stories\ntr.inn.night
.\packcheck.exe .\stories --json
.\Check-Packs.cmd .\stories --ci
```

普通模式按文件、行、列显示问题与修复建议。JSON 保留 `ok`、`packs`、`errors`，增加 `warnings` 和 `diagnostics`。每项包含 `file`、`line`、`column`（从 1 开始，列按 UTF-8 字节）、`pointer`（JSON Pointer，数组从 0 开始）、`severity`、`code`、`message` 和 `hint`。例如 `manifest.json:168:21 [error:outcome-type] /story/rules/ntr.inn.night:confront/outcomes/cancel` 表示该处需要修改数组，重试延迟应仅放在事件定义中。统计时使用 `diagnostics`，`errors` 还保留加载器原始报错。

Text mode lists file, line, column and fixes. JSON retains `ok`, `packs`, `errors` and adds `warnings` and `diagnostics`. Each entry includes `file`, `line`, `column` (one-based UTF-8 byte position), `pointer` (JSON Pointer with zero-based array indices), `severity`, `code`, `message` and `hint`. For example, `outcome-type` expects an array of changes; retry delays belong in the event definition. Count structured `diagnostics` separately from `errors`, which also contains raw loader messages.

退出码 / Exit codes: `0` 通过（可能有警告）/ passed, possibly with warnings; `1` 错误或空目录 / invalid or empty input; `2` 未传目录 / missing argument. 默认语言漏键为错误，其他语言缺翻译和未引用的独立图可产生警告。解析失败的 JSON 只能定位首个语法错误；其他可解析的文件仍会检查。无法解析清单时须先修复清单。依赖、动态条件或上限导致无法全面检查时，修复后再次运行。

Missing default text is an error. Missing translations and unlinked scene graphs can produce warnings. A malformed JSON file reports its first syntax error; other readable declarations are still checked. A broken manifest must be repaired first. Rerun after resolving dependency, parsing or analysis limits. Test dynamic game conditions separately.

从 0.4.0-alpha10 起，**F8 → 常规 → 调试模式** 默认关闭，不写框架日志。开启后可使用开发者测试，并在「运行日志」选择错误、标准、详细或深度追踪。完整验收日志需要标准或更高等级。触发诊断还需在「关系模拟」开启「显示模拟判定」。

Since 0.4.0-alpha10, **F8 → General → Debug mode** defaults to off. Enable it to write framework logs and access Developer tests. Under Runtime logs choose Errors, Standard, Detail or Trace. Full verification logs require Standard or higher. For trigger checks, also enable simulation diagnostics under Relationship simulation.

源码根目录的 `Test-Framework.cmd --ci` 执行离线回归，需已缓存 Rust 依赖、Node、Git、MinGW g++（脚本使用 `D:\MSYS64\ucrt64\bin` 或 PATH）。有回放数据时才运行 Save39。游戏内使用 F8 开发者测试，先备份存档。诊断页含剧透。

Run `Test-Framework.cmd --ci` from the source checkout with cached Rust dependencies, Node, Git and MinGW g++ on PATH. Save39 replay requires the local fixture. Back up your save before running F8 developer verification. Diagnostics contain spoilers.

脚本自动检查本地对应版本的发行目录，缺少发行目录或回放数据时显示 `SKIP`。双击运行会在结果页暂停。`PASS` 仅表示已执行的离线项目通过。F8 完整验收未选择目标时，预期为 `PARTIAL`：通过 15 项、跳过现场阶段。 / The script detects the matching local release directory. Missing package or replay fixtures are marked `SKIP`. Double-clicking pauses on the result. `PASS` covers the offline checks run. Without a target, full F8 verification should report `PARTIAL`: 15 passes and one skipped live stage.

`diagnostics/watch.cmd` 按启动写入 `health-N.json`。首次加载外部旧档单独计数。同次启动须有匹配的存读档及自然事件生成和结算，才有通过依据。保留最近 256 个快照和最近 2048 个结算编号。资源统计需详细日志，未闭合引用可能仍在使用。体积仅计框架数据。

`diagnostics/watch.cmd` writes `health-N.json` per launch. The first external load is reported separately. A pass requires a matching save/load and a naturally generated and settled event in the same launch. Retention: 256 snapshots and 2,048 recent settlement IDs. Resource counts require verbose logging. An unclosed reference may still be active. Byte counts cover framework payloads only.
