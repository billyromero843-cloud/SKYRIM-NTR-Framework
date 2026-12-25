# 从内容包到实机 / From content pack to game

[API 0.4](API-0.4.md) · [字段表 / Field reference](API-Reference.md) · [验收 / Testing](Testing.md) · [白漫城的来信 / Letters from Whiterun](Letters.md)

## 1. 安装与入口 / Installation

将一个内容包的 `manifest.json` 放在 `SKSE/Plugins/NTRFrameworkPacks/<包名>/` 中。每包一个子目录，文件使用 UTF-8。用 MO2 单独安装并在 F8「内容包」启用。验证用的 `Verification` 目录仅供沙箱读取。开启作者包前备份存档。

Each pack has a separate folder at `SKSE/Plugins/NTRFrameworkPacks/<id>/` with a UTF-8 `manifest.json`. Install it separately through MO2, back up the save, then enable it under F8 → Packages. The `Verification` folder is for sandbox fixtures only.

## 2. 路径与命名 / Paths and names

`id` 为唯一命名空间，如 `demo.case`；定义、剧情图和变量使用 `demo.case:名称`。`version` 使用语义化版本。`locales` 把语言代码映射到文件名，`defaultLocale` 提供回退语言。文本引用 `{ "owner":"demo.case","key":"title" }` 在语言文件的 `strings` 中查询。定义文件 `schemaVersion` 为 2，资源文件为 1。

Use a unique namespace such as `demo.case`, with `demo.case:name` for definitions, graphs and variables. Set a semantic `version`. Map language tags to filenames in `locales` and choose a `defaultLocale`. A text reference `{ "owner":"demo.case","key":"title" }` resolves against `strings` in the language catalog. Use schema 2 for definitions, 1 for resources.

## 3. 人物与事件 / Actors and events

`eligibility` 组合性别、身份标签和指定引用。`references` 写插件名与本地十六进制放置 ID。`rivalTemplate.actorBases` 使用基础表单，`formId` 为 JSON 整数。省略 `outfit` 保留默认衣物，指定列表覆盖，空列表明确移除。原有世界人物使用 `bind_guest`。

`eligibility` filters by sex, tags and placed references. Write `references` as plugin name plus hexadecimal local reference ID. `rivalTemplate.actorBases` takes base forms with integer `formId`. Omit `outfit` for default clothing, supply a list to override or an empty list to explicitly remove it. Use `bind_guest` for existing world actors.

`eventPrototype` 定义后台事件；`conditions` 检查离开时长、阶段、最近地点和需求。`weight`、`cooldownHours` 控制抽取。`presentation` 指定线索文本池。`scriptedEvent` 用 `sourceEvent` 跟进事件，或设置 `when: "subject_nearby"` 附近触发、`when: "player"` 主动发起。主动事件须指定 `story.rules.<id>.action` 本地化键。

An `eventPrototype` models a background event. Its `conditions` check absence, stage, last known location and need. `weight` and `cooldownHours` control selection. `presentation` selects the clue text pool. A `scriptedEvent` can follow `sourceEvent`, trigger on `when: "subject_nearby"` or use `when: "player"` plus a localized `story.rules.<id>.action` for explicit interaction.

## 4. 场景与结算 / Scenes and outcomes

`graphs` 列出图文件。图由 `id`、`entry`、`nodes` 构成。普通节点指定 `next`；危险操作提供 `on_error`。`message_box` 展示选择，`branch` 可用 `choice:选项ID`，`end` 的全部 `result` 必须与脚本 `outcomes` 键一致。`decision` 需要真实选择；若终点和选择 ID 不同，填写 `choice`。`retryHours` 单独使用。

List scene files in `graphs`. A graph contains `id`, `entry` and `nodes`. Ordinary nodes specify `next`. Provide `on_error` for fallible operations. Use `message_box` for choices and `branch` with `choice:<id>`. Every `end.result` must correspond to a script `outcomes` key and vice versa. Decisions require a real choice. Set `choice` when its ID differs from the result. Use `retryHours` alone for a retry.

