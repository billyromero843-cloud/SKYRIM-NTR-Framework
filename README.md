# Skyrim NTR Framework

**0.5.0 · Release · Steam SE 1.5.97 / AE 1.6.640 / AE 1.6.1170 · Content API 0.5.0**

[中文](#中文) · [English](#english) · [构建 / Build](#build) · [作者手册 / Author handbook](docs/author/README.md) · [MIT](LICENSE)

| 入口 | Start here |
| --- | --- |
| [FOMOD 0.5.0.2 更新日志](docs/public/Changelog-0.5.0.2.md) | [FOMOD 0.5.0.2 changelog](docs/public/Changelog-0.5.0.2.md) |
| [可选 AI 助手与 MCP · 编辑器预览版](docs/author/AI-Assistant.md) | [Optional AI assistant and MCP · Editor preview](docs/author/AI-Assistant.md#english) |
| [发布介绍](docs/public/Announcement.zh-CN.md) · [安装、升级、卸载及已知问题](docs/public/README.md#中文) | [Release notes](docs/public/Announcement.en-US.md) · [Install, update, remove and troubleshoot](docs/public/README.md#english) |
| [图文教程：从零做任务](Editor-Tutorial/README.md) · [进阶：双场景与中断恢复](Editor-Tutorial/Advanced.md) | [Illustrated editor tutorial](Editor-Tutorial/README.en.md) · [Two scenes and interrupted progress](Editor-Tutorial/Advanced.en.md) |
| [开发工具和内容包目录](docs/author/Pack-Layout.md#中文) · [游戏动作](docs/author/Scenes-0.5.md) | [Developer tools and pack layout](docs/author/Pack-Layout.md#english) · [Scene actions](docs/author/Scenes-0.5.md) |

**安装前请备份配套的 `.ess` 和 `.skse`，使用独立测试档。** Back up the matching `.ess` and `.skse` files and use a separate save.

[报告问题 / Bug](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new?template=bug.yml) · [功能建议 / Feature](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new?template=feature.yml) · [试玩与创作感受 / Playtest and editor feedback](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new?template=feedback.yml)

## 中文

NTR Framework 是《上古卷轴 V：天际》特别版的 NPC 关系模拟与分支剧情框架。与同伴分别后，后台会根据人物性格、需求、地点和过往选择安排事件。重逢时，你可以询问行程、追查线索、赴约或介入会面。人物实际经历的事、她相信的事和玩家掌握的证据可以各不相同。

框架负责保存关系与剧情进度、调度事件、安排 NPC 进离场和回收临时角色。同一时间只播放一个前台场景。作者用 UTF-8 JSON 定义人物条件、对白、选择、预约、延迟后果和结局，普通剧情无需编写 DLL 或 Papyrus。

### 安装与第一次互动

**本仓库提供源码。** GitHub 的 **Download ZIP** 不能直接装进 MO2。从源码安装请先完成下方的[构建与打包](#build)，再使用 `release/` 下生成的框架压缩包。

1. 按 Steam 版 `SkyrimSE.exe` 选择 SKSE：**1.5.97 → 2.0.20，1.6.640 → 2.2.3，1.6.1170 → 2.2.6**。安装匹配的 Address Library（1.5 用 SE，1.6 用 AE）和 **Magelight UI 1.7.1+（兼容 API v4）**。三个版本共用同一 DLL。SexLab 可选，默认关闭。
2. 在独立 MO2 配置中安装 `NTRFramework-FOMOD-0.5.0.2.zip` 并启用 `NTRFramework.esp`。新档默认 ESPFE；用过普通 ESP 的存档选择普通 ESP，勿中途切换。确保只有一个版本的框架 DLL 生效。升级前备份同名的 `.ess` 和 `.skse` 文件，首次测试另存新档。
3. 通过 MO2 启动 SKSE，读档后按 **F8 → 常规 → 启用框架**。在 **内容包** 中开启随框架提供的《同行之后》(`ntr.relationships`)。新内容包默认关闭，设置随存档保存。
4. 靠近符合条件的成年女性随从，例如白漫城醉猎户的简拉萨。必要时在 **关系模拟 → 手动登记** 中登记。待当前场景结束，选择 **主动交互 → 询问接下来的行程**，然后关闭 F8，让场景开始。
5. 回到 **剧情档案** 查看已知线索、选择与结局。没有可用操作时，先检查内容包开关、人物资格和距离，再看 **运行总览** 是否有未结束的场景。

### 体验一个完整短篇

**第一次测试推荐《渡口的口信》**：在安装器中自选该任务或安装全部示例，启用 `learn.ferry`，关一次 F8 后进入 **任务 · 渡口的口信 → 听取口信**。在空地等信使说完话，回任务页借船或留船。借船后等一个模拟小时再看日志。无需随从、《同行之后》或 SexLab。

《[旅店夜话](docs/author/Inn-Night.md)》提供信任、追问、调查和延迟结局。在示例合集中启用《旅店夜话》，靠近合适的随从，从 **F8 → 主动交互 → 旅店夜话：陌生的气味** 开始。[任务源码](packs/ntr.inn.night/) · [批量诊断](docs/author/Testing.md)

《[白漫城的来信](docs/author/Letters.md)》是独立的双语示例，无需 SexLab。新建一个 MO2 模组，将整个 [`demo.letters`](stories/demo.letters/) 目录复制到下面的位置，重启游戏并在 F8 中启用该包：

```text
MyMod/
└── SKSE/Plugins/NTRFrameworkPacks/
    └── demo.letters/
        ├── manifest.json
        ├── events.json
        └── … 其余场景和语言文件
```

靠近简拉萨，选择 **主动交互 → 读一封寄错的信**。在档案中确认蜡封证据后，再向她出示蜡封。选择前另存一档：信任路线至少等待 **1 个模拟小时**，追问路线至少等待 **48 个模拟小时**。回到她身边，通过主动交互读完对应结局。

### 制作内容包

双击[离线任务编辑器](tools/quest-editor/index.html)，修改《渡口的暗号》或导入[北塔的两盏灯](stories/demo.beacon/manifest.json)，可直接导出 MO2 ZIP。新任务使用 `schemaVersion: 2` 和 `frameworkApi: "^0.5.0"`。参见 [0.5 任务指南](docs/author/API-0.5.md)。

导入[门边的访客](tools/quest-editor/meeting.quest.json)，在「游戏动作」中编辑 NPC 寻路、等待到达、对白和可选 SexLab 场景。保存项目 JSON 供后续编辑，导出 MO2 ZIP 安装。

**绑定人物和移动 NPC**：用 0.5.0 框架和编辑器导入[旧桥的守望者](tools/quest-editor/resident.quest.json)。在临时或永久 NPC 的生成步骤中选「绑定人物」，再用「移动 NPC」在同区移动该人物。永久人物可以跨场景复用。重置剧情会请求移除本包生成的永久人物。卸载前请先在测试档中完成移除。

**看懂分支**：导入[岔路口](tools/quest-editor/crossroads.quest.json)，点「游戏动作 → 分支流程图」，从 `route` 跟到 `describe`。再试[战斗](tools/quest-editor/drill.quest.json)、[物品与 AI](tools/quest-editor/payday.quest.json)和[双人寻路](tools/quest-editor/rally.quest.json)。已有工程请保留 `.quest.json`，多文件运行清单不能直接导回编辑器。

传统场景图从[首次对话](docs/author/01-QuickStart.md)开始。复制 [`demo.hello`](docs/author/samples/demo.hello/) 并在所有 JSON 内统一替换包 ID，保留冒号后的局部名称。原有 0.4 包仍可加载。

用下方的 [packcheck 命令](#checks)检查装有多个包的**父目录**。验证通过后，以 `SKSE/` 为模组根目录下的第一层安装，重启游戏并启用新包。

[十二章作者教程](docs/author/README.md) · [API 0.4](docs/author/API-0.4.md) · [字段速查](docs/author/API-Reference.md) · [六个可运行示例](docs/author/samples/)

### 日志与实机验收

默认不写框架日志。开启 **F8 → 常规 → 调试模式** 后，可在 **运行日志** 选择错误、标准、详细或深度追踪。完整验收请至少选择「标准」，在 **开发者测试** 中选好附近目标，运行一键验收并关闭 F8。日志位于游戏根目录 `NTRFramework.jsonl`，可能包含剧情信息。

上次通过 22 项实机检查的版本是 **0.4.0-alpha10**。该轮未覆盖实际 SKSE 存读档配对、自然事件的完整结算和跨区离场。详见[历史验收记录](docs/09-diagnostics.md)。反馈时请写明本次版本、任务 ID、复现步骤和实际结果，删除日志中的个人路径。

## English

NTR Framework adds persistent NPC relationships and branching stories to Skyrim Special Edition. While you are away, a companion's personality, needs, location and past choices shape what happens. When you return, you can ask about plans, follow a lead, attend a meeting or intervene. A story can distinguish what happened, what a character believes and what the player can prove.

The framework saves relationships and story progress, schedules events, directs arrivals and departures, and cleans up temporary actors. One foreground scene runs at a time. Authors write ordinary story packs in UTF-8 JSON, including eligibility rules, dialogue, choices, appointments, delayed consequences and endings. No DLL or Papyrus coding is required to write a story.

### Installation and first interaction

**This is a source repository.** GitHub's **Download ZIP** contains the source tree. To install from source, follow the [build instructions](#build) and use the framework archive generated under `release/` in Mod Organizer 2 (MO2).

1. Match SKSE to your Steam `SkyrimSE.exe`: **1.5.97 → 2.0.20, 1.6.640 → 2.2.3, 1.6.1170 → 2.2.6**. All three use the same plugin DLL. Install Address Library (SE for 1.5, AE for 1.6) and **Magelight UI 1.7.1+ with API v4**. The optional SexLab adapter is off by default.
2. Install `NTRFramework-FOMOD-0.5.0.2.zip` in a separate MO2 profile. Choose ESPFE for a new game. Keep a regular ESP save on the regular ESP option throughout that playthrough. Enable `NTRFramework.esp` and keep only one DLL active. Back up the matching `.ess` and `.skse` files before upgrading and use a new save slot for testing.
3. Launch SKSE through MO2, load a save and open **F8 → General → Enable framework**. Under **Content packs**, enable the bundled **After the Journey** (`ntr.relationships`). New packs start disabled. Settings are saved per playthrough.
4. Approach an eligible adult female follower, such as Jenassa at the Drunken Huntsman in Whiterun. Use **Relationships → Registration** if needed. Finish any active scene, choose **Interact → Ask about upcoming plans**, then close F8 to start the scene.
5. Open the **Story journal** to review known clues, decisions and endings. If no action appears, check that the pack is enabled and the character is eligible and nearby. Look in **Overview** for a scene still in progress.

### Play a complete short story

**First test: A Message from the Ferry.** Select this quest or all ten examples in the installer. Enable `learn.ferry`, close F8 once, then open **Quest · A Message from the Ferry → Hear the message** on open ground. Close F8 for the messenger, then go back to choose whether to lend your boat. Check the journal one simulated hour later. No follower, After the Journey or SexLab is needed.

[Inn Night](docs/author/Inn-Night.md) includes trust, confrontation, investigation and delayed endings. Enable Inn Night from the example collection and approach an eligible follower. Choose **F8 → Interactions → Inn Night: An unfamiliar scent**. [Source](packs/ntr.inn.night/) · [Batch diagnostics](docs/author/Testing.md)

[Letters from Whiterun](docs/author/Letters.md) is a standalone bilingual example with no SexLab dependency. Create a separate MO2 mod and copy the entire [`demo.letters`](stories/demo.letters/) folder into `MyMod/SKSE/Plugins/NTRFrameworkPacks/`. Check that `demo.letters/manifest.json` is directly inside the pack folder. Restart the game and enable the pack in F8.

Approach Jenassa and choose **Interact → Read a misdirected letter**. Check the journal for the wax seal, then show it to her. Save before choosing a branch. Trust her and return after at least **1 simulated hour**, or press her and return after **48 simulated hours**. Open **Interact** again to reach the corresponding ending.

### Write a content pack

Open the downloaded [offline quest editor](tools/quest-editor/index.html). Edit *The Signal* or import [Two Lights at North Tower](stories/demo.beacon/manifest.json) and export an MO2 ZIP. Use `schemaVersion: 2` and `frameworkApi: "^0.5.0"` for new quests. See the [0.5 guide](docs/author/API-0.5.md).

Import [The Visitor at the Door](tools/quest-editor/meeting.quest.json) and open **Game actions** for NPC travel, arrival checks, dialogue and optional SexLab scenes. Save the project JSON for editing and export the MO2 ZIP to install.

**Bind role and Move NPC**: use the 0.5.0 framework and editor with [Keeper of the Old Bridge](tools/quest-editor/resident.quest.json). Bind a role in either spawn step and use **Move NPC** within the cell. Persistent actors can return in later scenes. Restarting the story requests removal of its persistent actors. Confirm cleanup on a separate save before uninstalling.

**Explore branches**: import [Crossroads](tools/quest-editor/crossroads.quest.json), open **Game actions → Flowchart** and trace `route` into `describe`. Then try [combat](tools/quest-editor/drill.quest.json), [inventory and AI](tools/quest-editor/payday.quest.json) or [parallel travel](tools/quest-editor/rally.quest.json). Keep the editable `.quest.json` project. The editor cannot reopen compiled multi-file manifests.

For traditional scenes, follow [Your first conversation](docs/author/01-QuickStart.md). Copy [`demo.hello`](docs/author/samples/demo.hello/), then replace its pack ID throughout the JSON files, preserving the local names after each colon. Existing 0.4 packs still load.

Run [packcheck](#checks) against the **parent directory** containing the pack folders. Install the validated mod with `SKSE/` at its root, restart Skyrim and enable the new pack.

[12-chapter handbook](docs/author/README.md) · [API 0.4](docs/author/API-0.4.md) · [Field reference](docs/author/API-Reference.md) · [Six working examples](docs/author/samples/)

### Logs and in-game verification

Framework logging is off by default. Enable **F8 → General → Debug mode**, then choose Errors, Standard, Detail or Trace under **Runtime logs**. For a full report, select Standard or higher, pick a nearby target in **Developer tests**, start verification and close F8. The game writes `NTRFramework.jsonl` to its root folder. Logs can contain spoilers.

The last live run to pass all 22 checks was **0.4.0-alpha10**. That run did not establish a matching SKSE save/load pair, a natural event through settlement or a cross-cell departure. See [historical verification results](docs/09-diagnostics.md). Include the version, pack ID, steps and actual result in reports. Redact personal paths from log excerpts.

## Build

**从源码构建 / Build from source** · Windows x64

在仓库根目录打开 Visual Studio 的 x64 开发者 PowerShell。需要支持 C++23 的 MSVC、Windows SDK、CMake 3.25+、Ninja、Git 和 rustup。首次配置需要联网获取 [CMake 固定的依赖](native/CMakeLists.txt) 和 Rust 依赖。

Open an x64 Visual Studio Developer PowerShell at the repository root. Install MSVC with C++23 support, the Windows SDK, CMake 3.25+, Ninja, Git and rustup. The first build downloads the [pinned CMake dependencies](native/CMakeLists.txt) and Rust crates.

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
cmake -S native -B target/native-msvc -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build target/native-msvc --target NTRFramework --parallel 8
```

将以下示例路径替换为本机路径。`-Sources` 指向含 `TESV_Papyrus_Flags.flg` 的目录；脚本也搜索其 `Source` 子目录和 `-Extra`。准备游戏、SKSE、SexLab 和相关依赖的 `.psc` 源文件。SexLab 在游戏中可选，但编译随附的适配脚本需要其源码。

Replace the example paths below. `-Sources` must contain `TESV_Papyrus_Flags.flg`. The compiler also searches its `Source` subfolder and `-Extra`. Supply the base game, SKSE, SexLab and dependency `.psc` files. SexLab is optional at runtime, but compiling the bundled adapter requires its script sources.

```powershell
.\native\build-papyrus.ps1 -Compiler 'C:\Tools\PapyrusCompiler.exe' `
    -Sources 'C:\Papyrus\Scripts' -Extra 'C:\Papyrus\ExtraSources'
.\native\package.ps1
```

输出为 `release/NTRFramework-0.5.0.zip`。若同名文件或目录已存在，使用 `.\native\package.ps1 -Name NTRFramework-local` 指定新名称。仓库中的 `NTRFramework.esp` 定义旅行任务及别名，是打包输入。DLL、PEX 和安装压缩包在本地生成。

The output is `release/NTRFramework-0.5.0.zip`. If that file or directory already exists, use `.\native\package.ps1 -Name NTRFramework-local` with an unused name. The tracked `NTRFramework.esp` defines the travel quest and aliases required for packaging. DLLs, PEX scripts and installation archives are generated locally.

## Checks

**验证内容包 / Validate packs** · 在仓库根目录执行，无需启动游戏。Run from the repository root without launching Skyrim.

```powershell
cargo +stable-x86_64-pc-windows-msvc run --locked --target x86_64-pc-windows-msvc -p framework-core --example packcheck -- docs/author/samples --json
```

将 `docs/author/samples` 换成 `stories`、`packs` 或自己的内容包父目录。安装 Node.js、缓存 Cargo 依赖后运行 `.\native\author-kit.ps1`，生成作者工具包、十个单独示例和已校验的 `release/NTRFramework-Quests-0.5.0.zip`。中英文图文教程及练习工程单独保存在 `Editor-Tutorial/`。

Replace `docs/author/samples` with `stories`, `packs` or your own parent directory. With Node.js installed and Cargo dependencies cached, `.\native\author-kit.ps1` builds the author kit, ten individual examples and the validated `release/NTRFramework-Quests-0.5.0.zip`. The illustrated English and Chinese tutorials and projects live separately under `Editor-Tutorial/`.

**MO2 FOMOD · Python 3.9+**：先按默认名称构建框架、作者包和任务合集，再执行以下命令。根目录 ESP 已标 ESL；安装器提供同名的旧版普通 ESP。发布整合包前请检查许可、构建路径及个人信息。
Build all three archives with their default names first. The tracked plugin is ESL-flagged. The installer also offers the original regular ESP. Check licenses, build paths and private metadata before distributing the combined ZIP.

```powershell
python native/fomod.py
python native/tests/fomod.py release/NTRFramework-FOMOD-0.5.0.2.zip
```

**离线回归 / Offline regression** · `.\Test-Framework.cmd --ci`

回归脚本还需要 Python 3、Node.js、Rust GNU 工具链、rustfmt、Clippy、MinGW-w64 `g++` 和已缓存的 Cargo 依赖。[GNU 配置](.cargo/config.toml)默认使用 `D:\MSYS64\ucrt64\bin`，请按本机路径调整。缺少本地发行目录或 Save39 回放数据时，对应测试显示 `SKIP`。

The regression script also needs Python 3, Node.js, the Rust GNU toolchain, rustfmt, Clippy, MinGW-w64 `g++` and cached Cargo dependencies. Adjust the [GNU tool paths](.cargo/config.toml) if your installation differs from `D:\MSYS64\ucrt64\bin`. Checks requiring a local package or the private Save39 replay fixture report `SKIP` when absent.

## 源码导航 / Source map

| 路径 / Path | 用途 / Purpose |
| --- | --- |
| [`crates/framework-api`](crates/framework-api/) | 内容包数据类型、场景动作 / Pack types and scene actions |
| [`crates/framework-core`](crates/framework-core/) | 关系模拟、事件调度、存档、内容加载 / Simulation, scheduling, persistence and loading |
| [`crates/framework-skyrim`](crates/framework-skyrim/) | 早期 Rust 宿主与 ABI / Earlier Rust host and ABI |
| [`native`](native/) · [`native/papyrus`](native/papyrus/) | 当前 SKSE 原生桥、寻路、可选适配 / Current SKSE bridge, travel and optional integration |
| [`Magelight/NTRFramework`](Magelight/NTRFramework/) · [`resources`](resources/) | F8 界面、字幕与语言表 / F8 menu, subtitles and localization |
| [`packs`](packs/) · [`stories`](stories/) | 随附内容与独立短篇 / Bundled content and standalone stories |
| [`tests`](tests/) · [`diagnostics`](diagnostics/) | 界面测试、日志监控与验收报告工具 / UI tests, log monitor and reporting tools |
| [`docs`](docs/README.md) · [`docs/author`](docs/author/README.md) | 设计资料与双语创作教程 / Design notes and bilingual author guides |

## License

[MIT](LICENSE) · 第三方依赖遵循各自的许可证。Third-party dependencies retain their own licenses.
