# 内容包 API 0.4.0 / Content API 0.4.0

新包使用 `schemaVersion: 2`、`frameworkApi: "^0.4.0"`，建议使用 alpha8 或更高版本。旧版 0.3、无 story 的 0.2 和格式 1 的 0.1 仍由同一加载器识别。新功能均为可选。先用独立存档测试；旧 DLL 不能保证保留新字段。

Use `schemaVersion: 2` and `frameworkApi: "^0.4.0"` with alpha8 or later. The loader retains 0.3, story-free 0.2 and schema 1 / 0.1 support. All additions are optional. Test on a separate save; older DLLs may discard new fields.

## alpha1 · 世界快照与文本 / World snapshots and text

```json
{"all":[{"interior":true},{"hours":[20,2]},{"weekday":5},{"not":{"combat":true}}]}
```

放在 `story.rules.<事件>.requires`。时间为游戏日历整点，左闭右开，可跨午夜；星期 0–6 从周日开始。`weather` 为 `rain`、`snow`、`dry`，依据玩家所在世界的降水。缺失的观测值不会通过 `not`。快进按当前世界采样，不还原过去天气。

Put this under `story.rules.<event>.requires`. Hours use the game calendar, inclusive start, exclusive end, wrapping at midnight. Weekdays are 0–6 starting on Sunday. `weather` accepts `rain`, `snow`, `dry` and measures precipitation around the player. Unknown observations stay unknown under `not`. Fast-forward uses the current sample.

场景消息、选项、对白及通知可使用 `{subject.name}`、`{visitor.name}`、`{hour}`、`{weekday}`。显式 `args` 优先，缺失值显示 `—`。访客姓名仅用于作者有意揭示身份的场景。

Scene messages, choices, dialogue and notifications accept `{subject.name}`, `{visitor.name}`, `{hour}` and `{weekday}`. Explicit `args` win. Missing values render as `—`. Only use visitor names when the story should reveal them.

## alpha2 · 演出 / Staging

```json
{"id":"turn","action":{"type":"stage","data":{"actor_slot":"guest","cue":"face","target_slot":"subject"}},"next":"talk","on_error":"talk"}
```

先 `bind_actor`、`reserve_actor`。`face` 转身、`look` 注视目标当前位置，`clearLook` 不填目标。释放角色自动清除此包申请的注视。`sit` 的目标是 `bind_ref` 绑定的公共座椅，仅限本场生成的临时演员，距离 140 以内。务必提供 `on_error` 备选分支。

Bind and reserve the actor first. `face` turns, `look` aims at a sampled position, `clearLook` takes no target. Release clears framework gaze. `sit` requests a public seat bound by `bind_ref` within 140 units, only for a temporary NPC owned by this scene. Success acknowledges the request, not animation completion. Supply an `on_error` fallback.

## alpha3 · 借用角色 / World guests

```json
{"id":"guest","action":{"type":"bind_guest","data":{"slot":"friend","candidates":["MyMod.esp:000812","MyMod.esp:000813"]}},"next":"talk","on_error":"alone"}
```

填写 1–16 个放置引用（非 NPC 基础表）。按顺序选取同区 600 内已加载、成年、空闲的角色，自动预留并释放。仅供对白、转身与注视，不生成或删除世界人物。读档重新选择，要求同一人时只填一个候选。作者须排除重要任务人物，游戏的场景与任务标记不覆盖所有脚本。生成访客可用 `story.visitorProfiles` 将本包模板 ID 映射到公开简介的本地化键。

List 1–16 placed references, not NPC bases. The first available loaded local adult within 600 units is reserved and released automatically. Use for dialogue, facing and gaze. World guests are never spawned or deleted. Selection runs again on restore; use one candidate for a fixed identity. Exclude quest-critical NPCs yourself: scene and quest flags cannot detect every script. For generated visitors, `story.visitorProfiles` maps a local template ID to a public biography locale key.

## alpha4 · 证据与认知 / Evidence and knowledge

```json
{"records":{"demo.case:seal":{"kind":"evidence","confidence":85,"source":"letter","ttlHours":72,"labels":{"read":"mark"}},"demo.case:truth":{"kind":"fact"},"demo.case:belief":{"kind":"belief"}}}
```

放在 `story`，每包至多 256 个。通过原有 `outcomes`、`onWitness` 或 `onInterrupt` 写入人物级 `{"key":"demo.case:seal","value":"read"}`。每人每键保留最新值与模拟时间。`fact` 是事实、`belief` 是 NPC 看法，均禁止公开标签；`knowledge` 代表玩家认知。仅有标签的值出现在档案。`{"evidence":{"key":"demo.case:seal","min":70}}` 要求已公开、未过期、可信度达标的证据。可结合 `all` 和主动交互调查。

Declare up to 256 `story.records` per pack. Write actor-scoped changes through `outcomes`, `onWitness` or `onInterrupt`. The latest value and simulated timestamp replace the previous entry. `fact` and NPC `belief` cannot have public labels. `knowledge` represents player knowledge. Only explicitly labeled values appear in the journal. The evidence predicate above requires a public, current item meeting the confidence threshold (default confidence 100). Use `all` to corroborate clues. Optional `ttlHours` is 0.01–87600 simulated hours. Use locale keys for labels and source.

## alpha5 · 性格与记忆 / Personality and memory

