# NTR Framework 0.5.0｜Skyrim SE / AE 正式版

**[安装包 0.5.0.2 更新](Changelog-0.5.0.2.md)**：可选作者工具加入 AI 助手预览版，支持生成分支、局部修改、双语翻译和 MCP。游戏端保持 0.5.0，已安装上版整合包的玩家可跳过。

同伴离开你之后去了哪里？重逢时，你会相信她的解释，还是追查留下的线索？《同行之后》把人物的经历、她的说法和玩家手中的证据分别记录下来。你可以询问行程、赴约，也可以亲自介入。

**0.5.0 正式版**提供离线可视化任务编辑器和包含十个示例的可选任务合集，已修复开启任务包时读取金币导致的闪退，以及默认对练角色逃跑或不应战的问题。

**玩家第一次试什么？** 安装框架和示例任务合集，在 F8 启用框架和《渡口的口信》。去空地听信使说完话，再决定借不借船。留下小船，故事当场结束；借出去，一个模拟小时后会收到消息。这个任务无需随从或 SexLab。喜欢调查剧情可以接着试《旅店夜话》。

**作者能做什么？** 在安装器勾选编辑器，右键 MO2 中的模组打开目录，双击 `NTR-Extras/Author-Kit/quest-editor/index.html`。在浏览器里选人、写双语对白、画分支、安排 NPC 同时进场，或让战斗在受击数达标后结束。普通任务无需编写 DLL 或 Papyrus。保存工程 JSON 留作修改，导出 MO2 ZIP 分享给玩家。图文教程可独立勾选，提供起步工程和完成版，进阶篇讲解双场景任务如何从中断处继续。

**环境与风险**：Windows x64，Steam 版 Skyrim / SKSE64：1.6.1170 / 2.2.6、1.6.640 / 2.2.3 或 1.5.97 / 2.0.20。三个版本共用一份 DLL。安装匹配的 Address Library 和 Magelight UI 1.7.1+（API v4）。SexLab 可选，默认关闭。框架与额外成人剧情分发独立。战斗和物品会真实改变游戏状态，请使用独立测试档，备份配套 `.ess`、`.skse`。

**最想听到的反馈**：第一次在哪一步停下来了？有没有 NPC 不离场、读档后重复触发或与其他模组冲突？如果你试了编辑器，哪段故事还做不出来？欢迎中文或英文反馈。

[安装、升级与卸载](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/blob/main/docs/public/README.md#中文) · [编辑器图文教程](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/blob/main/Editor-Tutorial/README.md) · [源码与工具](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework) · [提交反馈](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new/choose)

GitHub 的 Download ZIP 是源码。用 MO2 安装 `NTRFramework-FOMOD-0.5.0.2.zip` 即可。新档默认 ESPFE，用过普通 ESP 的存档继续选择普通 ESP。示例可以全选、自选或跳过，安装后在 F8 逐个启用。
