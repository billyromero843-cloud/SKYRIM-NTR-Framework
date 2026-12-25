# API 0.4.0 字段速查 / Field reference

Use [API 0.4](API-0.4.md) for new fields and [Authoring guide](Authoring-Guide.md) for setup. `?` means optional and `[]` indicates an array. Names are case-sensitive. A `Text` has `{owner,key,args?}`; a `Form` has `{plugin,formId}`. IDs must belong to the pack or an authorized dependency. Use camelCase for manifests and definitions and snake_case for graph actions and their data.

`?` 表示可省略，`[]` 表示数组。JSON 大小写敏感，名称中不要写入问号。带冒号的完整 ID 必须属于本包或获准依赖。`Text` 为 `{owner,key,args?}`；`Form` 为 `{plugin,formId}`。结构示例见 [样本目录](samples/)。

## 声明与规则

| 对象 | 字段 |
|---|---|
| manifest | id, version, schemaVersion, frameworkApi, defaultLocale, locales, title?, description?, author?, dependencies[]?, definitions[]?, graphs[]?, resources[]?, hooks[]?, triggers[]?, story? |
| story | compatibleSaves[]?, optional[]?, exports[]?, rules?, pools?, progress[]?, endings[]?, variedPersonalities[]?, testCaptions[]?, visitorProfiles?, traits?, records?, pacing? |
| rule | requires?, action?, meeting?, fromEvent?, weights[]?, variants[]?, reveal?, onWitness[]?, outcomes?, onInterrupt?, finishOnInterrupt[]?, interaction?, schedule? |
| record | kind, labels?, source?, confidence?, ttlHours?, intensity? |
| trait | base, spread?, overrides? |
| pacing | minHours?, actorHours?, dailyLimit? |
| schedule | everyHours, windowHours, offsetHours?, venues[]? |
| condition 0.4 | hours, weekday, interior, combat, weather, skill, evidence, trait, intensity, after |
| pool | events[], requires, factor, cooldownHours, limit?, avoidRepeat? |
| meeting | appointmentHours[2], crossCellHours, durationHours, greeting, arrival, departure, reuseActor |
| change | key, value, scope?；`outcomes` 和 `onInterrupt` 是名称到 change 数组的映射 |
| variant / weight | requires, texts（节点到语言键的映射） / requires, factor |
| condition | all, any, not, state, completed, known, witnessed, result, lastDecision, location, stage, pairStage, meetings, trustBelow, familiarity, attraction，每次选一个，见 [04](04-Conditions.md) |

`variedPersonalities` 中的性格 ID 会按人物种子调整主动性、谨慎度和陪伴需求增速。`testCaptions` 固定五个语言键，顺序为到场、回答、演出中两条字幕、结束。供 F8 测试，普通包无需声明。

## 定义文件 schemaVersion 2

每项均含 `id` 和以下 `type`。字段含义、单位及限制见 [03](03-Actors.md)、[05](05-Events.md)。

| type | 其余字段 |
|---|---|
| eligibility | sex?, anyOf[]?, references[]? |
| personality | growth（需求到倍率，0–100）, initiative, caution（后两项 0–100） |
| rivalTemplate | name:Text, actorBases:Form[], match:{adult,sex?,races[]?,voiceTypes[]?}, outfit:Form[]?, locations[]?, initiative, shareable |
| textPool | entries[]：{id,weight,text:Text}，ID 唯一，权重正整数 |
| eventPrototype | eligibility, initialPersonality?, category, importance, conditions, rival?, weight, cooldownHours, initiator, onOccurrence, presentation, replaces?, priority? |
| scriptedEvent | eligibility, category, importance, sourceEvent?, maxStage?, requiresExperience[]?, oncePerSource?, oncePerActor?, when, graph, outcomes, replaces?, priority? |

`conditions` 含 `absenceHours?`、`lastKnownLocation?`、`need?:{id,min}`、`minStage?`。`rival` 为 `{template,onUnavailable?}`。`onOccurrence` 为 `{fact,familiarityDelta}`；`presentation` 为 `{type:"core:read_clue",when:"subject_nearby",textPool,onRead}`。`fact` 与 `onRead` 用本包 ID。`replaces` 指向依赖包的同类型定义，同一替换目标按优先级选择。

`scriptedEvent.outcomes` 每个结果可为 `{}`，或使用下列字段。与 manifest 中同名的剧情变量映射分开。

| 字段 | 限制 |
|---|---|
| decision, choice | 决定名、自定义选项 ID；decision、intervention 或 recovery 要求实际选项匹配，未写 choice 默认使用终点名。`explicit_ignore` 额外降低忠诚 |
| knowledge | `confirmed` 或 `unchanged` |
| retryHours | 大于 0；单独使用，不提交结果或剧情变更 |
| intervention, recovery | 0–100；干预只用于有来源的脚本 |
| needDelta | 需求到整数变化量，−100 至 100 |
| mode, stage | 均要求 decision；模式 `secret forgive broken open share`，阶段 1–6。修改共享关系，请慎用 |