```json
{"traits":{"demo.case:candor":{"base":50,"spread":20,"overrides":{"Skyrim.esm:0E1BA9":80}}},"records":{"demo.case:worry":{"kind":"mood","ttlHours":8,"intensity":60},"demo.case:rescue":{"kind":"memory"}}}
```

每包最多 64 种特质，按稳定人物 ID 和特质键在基础值上下浮动，限制到 0–100。特定人物覆盖优先。`{"trait":{"key":"demo.case:candor","min":60}}` 检查坦诚；`{"intensity":{"key":"demo.case:worry","min":30}}` 在写入后的前四个模拟小时内成立，含第四小时。记忆不设时限时永久保留；情绪必须有时限。相同键重写重置时间。

Define up to 64 traits per pack. Scores are stable per actor and key, within `base ± spread`, clamped to 0–100. Explicit actor overrides take precedence. The `trait` example tests candor. The `intensity` example passes through hour four. Strength starts at `intensity` (default 100) and declines linearly until expiry. Moods require a duration. Memories can be permanent. Writing a key again resets its timestamp. Use conditions in variants or weights to affect dialogue or selection.

## alpha6 · 主动互动与检定 / Interactions and checks

`when:"player"` 的规则可用 `interaction` 本地化键为 `action` 添加分类。`{"skill":{"name":"speech","min":45}}` 限制入口；场景 `branch.predicate` 写 `skill:speech:45` 分流。读取玩家当前口才、潜行、幻术或等级，向下取整，判定为大于等于。无采样时条件未知，分支走 `on_error`。

On player actions, `interaction` is an optional locale key shown as a category before `action`. Use the `skill` condition above to gate entry, or `skill:speech:45` on a scene branch. The sampled integer must meet the threshold. Supported names: `speech`, `sneak`, `illusion` (0–255), `level` (0–127). Missing samples yield unknown conditions or a branch error.

`kind:"promise"` 写入 `pending` 等待履行、`kept` 已履行、`broken` 违反或 `released` 解除。只有等待中的承诺会在 `ttlHours` 到期时自动读作 `expired`。各状态可用标签公开，使用 `state` 检查。

Promise records accept `pending`, `kept`, `broken` or `released`. Only a pending promise with a deadline becomes `expired` at `ttlHours`. Use `labels` to publish selected states and `state` to branch on them.

## alpha7 · 时间与地点 / Timing and venues

```json
{"schedule":{"everyHours":24,"offsetHours":2,"windowHours":3,"venues":["LOC_INN","LOC_HOME"]},"requires":{"after":{"key":"demo.case:seal","hours":1}}}
```

独立事件或原型的 `rule` 可限定模拟时钟窗口，每个角色每周期最多生成一次。上例从模拟时钟第 2 小时起每 24 小时开放 3 小时，限最近观测到的旅店或住宅。仍遵守一次性限制。`after` 从记录最后一次写入计时，记录到期后仍可判断。`bind_ref.reference` 可用 `nearby:seat` 或 `nearby:door` 在同区 600 内选择最近的候选点。

Schedules gate standalone events and prototypes once per actor per period. The example opens for three hours from simulated hour two, repeating every 24 hours at an observed inn or home. Existing one-shot rules still apply. `everyHours` is 1–87600; offset is less than period and window is 0.01 through one period. `after` measures time since a record was written, including after expiry. Use `nearby:seat` or `nearby:door` on `bind_ref` to select a local candidate within 600 units. Selection does not guarantee a path or an empty seat.

## alpha8 · 多人场景与节奏 / Cast and pacing

```json
{"id":"gather","action":{"type":"bind_cast","data":{"roles":{"friend":["MyMod.esp:000810"],"witness":["MyMod.esp:000811","MyMod.esp:000812"]}}},"next":"talk","on_error":"alone"}
```

同一前台场景同时借用 2–8 个不同角色，使用 `bind_guest` 的安全限制。按候选列表从短到长、同长按槽名排序，依次尝试。某槽位失败时释放本节点已取得的所有预留。建议为各槽位指定不同的候选集合。所有演员共用同一场景图，可分别作为 `dialogue_line` 的说话人和听者。

Reserve 2–8 distinct actors for one foreground scene. Guest rules apply. Shorter candidate lists are processed first, then slot names alphabetically. Selection is greedy. A failed role rolls back all reservations made by this node. Prefer disjoint lists. Use the role names as speakers or listeners in `dialogue_line`.

```json
{"pacing":{"minHours":2,"actorHours":8,"dailyLimit":4}}
```

`story.pacing` 为自愿加入的自动剧情节奏控制。启用且声明该字段的包共享生成记录，各包按自身阈值判定。上例表示全局至少间隔 2 模拟小时、同人物间隔 8 小时，每个模拟日最多 4 次。以事件生成时刻记账，按模拟时钟每 24 小时换日。玩家主动事件、跟随脚本及未加入的包不占额度。重置剧情只清除该包贡献。

Enabled packs opting into `story.pacing` share automatic event counts. Each pack checks its own thresholds against that history. The example uses two hours between events, eight hours per subject and four events per simulated day. Counts accrue on generation, with days starting at multiples of 24 simulation hours. Player actions, follow-up scripts and packs without pacing are excluded. Restarting a pack removes its contribution.
