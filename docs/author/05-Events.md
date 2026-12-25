# 05 · 事件和剧情池

定义文件外层为 `schemaVersion:2` 和 `definitions` 数组。参照 [旅人再访](samples/demo.visit/events.json) 与 [主动调查](samples/demo.investigate/events.json)。

**脚本 `scriptedEvent`**：`when:"subject_nearby"` 在靠近时调度；`when:"player"` 只在 F8 选择后排队。独立脚本可用 `maxStage`（1–6）、`oncePerActor`。附属于会面的脚本写 `sourceEvent`、`oncePerSource:true`、`when:"subject_nearby"`，`requiresExperience` 只能列来源的 `presentation.onRead`。来源事件读完线索后依次执行已选脚本。禁止在脚本图中直接 `commit_state`。

**原型 `eventPrototype`**：后台模拟按离开时间、需求、阶段、地点、冷却、保护设置和剧情条件筛选，再选访客。`conditions` 支持 `absenceHours`、`lastKnownLocation`、`minStage`、`need:{id,min}`。需求 ID：`companionship security recognition affection novelty material`。地点：`LOC_INN LOC_TAVERN LOC_HOME LOC_TEMPLE LOC_CASTLE LOC_DUNGEON LOC_WORK LOC_CAMP`。小时按模拟时钟计算，未轮到的角色会暂停累计。

`category` 为 `social` 或 `breach`；后者受保护规则和接受率影响。`importance` 为 `minor`、`significant`、`milestone`，里程碑原型需有体验过线索且可用的关系。`initiator` 为 `subject`、`rival` 或 `either`。`rival.template` 可锁定模板；不可用时 `onUnavailable:"skip"` 消耗原型冷却，`defer` 留待以后。

**权重**：候选权重 = `weight × (1 + 需求值/100) × 规则系数 × 池系数`，无需求按 0。规则 `weights` 是 `{requires,factor}` 数组，取第一项命中值，默认 1；系数 0–1000，0 排除。权重只决定候选间的相对机会。

**池**：见 [story.pools](samples/demo.visit/manifest.json)。`events` 列本包原型，每个原型最多一个池。`requires` 可用 `stage`、`pairStage` 或自定义状态；`factor`、`cooldownHours` 必填。`limit` 可选正整数；`avoidRepeat:true` 排除本池上一个原型，至少要有两个成员。计数和冷却从成功创建事件或预约起算，按目标独立记录。取消预约仍消耗本次池名额。避免将唯一可用分支长期排除。

## English · Events and pools

Use a schema 2 file with a `definitions` array. A `scriptedEvent` runs near the subject (`subject_nearby`) or on a player's F8 action (`player`). Standalone scripts can use `maxStage` (1–6) and `oncePerActor`. For a follow-up use `sourceEvent`, `oncePerSource:true` and `when:"subject_nearby"`. Only the source's `presentation.onRead` may appear in `requiresExperience`. Selected scripts run in order after reading. Script graphs cannot call `commit_state`.

An `eventPrototype` checks absence, need, stage, location, cooldown, protection and story rules before guest selection. Set `absenceHours`, `lastKnownLocation`, `minStage` and `need:{id,min}` in `conditions`. The lists of need IDs and location tags above are exhaustive. Inactive actors pause their individual simulation counters.

`category` accepts `social` or `breach`; protection and acceptance rules apply to the latter. `importance` accepts `minor`, `significant` or `milestone`; milestones require an available relationship with past clue experience. Choose `subject`, `rival` or `either` as `initiator`. For a fixed `rival.template`, `onUnavailable:"skip"` spends the cooldown and `defer` postpones the attempt.

Relative weight = `weight × (1 + need/100) × rule factor × pool factor`. Unspecified need contributes zero. Take the first matching `weights` entry, default factor 1. Factors range from 0 (exclude) to 1000.

Each local prototype belongs to at most one [pool](samples/demo.visit/manifest.json). Supply `events`, `requires`, `factor` and `cooldownHours`. An optional `limit` is a positive integer. `avoidRepeat:true` excludes the last prototype and requires at least two members. Each subject spends a slot and starts cooldown at creation, even if the appointment is later cancelled.
