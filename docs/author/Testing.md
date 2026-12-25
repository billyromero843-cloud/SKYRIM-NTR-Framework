# 测试与诊断 / Testing and diagnostics

双击作者工具包中的 `Check-Packs.cmd` 验证内置示例；把包含多个包文件夹的父目录拖到脚本上验证自己的包。命令行 `packcheck.exe <目录> --json` 输出包版本和加载错误。退出码 0 表示全部加载，1 表示出错或目录为空，2 表示缺少参数。工具不启动游戏。

Double-click `Check-Packs.cmd` in the author kit for the examples, or drop the parent directory of your pack folders onto it. `packcheck.exe <directory> --json` reports package versions and loader errors. Exit codes: 0 success, 1 invalid or empty input, 2 missing directory argument. This does not launch Skyrim.

从 0.4.0-alpha10 起，**F8 → 常规 → 调试模式** 默认关闭，不写框架日志。开启后可使用开发者测试，并在「运行日志」选择错误、标准、详细或深度追踪。完整验收日志需要标准或更高等级。触发诊断还需在「关系模拟」开启「显示模拟判定」。

Since 0.4.0-alpha10, **F8 → General → Debug mode** defaults to off. Enable it to write framework logs and access Developer tests. Under Runtime logs choose Errors, Standard, Detail or Trace. Full verification logs require Standard or higher. For trigger checks, also enable simulation diagnostics under Relationship simulation.

源码根目录的 `Test-Framework.cmd --ci` 执行离线回归，需已缓存 Rust 依赖、Node、Git、MinGW g++（脚本使用 `D:\MSYS64\ucrt64\bin` 或 PATH）。有回放数据时才运行 Save39。游戏内使用 F8 开发者测试，先备份存档。诊断页含剧透。

Run `Test-Framework.cmd --ci` from the source checkout with cached Rust dependencies, Node, Git and MinGW g++ on PATH. Save39 replay requires the local fixture. Back up your save before running F8 developer verification. Diagnostics contain spoilers.

脚本自动检查本地对应版本的发行目录，缺少发行目录或回放数据时显示 `SKIP`。双击运行会在结果页暂停。`PASS` 仅表示已执行的离线项目通过。F8 完整验收未选择目标时，预期为 `PARTIAL`：通过 15 项、跳过现场阶段。 / The script detects the matching local release directory. Missing package or replay fixtures are marked `SKIP`. Double-clicking pauses on the result. `PASS` covers the offline checks run. Without a target, full F8 verification should report `PARTIAL`: 15 passes and one skipped live stage.

`diagnostics/watch.cmd` 按启动写入 `health-N.json`。首次加载外部旧档单独计数。同次启动须有匹配的存读档及自然事件生成和结算，才有通过依据。保留最近 256 个快照和最近 2048 个结算编号。资源统计需详细日志，未闭合引用可能仍在使用。体积仅计框架数据。

`diagnostics/watch.cmd` writes `health-N.json` per launch. The first external load is reported separately. A pass requires a matching save/load and a naturally generated and settled event in the same launch. Retention: 256 snapshots and 2,048 recent settlement IDs. Resource counts require verbose logging. An unclosed reference may still be active. Byte counts cover framework payloads only.
