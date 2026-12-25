# 04 · 条件表达式

规则的 `requires`、`reveal`，池的 `requires`，权重和对白变体的 `requires` 均接受一个条件对象。每个对象只写一个操作。参考 [旧桥分支](samples/demo.mystery/manifest.json) 和 [追问条件](samples/demo.investigate/manifest.json)。

| 条件 | 判断 |
|---|---|
| `{"all":[A,B]}` / `{"any":[A,B]}` / `{"not":A}` | 全部、任一、否定；A/B 替换成子对象。数组 1–64 项，根深度 0，最大深度 12 |
| `{"state":{"key":"demo.mystery:stage","value":"found","scope":"actor"}}` | 字符串相等；未设置时不匹配。作用域 `actor`（默认）、`pair`、`global` |
| `{"completed":"demo.mystery:search"}` | 同一目标已完成该脚本或原型，含可重复脚本 |
| `{"result":{"event":"demo.mystery:choose","value":"yes"}}` | 最后一次成功结算的终点 ID。原型对应最后一个后续脚本结果；无后续时为 `read` |
| `known` / `witnessed` | 值为事件 ID。前者来自 `knowledge:"confirmed"`，后者来自对原型会面的目击；阅读不等于确认 |
| `stage` / `pairStage` / `meetings` | 目标基础关系阶段、双方关系阶段、累计会面次数，均为大于等于。阶段 0–6 |
| `familiarity` / `attraction` / `trustBelow` | 前两者是双方的最低值，后者是目标信任严格小于阈值。0–100 |
| `lastDecision` | 双方上一次 `decision` 字符串，如 `ask`；与图终点 `result` 区分 |
| `location` | 上次采样的地点标签，见 [05](05-Events.md) |

筛选原型时使用 `fromEvent` 指定的人，未指定时按当前主要关系判断；新选出的访客不一定是主要关系。后续脚本和对白按实际会面对象判断。独立脚本可读取主要关系，不能写 `pair`。规则在排队时判断；同一会面准备后续脚本时尚未读取线索，依据刚发生的选择分支请放到场景图或下一个独立事件。跨包数据未授权或不可用时为未知；对未知取反仍不能解锁。

## English · Conditions

Use one operator per object in `requires`, `reveal`, pool gates, weights and dialogue variants. See [0.4 conditions](API-0.4.md) for world snapshots, skills, records and time.

| Operator | Meaning |
|---|---|
| `all`, `any`, `not` | All or any of 1–64 children, or negate one child. Maximum depth 12 from root depth 0. |
| `state` | Exact string match for `key` and `value`; `scope` defaults to `actor`, with `global` and `pair` also available. Unset keys do not match. |
| `completed`, `result` | Completion by this subject, or last successful result for `{event,value}`. A prototype records the last follow-up result or `read` when there is none. |
| `known`, `witnessed` | Confirmed knowledge or witnessed meeting, by event ID. Reading alone does not confirm a fact. |
| `stage`, `pairStage`, `meetings` | Minimum subject stage, pair stage or meeting count. Stages range from 0 to 6. |
| `familiarity`, `attraction`, `trustBelow` | Pair minimums or subject trust strictly below the threshold, on a 0–100 scale. |
| `lastDecision`, `location` | Last pair decision string or last sampled location tag. |

Prototypes use `fromEvent` or the primary relationship before guest selection. Follow-ups and dialogue use the actual guest. Standalone scripts can read the primary pair but cannot write pair state. Conditions run at queue time. For later choices use a graph branch or another event. Missing or unauthorized cross-pack data stays unknown under negation.