## 资源文件 schemaVersion 1

每项含 `id,type,lifetime,recreateIfMissing?`，生命周期 `scene`、`event`、`persistent`。`npc` 加 `template:Form,name:Text,outfit:Form[]?`；`item` 加 `template:Form,quantity`；`note` 加 `title:Text,body:Text,displayName:Text?,itemTemplate:Form?`。长期资源不应依赖清理事件来撤销世界变更。

## 场景动作

图 `{id,entry,nodes[]}`，节点 `{id,action:{type,data},next?,on_error?}`。下表为 `data`，宿主可用性与条件见 [07](07-Scenes.md)。

| type | data |
|---|---|
| bind_actor / bind_ref | slot, reference?, allow_other_cell? / slot, reference |
| bind_guest / bind_cast | slot, candidates[] / roles:{slot:[references]} |
| stage | actor_slot, cue, target_slot? |
| reserve_actor / release_actor | actor_slot |
| branch | predicate, if_true, if_false |
| wait_until / wait_for_observation | predicate, timeout_hours / observation, timeout_hours? |
| delay / notify | game_hours / text:Text |
| message_box | title:Text, body:Text, choices[]:{id,text:Text}, timeout_hours |
| dialogue_line | actor_slot, text:Text, target_actor_slot?, duration_seconds?, presentation?（dialogue_overlay 或 notification） |
| move_within_cell | actor_slot, target_slot · alpha3：本场临时或本包永久 NPC / scene or pack-owned persistent NPC |
| request_travel | actor_slot, target_slot, operation_slot, radius?（1–4096）, max_z?（1–120）, timeout_seconds?（1–1800） |
| wait_operation | operation_slot, status, timeout_hours；旅行通常等 completed，演出等 running 再等 ended |
| request_sex_lab_scene / stop_owned_sex_lab_scene | scene, actor_slots[], operation_slot / operation_slot |
| place_resource | definition, slot, target_slot |
| quest_npc (0.5.0-alpha2) | id, slot, target?, allow_other_cell? · [永久任务 NPC / Persistent NPCs](API-0.5.md) |
| encounter (alpha4) | attackers[], defender, hits, health, seconds, protect, count_blocked?, require_all? |
| quest_signal (alpha5) | signal · 触发本包 `signal.ID` 规则 / dispatch a local `signal.ID` rule |
| inventory (alpha6) | actor_slot, item, mode (`give`, `check`, `take`), count |
| position (alpha6) | actor_slot, target_slot, x, y |
| parallel (alpha7) | lanes[]:{actor_slot,cue,target_slot?}, radius, max_z, seconds · [示例与限制 / Examples and limits](Scenes-0.5.md) |
| commit_state | changes 字符串表，键以 `profile:` 开头，限非 scriptedEvent 图 |
| end | result |

## English usage notes

* `story.variedPersonalities` varies initiative, caution and companionship growth by actor. `testCaptions` provides exactly five localized lines for developer tests. A pool chooses event prototypes; its limit, cooldown and repeat control operate per actor.
* `meeting.appointmentHours` contains lead times for guest and subject initiation, respectively. Add `crossCellHours` when the last and destination cells are known and different. Lead and crossing times allow 0–720 simulated hours; `durationHours` is 0.01–720. `arrival` and `departure` request travel. `reuseActor` preserves the live guest only at an immediate handoff. `fromEvent` recalls the last guest for the same actor and event ID. `variants` select the first matching locale-key map for dialogue nodes.
* `eventPrototype.conditions` supports `absenceHours`, `lastKnownLocation`, `need:{id,min}` and `minStage`. `onOccurrence` contains `fact` and `familiarityDelta`. `presentation` uses `core:read_clue`, `subject_nearby`, `textPool` and `onRead`. `replaces` points to a definition of the same type in a dependency.
* Script outcomes can use `decision`, `choice`, `knowledge` (`confirmed` or `unchanged`), `intervention`, `recovery`, `needDelta`, `mode` and `stage`. Intervention requires a source event. Recovery and intervention accept 0–100. Need deltas are integers from −100 to 100. Changing shared mode or stage requires a decision. `retryHours` defers the event without committing changes.
* Schema 1 resource files define `npc`, `item` or `note` with a lifetime of `scene`, `event` or `persistent`. Skyrim supports scene NPCs and scene/persistent notes via `place_resource`, and persistent NPCs via `quest_npc` since alpha2. Use the quest effect `{"dismissNpc":"localId"}` for removal.
* alpha3: `quest.roles.guard.npc` 填本包 NPC 资源的局部 ID，动作使用 `role:guard`。 / Set `quest.roles.guard.npc` to the local NPC resource ID and use `role:guard` in `bind_actor.reference`. See [绑定人物 / Bind role](API-0.5.md).
* Use `reserve_actor` before staging. Dialogue lasts 0.5–60 seconds. Travel radius is 1–4096, vertical tolerance 1–120 and timeout 1–1800 seconds. Wait for the matching operation receipt. `commit_state` is reserved for legacy graphs. End every path explicitly.
