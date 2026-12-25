# 06 · 长线剧情、多结局与中断

完整实例：[规则](samples/demo.mystery/manifest.json) · [定义](samples/demo.mystery/events.json) · [选择图](samples/demo.mystery/chooseScene.json)。

1. `search` 结算为 `done`，规则 `outcomes.done` 将 `demo.mystery:stage` 写为 `found`。每条写入由 `key`、`value`、可选 `scope` 组成。每组最多 32 条，值为 1–128 字节字符串，只能写自己包的键。未写入即初始状态。
2. `choose` 要求 `found` 且完成 `search` 或 `retry`。图终点 `yes` / `no` 分别将阶段改为 `return` / `keep`。关闭选项走延后，不写阶段。
3. 结局拆成两个独立事件。完成任一后把人物阶段改为 `end`，同时将全局同名变量写为所选结局。其他事件可用这些值改变权重、继续新篇或停止原线。若需永久终止，给入口也加条件排除 `end`。多条并行故事用不同键。
4. `progress` 和 `endings` 分别列出可公开的事件 ID。F8 统计本存档中至少一个目标完成过的不同 ID 数。不要用一个事件的两个结果充当两个计数项。没有声明就不显示。

### 意外中断

`onInterrupt` 将原因映射到写入数组。默认继续已有重试或断点策略。`finishOnInterrupt` 是其中一部分原因的数组：命中即移除当前待办，不记完成，不再从断点重试。示例的 `cancelled` 解锁 `retry`。不同后续事件仍需声明各自的 `requires`。

* `actorUnavailable`：到期目标失效、地点不符或进场目标不可用。到期无效的预约总会取消。
* `combat`、`playerLeft`、`timeout`、`travelFailed`：进场期间的战斗、换区、会面窗口过期、旅行失败；目标持续离开也会触发 `playerLeft`。
* `failed`：图失败或出现故障后走重试结果。`cancelled`：普通场景取消。关闭内容包时不执行已禁用包的写入。

优先使用当前脚本的处理器，找不到再查来源原型。上述原因有具体检测范围；弹窗关闭、图内可恢复错误请用 `on_error` 明确分支。存档加载本身不触发中断。

## English · Branches, endings and interruptions

Follow [demo.mystery](samples/demo.mystery/manifest.json). The `done` outcome of `search` writes `found` to `demo.mystery:stage`. A change has a local namespaced `key`, a string `value` of 1–128 bytes and optional `scope`. Each list permits up to 32 changes. An unwritten key starts unset.

`choose` requires `found` and completion of `search` or `retry`. Results `yes` and `no` set `return` and `keep` respectively. Closing the dialog defers the choice. Each ending has its own event. It sets the actor's stage to `end` and publishes the chosen ending globally. Exclude `end` at entry to close the story permanently. Use separate keys for concurrent stories.

`progress` and `endings` list public event IDs. F8 counts distinct IDs completed by at least one subject in this save. To count two endings separately, assign each an event ID.

Map interruption reasons to changes in `onInterrupt`. A reason listed in `finishOnInterrupt` removes the pending event without completion or checkpoint retry. For example, `cancelled` can unlock a separate retry event. Otherwise the standard retry policy applies. The current script takes precedence over its source prototype.

* `actorUnavailable`: invalid subject or destination at the deadline, or unavailable arrival target. Invalid appointments are cancelled.
* `combat`, `playerLeft`, `timeout`, `travelFailed`: combat, zone change or persistent absence, elapsed meeting window, or travel failure.
* `failed`, `cancelled`: graph failure or retry after a fault, or ordinary cancellation. Disabled packs do not write state.

Use `on_error` inside the graph for closed dialogs and recoverable errors. Loading a save does not itself count as an interruption.
