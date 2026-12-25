# NTR Framework 0.5.0-alpha7 · Public Alpha

[中文](#中文) · [English](#english) · [中文发布介绍](Announcement.zh-CN.md) · [Release notes](Announcement.en-US.md) · [反馈 / Feedback](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new/choose)

## 中文

**请用独立的 MO2 配置和测试档。** alpha7 已做离线回归，Skyrim 实机验收仍待完成。先保留一份安装前的同名 `.ess` 和 `.skse`，记录当时的模组版本及加载顺序。不要覆盖常用存档。

### 选文件

| 文件（版本后缀 `-0.5.0-alpha7.zip`） | 如何使用 |
| --- | --- |
| `NTRFramework` | 玩家必装。含 DLL、ESP、脚本、F8 界面和《同行之后》。 |
| `Ferry-Message` | 首次测试推荐。《渡口的口信》有两种结局，无需随从或可选适配器。 |
| `Inn-Night`、`Letters-from-Whiterun` | 独立短篇，靠近合适的人物后从「主动交互」进入。 |
| `Two-Lights`、`Crossroads` | 任务页示例：计时汇合、字条、选择、子场景。 |
| `Visitor-at-the-Door`、`Keeper-of-the-Old-Bridge` | NPC 旅行与永久人物。卸载前先送别守望者。 |
| `Three-at-Practice`、`Night-Wages`、`Rally-at-the-Pass` | 真实战斗、发放金币、双人寻路。另存后单独测试。 |
| `NTRFramework-Authors` | 作者用，解压到游戏外。含离线编辑器、验证工具、双语 API 和示例。 |
| `Editor-Tutorial/`（独立目录） | 双语图文教程、截图与工程。打开 `README.md`。可从[源码](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/tree/main/Editor-Tutorial)单独获取。 |

安装时只选框架和想玩的任务 ZIP。GitHub 的 **Code → Download ZIP** 是源码。若发布渠道同时提供 `SHA256SUMS.txt`，用 `Get-FileHash .\NTRFramework-0.5.0-alpha7.zip -Algorithm SHA256` 核对下载文件。

### 安装和第一次验证

1. 目标环境：Windows x64、**Skyrim SE 1.5.97、SKSE 2.0.20**、对应 SE 的 Address Library、**Magelight UI 1.7.1+（API v4）**。此 DLL 不支持 AE 1.6.x 或 VR。SexLab 默认关闭，只有使用相关动作的路线才需要它。
2. 退出游戏。MO2 中分别从压缩包安装 `NTRFramework` 和 `Ferry-Message`，左栏勾选这两个模组，右栏启用 `NTRFramework.esp`。普通 JSON 任务不会多出一个 ESP。
3. 在 MO2 的「数据」页检查以下路径。确保只有一套相同版本的 DLL、ESP、PEX 和 UI 生效。多套任务重名时只保留一个版本。

```text
Data/
├── NTRFramework.esp
├── Magelight/NTRFramework/
├── Scripts/
│   ├── NTRTravelBridge.pex
│   ├── NTRCombatBridge.pex
│   └── NTRSexLabBridge.pex
└── SKSE/Plugins/
    ├── NTRFramework.dll
    └── NTRFrameworkPacks/
        ├── ntr.relationships/manifest.json
        └── learn.ferry/manifest.json
```

4. 通过 MO2 启动 SKSE。在测试档打开 **F8 → 常规 → 启用框架**，再到 **内容包** 启用《渡口的口信》。新内容包默认关闭，每份存档分别保存开关。关闭 F8，等游戏恢复运行后再打开。
5. 脱战后在空地选择 **任务 · 渡口的口信 → 听取口信**，关闭 F8。信使出现、说话、离开后，回任务页选择。留下小船立即结算；借出后等一个模拟小时，只应收到一次回信。想体验关系模拟，再启用《同行之后》，靠近符合条件的成年女性随从，从「主动交互」询问行程。

### 升级、回退和卸载

- **升级**：旧版仍启用时结束场景，等旅行、战斗和清理结束，另存后退出。保留旧模组，另装新版并停用旧版，避免合并残留文件。用同版编辑器和验证器重新导出改动过的工程。兼容既有 0.4 内容格式；旧存档迁移仍需测试。
- **换任务版本**：已运行的 `quest` 包变更 `version` 后会暂停。在备份的测试档中对该包执行 **重置剧情**，或回到它启动前的存档。重置会清除剧情、变量、结局、历史和待办，申请回收本包永久 NPC，保留关系数据。**重置触发**仅重新开放触发机会；**清理事件**不会重置剧情。物品和伤害不会撤销。
- **只停用一个包**：结束当前场景，在 F8 关闭该包。永久 NPC 会保留。如要卸载，先在包仍可用时使用送别选项或重置剧情，等清理完成，确认没有残留再关闭包、另存并退出，最后在 MO2 停用相应任务。
- **移除框架或回退**：最稳妥的是恢复安装前的配置及配套存档。若需测试清理，先按上一步处理各包，关闭框架，另存并退出，再停用内容包和框架。保留其他模组仍需的依赖。若有未解析引用、无法脱战或 NPC 残留，停止沿用该测试档，恢复原模组组合与原存档对。没有验证过中途卸载后的长期存档安全性。

### 已知限制和排查

| 现象 | 先查什么 |
| --- | --- |
| F8 无反应或页面空白 | 核对游戏与 SKSE 版本、启动入口、Address Library、Magelight API、热键冲突和文件覆盖。 |
| 包没出现、按钮不见 | 看上方目录，排除额外外层目录和同 ID 冲突。重启 SKSE，检查包开关、人物、距离、阶段和版本。任务页与主动交互是两个入口。 |
| 等待、角色没来 | 仅一个前台场景。关闭 F8，检查门、地面、导航网格、同区和人物占用。并行支持 2–5 人，同时最多两路寻路。 |
| 战斗或寻路中读档 | 战斗或并行等待走异常分支，可能需要确认提示后重试。确认现场与背包状态再操作；位移、物品和已写入的变量不会自动回滚。 |
| 战斗或动画和预期不同 | 最多 5 名本场临时攻击者对 1 个目标。受击计数与伤害量不同，临时保护不覆盖玩家。动画指令获接受后仍可能被 AI、骨架或其他模组打断。 |
| 可选演出无法开始 | 检查适配器启用状态、成年参与者是否可用、是否已脱战和确认框。跳过、失败、不可用的处理由内容包定义。 |

随从、婚姻、战斗、动画和 AI 改造模组的兼容性待实测。遇到问题可在新测试配置中仅开启前置、框架和单个任务对照，避免在原存档删除其他模组。

### 怎样反馈

从 [Issues](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new/choose) 选 Bug、功能建议或体验反馈。请给出版本、任务 ID、触发前的操作、预期和实际表现。即使没遇到错误，也欢迎说说第一次卡在哪一步、哪个编辑器字段最难理解。

默认不写框架日志。需要复现时打开 **F8 → 常规 → 调试模式 → 运行日志 → 标准**，复现后在游戏根目录找 `NTRFramework.jsonl`，截取前后相关行并关闭调试。日志可能含个人路径、角色名和剧透，请脱敏。不要公开上传存档、私人剧情、令牌或完整模组目录。

## English

**Use a separate MO2 profile and a disposable save.** Alpha7 has passed offline checks. In-game verification is pending. Keep a matching pre-install `.ess` and `.skse` pair, mod versions and load order. Never overwrite your regular save.

### Choose files

| File stem (suffix `-0.5.0-alpha7.zip`) | Purpose |
| --- | --- |
| `NTRFramework` | Required. Includes the DLL, ESP, scripts, F8 UI and After the Journey. |
| `Ferry-Message` | Recommended first test. Two endings, no follower or optional adapter required. |
| `Inn-Night`, `Letters-from-Whiterun` | Standalone stories. Approach an eligible character and open **Interact**. |
| `Two-Lights`, `Crossroads` | Quest page examples: timers, a note, choices and subscenes. |
| `Visitor-at-the-Door`, `Keeper-of-the-Old-Bridge` | Travel and persistent characters. Dismiss the keeper before removal. |
| `Three-at-Practice`, `Night-Wages`, `Rally-at-the-Pass` | Real combat, a gold reward and parallel travel. Test individually on a separate save. |
| `NTRFramework-Authors` | Extract outside the game. Offline editor, validator, bilingual API and examples. |
| `Editor-Tutorial/` (separate folder) | Illustrated guides, screenshots and projects. Open `README.en.md` or [read online](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/tree/main/Editor-Tutorial). |

Install only the framework and your chosen story ZIPs. GitHub **Code → Download ZIP** contains source. Where `SHA256SUMS.txt` is provided, compare the checksum with `Get-FileHash .\NTRFramework-0.5.0-alpha7.zip -Algorithm SHA256`.

### Install and try the first quest

1. Use Windows x64, **Skyrim SE 1.5.97, SKSE 2.0.20**, matching SE Address Library and **Magelight UI 1.7.1+ with API v4**. This build does not support AE 1.6.x or VR. SexLab defaults to off and is needed only on routes that use it.
2. Exit Skyrim. Install `NTRFramework` and `Ferry-Message` as two MO2 mods. Enable both on the left and `NTRFramework.esp` on the right. JSON packs add no ESP.
3. Check MO2’s **Data** tab against the file tree above. Only one matching set of DLL, ESP, PEX files and UI should win conflicts. The ferry manifest belongs at `SKSE/Plugins/NTRFrameworkPacks/learn.ferry/manifest.json`.
4. Launch SKSE from MO2. On the test save, select **F8 → General → Enable framework**, then enable **A Message from the Ferry** under **Content packs**. New packs start disabled per save. Close F8 to let the world update.
5. Out of combat on open ground, choose **Quest · A Message from the Ferry → Hear the message**. Close F8. After the messenger speaks and disappears, return to the quest page. Keeping the boat ends the story immediately. Lending it gives one reply after a simulated hour. To explore relationships, enable After the Journey and ask an eligible adult female follower about her plans under **Interact**.

### Update, roll back or remove

- **Update:** finish scenes, travel, combat and cleanup with the old version active. Save separately and quit. Keep the old mod disabled and install the new version separately to avoid leftover files. Re-export edited projects with matching tools. Existing 0.4 content formats are supported. Save migration needs further testing.
- **Changed quest version:** an existing `quest` with a different `version` pauses. Use **Restart story** for that pack on a backed-up test save or return to a save from before the quest started. Restarting clears progress, variables, endings, history and pending work, requests removal of persistent quest NPCs and retains relationship records. **Reset triggers** rearms triggers; **Clear events** preserves story progress. Inventory and damage changes persist.
- **Disable one pack:** finish its scene and turn it off in F8. Persistent NPCs remain. For removal, dismiss them or restart the story while the pack is installed. Wait for cleanup, verify the actors are gone, disable the pack, save separately and quit. Then disable that mod in MO2.
- **Remove the framework or roll back:** prefer the pre-install profile and matching save pair. To test cleanup, first remove each pack’s actors as above, disable the framework, save separately, exit and disable the packs and framework in MO2. Keep dependencies used by other mods. If references remain unresolved, combat persists or actors remain, revert to the original setup and save pair. Long-term safety after mid-playthrough removal is unverified.

### Known limitations and troubleshooting

| Symptom | Check first |
| --- | --- |
| F8 unresponsive or blank | Game and SKSE builds, launch method, Address Library, Magelight API, hotkey and file conflicts. |
| Missing pack or action | Check nesting, duplicate IDs, switches, proximity, stage and pack version. Restart SKSE. Check both **Quest** and **Interact**. |
| Actors never arrive | Close F8. Only one foreground scene runs. Check doors, space, navmesh, cell and busy actors. Parallel actions support 2–5 actors with up to two travel requests. |
| Loaded during combat or a parallel wait | The interrupted action takes the error route. Acknowledge the prompt and inspect actors and inventory before retrying. Movement, transfers and variable writes persist. |
| Unexpected combat or animation | Up to five temporary attackers against one target. Hit events measure impacts, not damage. Protection excludes the player. AI, skeletons and other mods can interrupt accepted animation requests. |
| Optional scene unavailable | Verify the adapter, adult actors, combat state and confirmation. The pack controls the skip, error and unavailable routes. |

Compatibility with follower, marriage, combat, animation and AI overhauls needs live reports. Compare a fresh test profile with only prerequisites, framework and one pack. Keep the mod list for your main save intact.

### Send feedback

Choose a bug, feature or experience form in [Issues](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new/choose). Include versions, pack ID, actions, expectations and results. Reports of a confusing first step or editor field are welcome even when nothing broke.

Logging defaults to off. For a reproduction, enable **F8 → General → Debug mode**, choose **Runtime logs → Standard**, reproduce once, then turn debugging off. Share relevant lines from `NTRFramework.jsonl` in the game folder after removing personal paths, names and spoilers. Keep saves, private stories, tokens and entire mod directories off public issues.