脚本结果描述关系效果；同名 `story.rules.<id>.outcomes.<结果>` 是状态变更数组。`scope` 默认 `actor`，另有 `global`、`pair`。`all`、`any`、`not` 可组合 `state`、`completed`、`known`、`witnessed`、`result` 等条件。跨包读取需提供方 `exports` 和读取方 `dependencies` 或 `story.optional`。依赖缺失时不得利用否定条件绕过。

Script outcomes define relationship effects. `story.rules.<id>.outcomes.<result>` holds an array of state changes. `scope` defaults to `actor`; `global` and `pair` are also available. Combine `state`, `completed`, `known`, `witnessed` and `result` with `all`, `any`, `not`. Cross-pack reads require provider `exports` and reader `dependencies` or `story.optional`. Missing dependencies remain unknown under negation.

## 5. 存档与验证 / Persistence and verification

修改正式包时保留图、节点、选项与结果 ID，仅在实际兼容时列入 `compatibleSaves`。存读档分别检查选择前、提交后、离场中和清理后。重置触发保留已有进度，重置剧情会删除该包长期状态，清理事件只处理事件。不要在唯一存档上测试。

Preserve graph, node, choice and result IDs between releases. Only list versions in `compatibleSaves` after checking compatibility. Test a separate save before choices, after settlement, during departure, and after cleanup. Rearming preserves story progress. Restarting clears pack story state. Event cleanup is separate.

## 6. 开发接口范围 / Integration boundaries

新增能力通过 JSON 包和 Rust 的 `framework_api::story`、`framework_api::scene` 提供。宿主实现 `SceneHost` 时，必须明确实现 `guest_available` 才可借用角色；默认拒绝。`HostCommand::Stage` 是同步请求。不同宿主应在不支持动作时返回错误，让图执行 `on_error`。F8 仍使用协议 1。请勿把 DLL 内部编号当作稳定扩展接口。

New features are exposed through JSON packs and Rust `framework_api::story` and `framework_api::scene`. Custom `SceneHost` adapters must implement `guest_available` to opt into guest borrowing; the default denies it. `HostCommand::Stage` is synchronous. Return an error for unsupported commands so the graph can take `on_error`. F8 still uses protocol 1. Internal DLL command numbers are private.

## 7. 暂停、缺失与恢复 / Failures and recovery

优先设计无需访客也能完成的分支。场景中断时释放预留，读档重新绑定；请勿将动态 FF 引用写入包。旧演员连续回收失败八次后暂停自动回收，可在占用解除后通过诊断页重试。无法确认归属的引用保持隔离。无法加载的包先运行校验器，再检查 F8 触发诊断。

Provide a usable fallback for missing guests. Reservations are released on interruption and bindings are rebuilt after load. Never hard-code dynamic FF references. After eight failed cleanup attempts, automatic cleanup pauses. Retry via Diagnostics once the actor is free. Ambiguous references remain isolated. For loading failures, run the validator and inspect F8 trigger diagnostics.

## 8. 最小验收清单 / Minimum test sequence

| 条件 / Setup | 应有结果 / Expected |
|---|---|
| 新档，未启用包 / New save, pack off | 没有该包交互 / No pack interactions |
| 启用并接近合格人物 / Enable and approach | 仅显示满足条件的选项 / Only eligible actions appear |
| 未读信件 / Unread letter | 档案不显示隐藏身份 / No hidden identity in the journal |
| 选择后存读档 / Reload after a decision | 无重复奖励或重复结算 / No duplicate reward or settlement |
| 缺少候选角色 / Guest missing | 执行 `on_error` / Fallback path runs |
| 演出中切换区域 / Leave during staging | 验收中止，检查预留释放 / Verify cancellation and release |
| 目标包禁用 / Disable provider | 跨包条件保持不可用 / Dependent conditions remain unavailable |
| 另一个存档 / Different save | 角色、历史、承诺互不污染 / Independent actors, history and promises |
