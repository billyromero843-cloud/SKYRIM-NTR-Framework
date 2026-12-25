# 游戏动作扩展 / Scene actions · API 0.5

使用与动作版本配套或更新的框架、编辑器和 packcheck。保留 `schemaVersion:2`、`frameworkApi:"^0.5.0"`。旧包可继续使用。请先在独立测试档运行。

Use the matching or newer framework, editor and packcheck. Keep schema 2 and `^0.5.0`. Test on a separate save.

## alpha4 · 战斗和属性 / Combat and stats

导入 `quest-editor/drill.quest.json`。在远离路人的空地通过 F8 启动。先生成教官和两名学徒，再加「战斗并按条件停战」。防守方选教官，攻击方选两名学徒。受击填 5，生命填 30，关闭「需满足全部条件」。任一达标后等全员脱战再执行下一步，可接对白或有玩家确认的可选演出。关闭适配器也要处理 `unavailable`。只有本场生成的临时 NPC 可以攻击，防守方可以是玩家、已加载的成年人物或生成角色。使用实际战斗 AI，可能招来守卫、造成伤害或改变其他游戏状态。不要在演练中存档。

Import `quest-editor/drill.quest.json`. Use F8 in an empty clearing. Spawn the instructor and two students first. In **Fight until condition** select the instructor as defender and the students as attackers. Stop at 5 hits OR 30% health. Only after everyone disengages do later steps run, e.g. dialogue or an optional scene with player confirmation. Handle `unavailable` when the adapter is off. Attackers must be temporary actors from this scene; the defender may be the player, another loaded adult or a spawned actor. Real combat can attract guards, cause damage and affect the world. Avoid saving during a drill.

- `encounter`: `attackers` 1–5 个不同人物槽、`defender` 1 个；`hits` 0–1000、`health` 0–100，0 关闭，至少开启一个。`require_all` 全部满足；`count_blocked` 计入格挡。只数指定攻击者对防守方的 `TESHitEvent`，法术多段可多计，非实际伤害量。`seconds` 1–600 现实秒。`protect` 临时设置 NPC 实例的必要标记，不改基础模板、玩家或阵营。原有标记保留。不会阻止脚本强杀。
- `encounter`: 1–5 distinct attacker slots, one defender. `hits` 0–1000 and `health` 0–100 (zero disables, enable at least one), `require_all` combines by AND, `count_blocked` includes blocks. Counts matching TESHitEvents, including multiple spell impacts, without inferring damage. `seconds` 1–600 wall seconds. `protect` temporarily sets the essential flag on NPC instances, preserving existing flags. No player, faction or base edits. Scripted kills can bypass protection.
- `battle:condition` 达标继续 / continues. `victory` 攻击方全部倒下 / all attackers down; `defeat` 防守方倒下 / defender down; `timeout`, `escaped` 离开区域 / left area, `interrupted` 未开战或外部干扰 / no engagement or interference. These end the editor scene with the corresponding result. 无法确认脱战走 `failed` / disengagement failure takes the error path. 不干预对外战斗 / unrelated targets prevent forced disengagement.
- 「等待人物属性」/ **Wait for actor stat**: `wait_until` with `stat:slot:health:ge:50` 等待生命至少 50% / wait for at least 50% health. 可用 / supports `health`, `magicka`, `stamina`, `ge` ≥, `le` ≤, 0–100, timeout in game hours.

## alpha5 · 分支与子场景 / Branches and subscenes

导入 `crossroads.quest.json`。先建 `describe`，再在 `route` 调用。二选一的 A 继续，B 跳到 `bank`。两路各自给 `ridge` 赋值，上山路线用「跳转」越过沿河路线，在 `report` 汇合。子场景读 `ridge` 决定对白，回到主场景后 `visits + 1`。先添加后面的「跳转标记」，再回头选择目标。`when` 条件为假时跳转。`waitExpr` 填 `!world.combat`，以游戏小时超时。`assign` 用已声明变量路径和表达式，遵守类型和 `change.ID` 规则；已执行的赋值不会因后续失败撤销。

Import `crossroads.quest.json`. Create `describe` before calling it in `route`. Choice A continues; B jumps to `bank`. Each sets `ridge`; the first arm jumps over the second to `report`. The child reads `ridge`, speaks and returns before `visits + 1`. Add later labels first, then select them. `when` jumps on false. `waitExpr` takes e.g. `!world.combat` and a timeout in game hours. `assign` uses a declared path and typed expression, firing normal change rules. Completed writes survive later failures.

只允许向前跳，不能跳过生成。子场景在导出时展开，共享变量；把生成步骤留在主场景。最多 8 层、展开后 128 步，禁止递归。子场景的异常结果从主场景发出。`assign` 编译为 `quest_signal` 和本包的自动规则，占用 256 条规则限额。

Jumps go forward and cannot bypass spawning. Subscenes expand at export, share variables and propagate early exits to the caller. Spawn in the caller. Limit: eight levels, 128 expanded steps, no recursion. `assign` compiles to `quest_signal` and a local rule counted toward the 256-rule limit.

## alpha6 · 调度与物品 / Direction and inventory

导入 `payday.quest.json`，在空地测试：守夜人移动到玩家世界坐标偏移 (150,120) 的地面，等待、转身、说话、恢复 AI，然后发放 10 金币并检查背包。测试会实际改动存档中的物品。若中途读档或失败，先检查物品数量再决定是否重试。

Import `payday.quest.json` in a clearing. The guard moves to ground at world offset (150,120) from the player, waits, turns, speaks, resumes AI, gives 10 gold and checks inventory. Items are real changes; verify the count before retrying after an interruption.

