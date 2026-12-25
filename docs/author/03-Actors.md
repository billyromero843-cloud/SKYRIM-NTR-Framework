# 03 · 人物与资源

[固定人物示例](samples/demo.fixed/events.json) 使用 `references:["Skyrim.esm:0E1BA9"]`。这里填插件内的 **Actor 引用**十六进制 ID，不带运行时加载序号。`sex` 可选 `female` 或 `male`；`anyOf` 可选 `current_follower`、`potential_follower`、`spouse`、`household`、`manual_registration`。列表内部任选一个；性别、身份和固定引用三组之间同时满足。原生采样仍受框架的成年人和候选范围限制，写 references 不会强制加载远处人物。

[访客示例](samples/demo.visit/events.json) 中 `actorBases` 填 **NPC 基底**数组，`formId` 是 JSON 十进制整数。按顺序选可用记录。`match.adult` 必须为 true；可加 `sex`、`races`、`voiceTypes`。`initiative` 取 0–100。`shareable:true` 共享同一个模板身份和忙碌时段，false 为每个目标独立建档。每对人物的关系与会面记忆独立。

`outfit` 省略时使用默认穿着；指定装备时填最多 16 条不重复的 `{plugin,formId}`。显式空数组表示不穿装备。模板外观、装备槽和其他 Mod 覆盖需要游戏内确认。已保存的访客沿用原服装快照。长期保存的是身份；临时引用会回收，不能将运行时编号写进后续剧情。

独立资源用 `resources` 文件，封装 `{"schemaVersion":1,"definitions":[...]}`，`type` 为 `npc`、`item` 或 `note`。见 [字段表](API-Reference.md)。资源 NPC 与关系访客用途不同；指定世界 NPC 为目标不等于把该人物借作可回收访客。当前未提供世界 NPC 访客接管或 FaceGen 生成。

## English · Actors and resources

In [demo.fixed](samples/demo.fixed/events.json), `references:["Skyrim.esm:0E1BA9"]` uses a placed actor's local hexadecimal ID without the load index. `sex` accepts `female` or `male`. `anyOf` allows `current_follower`, `potential_follower`, `spouse`, `household` or `manual_registration`. One listed tag suffices, and all specified filter groups must match. Adult and proximity checks still apply. A reference does not load a distant NPC.

For a [generated visitor](samples/demo.visit/events.json), list NPC base forms in `actorBases` with decimal integer `formId` values in preference order. Require `match.adult:true`; optionally restrict sex, races and voice types. `initiative` ranges from 0 to 100. `shareable:true` shares identity and busy periods across subjects. Otherwise each subject has a separate visitor. Pair memories stay separate.

Omitting `outfit` keeps default clothing. Provide up to 16 unique `{plugin,formId}` entries to override it or `[]` to remove equipment. Saved visitors retain their outfit snapshot. Check appearance, slots and plugin overrides in game. Only the identity persists; never save a temporary reference in story data.

Separate resource files use `{"schemaVersion":1,"definitions":[...]}` with `npc`, `item` or `note` entries. See the [field reference](API-Reference.md) for host support. Use [world guests](API-0.4.md) for temporary dialogue roles. The framework does not own those actors or generate FaceGen.
