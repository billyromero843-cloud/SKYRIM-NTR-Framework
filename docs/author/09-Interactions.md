# 09 · F8 主动交互与目击

从 [调查事件](samples/demo.investigate/events.json) 和 [对应规则](samples/demo.investigate/manifest.json) 开始。独立脚本设置 `when:"player"`，同 ID 规则中 `action` 填按钮语言键。每次打开页面和提交时均检查目标、开关、前置条件和待办。按钮按人物显示；选择后关闭 F8，让前台调度执行。`oncePerActor:false` 允许重复主动使用。一次性按钮受手动重置与自动重复控制。

* 人物应在近距离（600 单位内）且存在有效快照。已排队的阻塞事件需先处理。离开后再靠近，页面会随快照更新。最多列出 48 项操作和 16 项已知待办线索。
* 从 alpha7 起，已开始的事件及同一会面复用访客的紧接脚本可在 1400 单位内继续。目标须留在原 Cell、引用一致且 3D 已加载。这个范围不解锁新行动，也不扩大目击范围。普通对白阶段连续 20 次更新未通过检查会触发 `playerLeft`；进场寻路和外部演出另有生命周期检查。
* 先用玩家行动的 `outcomes` 写入 `plan=share`，再在原型规则用 `reveal` 判断该状态，就能提前公开预约的剩余模拟小时与目的地 Cell 编号。未知地点显示 `?`。通过 `weights` 提高对应会面的相对机会，仍需满足其他调度条件。
* `onWitness` 写入状态。现场有本事件的访客引用，双方均在玩家同一 Cell、各距玩家不超过 600、均通过游戏视线检测，连续采样跨度至少 1.5 秒才记一次。`rival:witnessed` 判断当前事件；条件 `witnessed` 判断该目标是否目击过对应原型。它们与作者主动确认 `knowledge` 分开。
* 现场干预使用会面后续脚本中的选择框，在对应 `outcomes` 写 `decision` 和 `intervention`。该值是 0–100 的基础成功参数，实际受强度、熟悉度修正。暂时观察可只写状态；希望保留原待办时用 `retryHours`。脚本排队后才发生的目击，应使用图内谓词。

官方「同行之后」可询问行程、约定通知或暂时观察，并在确认、目击或错过会面后追问。追问面向已登记目标，不会常驻生成第三方。F8 不会强制将远处 NPC 拉到现场。

## English · F8 actions and witnessing

Start with [demo.investigate](samples/demo.investigate/manifest.json). Set the standalone script's `when` to `player` and its matching rule's `action` to a localized button key. F8 checks eligibility, settings, conditions and pending events when listing and submitting actions. Choose an action by subject, then close F8. `oncePerActor:false` allows repeat use. One-shot actions respect rearming and automatic repeat settings.

* Start within 600 units of a sampled subject. Resolve blocking events first. The page lists up to 48 actions and 16 known pending clues.
* An active scene or immediate same-guest handoff can continue within 1,400 units if the same reference stays loaded in the original cell. During ordinary dialogue, 20 consecutive failed checks trigger `playerLeft`. Arrival and external scenes have separate checks.
* Write a state such as `plan=share` and test it in `reveal` to disclose time remaining and the destination cell. `?` means unknown. Weights only change the relative chance among eligible meetings.
* `onWitness` fires once when both participants are in the player's cell, within 600 units each and in line of sight for at least 1.5 seconds. Test the current event with `rival:witnessed` and past meetings with `witnessed`. Confirmed knowledge is separate.
* A follow-up choice can write `decision` and `intervention`. The 0–100 intervention parameter is adjusted by strength and familiarity. Use a state change for observation or `retryHours` alone to retain the pending event. Test discoveries made after queueing in the graph.

The included relationship pack offers itinerary questions, notifications, observation and follow-up questions. These target registered actors. F8 does not teleport distant NPCs to the player.
