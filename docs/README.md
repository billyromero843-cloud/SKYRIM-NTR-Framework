# NTR Framework｜设计基线与源码审查

**公开测试 / Public Alpha: 0.5.0-alpha7** · Skyrim SE 1.5.97 · SKSE 2.0.20 · Magelight UI API v4

[安装、升级、卸载 / Player guide](public/README.md) · [编辑器教程](../Editor-Tutorial/README.md) · [Editor tutorial](../Editor-Tutorial/README.en.md) · [目录结构 / Pack layout](author/Pack-Layout.md)

[双语作者手册 / Author handbook](author/README.md) · [API 0.4](author/API-0.4.md) · [字段速查 / Field reference](author/API-Reference.md) · [白漫城的来信 / Letters from Whiterun](author/Letters.md) · [一键测试 / Testing](author/Testing.md) · [实机验收 / In-game verification](09-diagnostics.md)

新任务使用格式 2 和 `frameworkApi:"^0.5.0"`。见 [0.5 任务指南 / Quest guide](author/API-0.5.md)。下方 01–05 与 [0.2.0 运行说明](06-runtime.md) 保留历史设计。 / Schemas 1 and 2 are supported. Use schema 2 and `frameworkApi:"^0.5.0"` for new packs. Chapters 01–05 and the 0.2.0 setup notes document earlier designs.

| 阅读顺序 | 解决的问题 |
|---|---|
| [01 总体架构](01-architecture.md) | 谁拥有数据，模拟和演出如何协作，哪些能力已接通？ |
| [02 关系模拟](02-simulation.md) | 为什么发生、能否干预、多久发生、玩家能看到什么？ |
| [03 内容包接口](03-content.md) | 作者怎样添加素材、组合事件、编写固定剧情？附[完整目标样包](samples/author.inn/manifest.json)。 |
| [04 事件与存档](04-persistence.md) | 哪些结果只提交一次，存读档后从哪里继续？ |
| [05 逐文件审查](05-refactor.md) | 先改哪里、保留什么、哪些风险需要测试？ |

**阅读约定**：01–05 中的“现状”指重构前代码。制作内容包可从[首次对话](author/samples/demo.hello/manifest.json)或[白漫城的来信](../stories/demo.letters/manifest.json)开始。旧格式见[甲包](../examples/ntr.circle-alpha/manifest.json)。

## 原文档如何使用

| 保留的原始资料 | 继承 | 本轮修订 |
|---|---|---|
| [可持续内容设计](../Skyrim_NTR_Sustainable_Content_Design.md) | 人物、动机、地点、曝光、余韵等创作词表 | 将各维度分配给人物、关系、事件或认知，避免每次重抽长期人物；范围由包筛选 |
| [接口规范](../Framework_Content_Pack_Interface_Spec.md) | 包隔离、语言表、节点、Hook、版本与生命周期 | 原文 `>=1.0.0` 示例不匹配当前 API；通用包和专属包都用 JSON，原生能力归框架 |
| [动态资源设计](../Dynamic_Resource_System_Design.md) | 使用已有模板、实例归属、清理、字条阅读 | 长期情敌身份与临时 Actor 分离；证据与物品分离 |
| [动作目录](../Scene_Atomic_Actions_Catalog.md) | 区分观察、谓词、动作、子图 | 候选能力不视作可调用节点；当前动作以 [AtomicAction](../crates/framework-api/src/scene.rs) 和宿主实现为准 |

## 建议的首个验收场景

在旅馆登记 A，随玩家离开切换 Cell。后台给 A 创建一次会面事实，存档、退出、重载；回访时出现线索。关闭对话不算忽略。让 B 与 A 共享情敌 X，玩家成功干预 A–X 后，B–X 仍可继续。关闭包再开启，已发生事实和已选素材不变。以上路径已有模拟宿主测试，仍需游戏内复核。
