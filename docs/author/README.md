# NTR Framework 内容包作者手册 / Author handbook · API 0.5.0

**[可选 AI 助手与 MCP / Optional AI assistant and MCP](AI-Assistant.md)** · 安装 Node.js 22+ 后运行 `quest-editor/Start-AI.cmd`。也可在离线页面手动交换提示词和 JSON。/ With Node.js 22+, run `quest-editor/Start-AI.cmd`. The offline page also supports manual prompt and JSON exchange.

**[开发工具、目录结构与示例 / Tools, layout and examples](Pack-Layout.md)** · [独立图文教程](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/blob/main/Editor-Tutorial/README.md) · [Illustrated tutorial](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/blob/main/Editor-Tutorial/README.en.md)

解压到游戏外，双击 `quest-editor/index.html`，无需联网。图文教程和练习工程单独提供。/ Extract outside the game and open `quest-editor/index.html` offline. Tutorial projects and screenshots are distributed separately.

**[游戏动作扩展与配套工程 / New scene actions and examples](Scenes-0.5.md)**

**[0.5 任务编写与编辑器 / Quests and editor](API-0.5.md)** · 0.5.0，Steam SE 1.5.97、AE 1.6.640 或 1.6.1170，匹配的 SKSE、Address Library 及兼容 API v4 的 Magelight UI。作者工具包单独分发；游戏中还需要框架安装包。普通剧情只需要 UTF-8 JSON，无需编译 DLL 或 Papyrus。

**中英双语 / Bilingual**：[开发指南 / Authoring guide](Authoring-Guide.md) · [API 0.4](API-0.4.md) · [字段速查 / Field reference](API-Reference.md) · [一键测试 / Testing](Testing.md) · [示例短篇 / Letters from Whiterun](Letters.md)

Target: 0.5.0, Steam SE 1.5.97 or AE 1.6.640 / 1.6.1170, matching SKSE and Address Library, Magelight UI API v4. The author kit is separate from the game installation. Start with `quest-editor/index.html` for a standalone quest, or copy `samples/demo.hello` for a scene. Each numbered chapter includes an English section. Legacy examples keep their original API requirements.

[01 Quick start](01-QuickStart.md) · [02 Manifest](02-Manifest.md) · [03 Actors](03-Actors.md) · [04 Conditions](04-Conditions.md) · [05 Events](05-Events.md) · [06 Storylines](06-Storylines.md) · [07 Scenes](07-Scenes.md) · [08 Meetings](08-Meetings.md) · [09 Interactions](09-Interactions.md) · [10 Cross-pack data](10-CrossPack.md) · [11 Saves](11-Persistence.md) · [12 Debugging](12-Debugging.md)

**第一次制作**：复制 [demo.hello](samples/demo.hello/manifest.json)，按 [01 快速入门](01-QuickStart.md) 改名。**制作长线剧情**：从 [demo.mystery](samples/demo.mystery/manifest.json) 开始，先跑通两条结局，再接 [demo.news](samples/demo.news/manifest.json)。

| 想做什么 | 章节 | 可复制的完整包 |
|---|---|---|
| 创建包、声明依赖 | [02 Manifest](02-Manifest.md) | [首次对话](samples/demo.hello/) |
| NPC 寻路、到达判定、可选演出 / Travel, arrival and optional SexLab | [游戏动作 / Game actions](API-0.5.md) | `quest-editor/meeting.quest.json` |
| 绑定人物、移动和移除 NPC / Bind roles, move and dismiss NPCs | [旧桥的守望者 / Keeper of the Old Bridge](API-0.5.md) | `quest-editor/resident.quest.json` |
| 固定人物、模板、服装 | [03 人物](03-Actors.md) | [简拉萨的委托](samples/demo.fixed/) |
| 根据关系和历史筛选 | [04 条件](04-Conditions.md) · [05 事件](05-Events.md) | [足迹调查](samples/demo.investigate/) |
| 阶段、结局、中断处理 | [06 剧情线](06-Storylines.md) · [07 场景](07-Scenes.md) | [旧桥的秘密](samples/demo.mystery/) |
| 预约、复用访客 | [08 会面](08-Meetings.md) | [旅人再访](samples/demo.visit/) |
| F8 主动玩法、目击 | [09 主动交互](09-Interactions.md) | [足迹调查](samples/demo.investigate/) |
| 多路线、证据和重试 / Routes, evidence and retry | [旅店夜话 / Inn Night](Inn-Night.md) | `stories/ntr.inn.night` |
| 跨包公开数据 | [10 联动](10-CrossPack.md) | [桥头的传闻](samples/demo.news/) |
| 兼容、验收 | [11 存档](11-Persistence.md) · [12 调试](12-Debugging.md) · [字段速查](API-Reference.md) | 作者工具包内的 `packcheck.exe` |

示例包分别安装，默认关闭。单独启用 `demo.news` 不显示行动，需要同一个人物在 `demo.mystery` 中完成归还。所有示例是普通游戏剧情，均不依赖 SexLab。官方包「同行之后」另含可选演出和中英文文本，随框架安装。

Install and enable examples separately. `demo.news` needs the same subject to complete the return ending in `demo.mystery`. The samples do not require SexLab. The framework includes a separate bilingual relationship pack with optional staging.