- `position`：本包生成的 NPC，同区锚点 `target_slot`，整数 `x,y` 各 ±600，检测地面和障碍。`cell:slot:Plugin.esm:001234` 等待具体 CELL 记录，需换成实际插件内 ID。/ Move an owned NPC near a same-cell anchor with integer world-axis offsets ±600. Ground and clearance checks apply. For exact cell waits, replace the example with a real CELL record.
- `stage`：先 `reserve_actor`。`hold` 使用临时等待包，`resume` 重新评估 AI，`draw/sheathe` 拔收武器，`wave/clap/stopIdle` 请求动画图动作，`clearLook` 清除本场注视。`sit` 使用附近 140 内可用座椅和本场临时 NPC。指令请求成功不保证动画完成，受骨架和 AI 覆盖影响。/ Reserve first. Hold and resume control the AI package, draw and sheathe control weapons, wave/clap/stopIdle request animation graph events, clearLook releases gaze. Sit requires a temporary actor and a usable chair within 140 units. Cue acceptance cannot confirm playback.
- `inventory`：`actor_slot`、`item`（插件:基础 ID）、`mode` 为 `check/give/take`，`count` 1–1000。检查至少持有指定数量，不足走错误路径。支持杂物、药剂、材料、武器、护甲、弹药；增减拒绝战斗和已识别任务物品；不移除穿戴、收藏和带额外数据的物品。操作独立生效，后续失败不回滚。/ Check at least the given count, add or remove 1–1000 of a base item. Supports misc, potions, ingredients, weapons, armor and ammo. Transfers reject combat and identified quest entries. Removal rejects worn, favorited and customized stacks. Changes are not transactional across steps.

## alpha7 · 分支流程图与并行 / Flowchart and parallel actions

导入 `quest-editor/rally.quest.json`，打开「游戏动作 → 分支流程图」。点击节点定位参数。向下箭头表示继续，金色线表示跳转。点击「连线」再选后面的标记即可修改目标。子场景按钮可直接进入，结果按钮打开或创建后续规则。编辑器保留步骤列表和撤销。条件、等待、赋值都可以展开选择器，选择字段和操作，再点「应用到这一步」。例如选择 `visits`、增加、1。「人物属性分支」条件不满足时跳转，不等待。

Import `quest-editor/rally.quest.json` and open **Game actions → Flowchart**. Click nodes to edit them. Follow downward arrows to continue and gold arrows to jump. Choose **Connect** and click a later label to change a destination. Open a subscene or a result rule from the chart. Step list and undo remain available. For conditions, waits or assignments, expand the builder, select a field and operation, then **Apply to step**. For example: `visits`, Increase, 1. **Branch on actor stat** jumps immediately on false.

《山口集结》需要旅行适配器。空地上启动，东西两名斥候一起走向玩家。只有两人都到达才发出转身和注视指令。选「听取汇报」播放对白；选「让他们归队」跳到 `home`。两条路线都释放控制、回收临时 NPC。过早停用包会取消并行组。在另一份测试档验证离区、寻路失败和读档；确认无残留 NPC 后再试。

**Rally at the Pass** requires the travel adapter. Start in a clearing. Both scouts approach at once. After both arrive, one turns and the other looks at the speaker. Listen for dialogue or dismiss them to jump to `home`. Both paths release control and remove the temporary actors. Disabling the pack cancels the group. Use a separate test save to check cell transitions, path failures and loading. Verify cleanup before retrying.

```json
{"type":"parallel","data":{"radius":180,"max_z":100,"seconds":90,"lanes":[
  {"actor_slot":"west","cue":"travel","target_slot":"destination"},
  {"actor_slot":"east","cue":"look","target_slot":"west"}
]}}
```

- `parallel`：先绑定并预留 2–5 个不同 NPC。`travel` 目标为引用槽，最多两路；`face/look` 目标为人物槽。`hold/resume/draw/sheathe/wave/clap/stopIdle/clearLook` 无目标，编辑器限任务 NPC。共用半径 1–4096、高差 1–120、现实秒 1–1800。一次更新内提交，动作以接受为准，寻路等全部 `completed`，总等待另有 24 游戏小时上限。
- Bind and reserve 2–5 distinct NPCs. Up to two `travel` lanes target reference slots. `face/look` target actor slots. The other cues listed above take no target and use spawned NPCs in the editor. Shared radius 1–4096, vertical tolerance 1–120, timeout 1–1800 wall seconds. Submit in one update. Cues finish on acceptance; all travel requests must report `completed` within an additional 24-game-hour limit.
- 单路失败会请求取消未完成的寻路并释放该组控制。异常走 `on_error`，编辑器默认确认提示后派发 `scene.ID.failed`。适配器不可用走 `unavailable`。`release_actor` 可提前解除注视、等待和演出控制，不删除人物。已完成的位移、伤害、物品和变量不会回滚。
- A lane failure requests cancellation of unfinished travel and releases the group. Errors follow `on_error`; the editor sends `scene.ID.failed` after acknowledgement. Missing adapters route to `unavailable`. Use `release_actor` to end direction early without deleting the NPC. Completed movement, damage, inventory changes and variable writes persist.
- 请用配套版本保存和读取。alpha7 读到进行中的战斗或并行等待时走错误路径，不重新开战或重新发起这组寻路。临时状态按存档中的引用和基础 ID 重新确认后尝试清理。不要在战斗期间覆盖原有存档。
- Use matching versions for saving and loading. An alpha7 checkpoint interrupted during combat or parallel travel takes the error path without restarting the operation. Recovery checks remapped references and base IDs before attempting cleanup. Keep a separate pre-combat save.
