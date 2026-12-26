# NTR Framework 0.5.0 · Release

[安装包更新日志 / FOMOD 0.5.0.2 changelog](Changelog-0.5.0.2.md) · [AI 助手与 MCP / AI assistant and MCP](../author/AI-Assistant.md)

[中文](#中文) · [English](#english) · [中文发布介绍](Announcement.zh-CN.md) · [Release notes](Announcement.en-US.md) · [反馈 / Feedback](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new/choose)

## 中文

**请用独立的 MO2 配置和测试档。** 先保留一份安装前的同名 `.ess` 和 `.skse`，记录当时的模组版本及加载顺序。不要覆盖常用存档。

### 一个安装包，按需选择

用 MO2 打开 `NTRFramework-FOMOD-0.5.0.2.zip`。新档默认使用 ESPFE，保留 `NTRFramework.esp` 文件名，节省一个常规插件位。已经用普通 ESP 保存过的角色请选普通 ESP。两个版本的运行时 FormID 不同，续档不要互换。

| 安装器选项 | 如何使用 |
| --- | --- |
| 框架本体 | 必装。含 DLL、所选插件、脚本、F8 界面和《同行之后》。 |
| 示例任务 | 默认跳过，可全装或自选。安装后在 F8 的「内容包」中分别启用。推荐从《渡口的口信》开始，无需随从或 SexLab。 |
| 作者工具 | 可选。在 MO2 左栏右键模组打开目录，双击 `NTR-Extras/Author-Kit/quest-editor/index.html` 离线编辑。同目录 `Start-AI.cmd` 启动 AI 连接程序（Node.js 22+）。工程另存到模组目录外。 |
| 图文教程 | 可独立勾选。双语教程、八张截图与五份工程。打开 `NTR-Extras/Editor-Tutorial/README.md`。 |

**合集收录**：《渡口的口信》《旅店夜话》《白漫城的来信》《北塔的两盏灯》《岔路口》《门边的访客》《旧桥的守望者》《三人的演练》《守夜人的报酬》《山口集结》。若已安装单独示例，请先在 MO2 停用相应单包，避免同一任务出现两份。

GitHub 的 **Code → Download ZIP** 是源码。若发布渠道同时提供 `SHA256SUMS.txt`，用 `Get-FileHash .\NTRFramework-FOMOD-0.5.0.2.zip -Algorithm SHA256` 核对下载文件。

### 安装和第一次验证

Windows x64，Steam 版。三个版本共用一份框架 DLL。右键 `SkyrimSE.exe` → 属性 → 详细信息，按文件版本选择一行：

| 游戏版本 | SKSE64 | Address Library for SKSE Plugins |
| --- | --- | --- |
| AE 1.6.1170 | 2.2.6 | AE · `versionlib-1-6-1170-0.bin` |
| AE 1.6.640 | 2.2.3 | AE · `versionlib-1-6-640-0.bin` |
| SE 1.5.97 | 2.0.20 | SE · `version-1-5-97-0.bin` |

1. 安装对应的 SKSE、Address Library 和 **Magelight UI 1.7.1+（API v4）**。仅支持表中三个版本，不支持 GOG、VR 或其他运行时。从预览版升级时，请退出游戏，在 MO2 中替换整个框架包并停用 r11、r12 独立补丁，确保只有正式版 DLL 生效。SexLab 默认关闭，只有使用相关动作的路线才需要它。
2. 退出游戏。用 MO2 安装整合包。要完成以下验证，在示例任务页选择「自选任务 → 渡口的口信」或「安装全部十个示例」。左栏勾选整合包，右栏启用 `NTRFramework.esp`。示例不增加 ESP。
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
- **只停用一个包**：结束当前场景，在 F8 关闭该包。永久 NPC 会保留。要移除示例文件，先送别永久 NPC 或重置剧情，等清理完成，确认没有残留，再关闭相应包、另存并退出。备份创作工程，重装 FOMOD 时保持插件类型并取消对应任务，选择「替换」以免合并残留。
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

**Use a separate MO2 profile and a disposable save.** Keep a matching pre-install `.ess` and `.skse` pair, mod versions and load order. Never overwrite your regular save.

### One download, selectable components

Open `NTRFramework-FOMOD-0.5.0.2.zip` in MO2. ESPFE is the default for a new game. It keeps the filename `NTRFramework.esp` and saves one regular slot. For a save that used the regular ESP, select the regular ESP. Runtime FormIDs differ; keep the same type throughout a playthrough.

| Installer option | Purpose |
| --- | --- |
| Framework | Required. DLL, selected plugin, scripts, F8 UI and After the Journey. |
| Examples | Skip (default), select individual quests or install all ten. Enable each under **F8 → Content packs**. A Message from the Ferry needs no follower or SexLab. |
| Visual Quest Editor | Optional. Right-click the mod in MO2 → Open in Explorer → `NTR-Extras/Author-Kit/quest-editor/index.html` for offline editing. Run `Start-AI.cmd` in the same directory for the optional AI bridge (Node.js 22+). Save your projects outside the mod folder. |
| Illustrated tutorial | Independently selectable. Eight screenshots and five projects. Open `NTR-Extras/Editor-Tutorial/README.en.md`. |

**Included quests:** A Message from the Ferry, Inn Night, Letters from Whiterun, Two Lights at North Tower, Crossroads, The Visitor at the Door, Keeper of the Old Bridge, Three at Practice, Night Wages and Rally at the Pass. Disable any standalone copies in MO2 before installing the collection.

GitHub **Code → Download ZIP** contains source. Where `SHA256SUMS.txt` is provided, compare the checksum with `Get-FileHash .\NTRFramework-FOMOD-0.5.0.2.zip -Algorithm SHA256`.

### Install and try the first quest

Windows x64, Steam. One framework DLL covers all three builds. Check `SkyrimSE.exe` → Properties → Details → File version and choose one row:

| Runtime | SKSE64 | Address Library for SKSE Plugins |
| --- | --- | --- |
| AE 1.6.1170 | 2.2.6 | AE · `versionlib-1-6-1170-0.bin` |
| AE 1.6.640 | 2.2.3 | AE · `versionlib-1-6-640-0.bin` |
| SE 1.5.97 | 2.0.20 | SE · `version-1-5-97-0.bin` |

1. Install matching SKSE and Address Library files plus **Magelight UI 1.7.1+ with API v4**. GOG, VR and other runtimes are unsupported. When upgrading from a preview, exit Skyrim, replace the entire framework mod in MO2 and disable the separate r11 and r12 patches. Check that only the release DLL is active. SexLab defaults to off and is needed only on routes that use it.
2. Exit Skyrim. Install the FOMOD in MO2. To follow this test, select **Choose individually → A Message from the Ferry** or **All 10 quests**. Enable the mod on the left and `NTRFramework.esp` on the right. Examples add no ESP.
3. Check MO2’s **Data** tab against the file tree above. Only one matching set of DLL, ESP, PEX files and UI should win conflicts. The ferry manifest belongs at `SKSE/Plugins/NTRFrameworkPacks/learn.ferry/manifest.json`.
4. Launch SKSE from MO2. On the test save, select **F8 → General → Enable framework**, then enable **A Message from the Ferry** under **Content packs**. New packs start disabled per save. Close F8 to let the world update.
5. Out of combat on open ground, choose **Quest · A Message from the Ferry → Hear the message**. Close F8. After the messenger speaks and disappears, return to the quest page. Keeping the boat ends the story immediately. Lending it gives one reply after a simulated hour. To explore relationships, enable After the Journey and ask an eligible adult female follower about her plans under **Interact**.

### Update, roll back or remove

- **Update:** finish scenes, travel, combat and cleanup with the old version active. Save separately and quit. Keep the old mod disabled and install the new version separately to avoid leftover files. Re-export edited projects with matching tools. Existing 0.4 content formats are supported. Save migration needs further testing.
- **Changed quest version:** an existing `quest` with a different `version` pauses. Use **Restart story** for that pack on a backed-up test save or return to a save from before the quest started. Restarting clears progress, variables, endings, history and pending work, requests removal of persistent quest NPCs and retains relationship records. **Reset triggers** rearms triggers; **Clear events** preserves story progress. Inventory and damage changes persist.
- **Disable one pack:** finish its scene and turn it off in F8. Persistent NPCs remain. Before removing files, dismiss those NPCs or restart their stories while the packs are active. Wait for cleanup, verify the actors are gone, disable the packs in F8, save separately and quit. Back up author projects and reinstall the FOMOD with the same plugin type, omitting those quests. Use Replace to avoid leftover files.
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
