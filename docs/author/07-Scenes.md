# 07 · 场景图

一文件一张图：`id` 为本包完整 ID，`entry` 为起始节点局部 ID，`nodes` 是节点数组。节点含 `id`、`action:{type,data}`、可选 `next` 和 `on_error`。动作名和 data 字段用下划线。节点 ID 须唯一，所有跳转都要有目标，禁止不等待就反复执行的环路。

参照 [选择图](samples/demo.hello/helloScene.json)：`message_box` 的 `title`、`body`、每项 `text` 均为文本引用。`choices` 由非空唯一 `id` 和 `text` 组成。`timeout_hours` 必须为正。居中弹窗由框架负责，按钮按数组顺序排在底部。确认后 `next` 跳到 `branch`，用 `choice:选项ID` 判定；关闭或失败走 `on_error`。每个 `end.result` 对应一个 `scriptedEvent.outcomes` 键，不能多也不能少。

### 演出流程

先 `bind_actor` 绑定 `subject`，有现场访客时再绑定 `rival`。`dialogue_line` 指定 `actor_slot` 和文本，`target_actor_slot` 不能与说话人相同。默认字幕 4 秒，范围 0.5–60 秒。为绑定失败提供单人对白或线索路径。异步操作先请求再 `wait_operation`，一定要配置超时和错误分支。

`branch.predicate` 支持 `choice:ID`、`response:ID`、`stage:整数`（准确相等）、`rival:preview`、`rival:meeting`、`rival:venue`、`rival:witnessed`、`capability:travel`、`capability:sexlab`、`capability:sexlab.stop_owned_scene`、`sexlab:running`。`wait_until` 支持 `location:LOC_INN`、`location:subject:LOC_WORK`、`near:人物槽:引用槽:半径:高度差`。最后两个数可同时省略，默认 240、120。

`wait_for_observation` 可等待 `core:actor.cell_changed`、`core:actor.location_changed`、`core:operation.changed`、`core:message_box.closed`、`sexlab:scene_started`、`sexlab:scene_ended`。外部观察不能替代自有操作回执。可选演出先检查能力并保留跳过路径。

### 传统入口

Manifest 的 `triggers` 每项为 `{on,graph,oncePerSave?}`，`on` 只允许上述两个 actor 变化信号。载入后首个样本只建立基线。`hooks` 每项为 `{id,hook,mode,graph,priority?,oncePerActor?}`。`hook` 为 `core:actor.entered`、`core:response.committed`、`core:stage.changed`；`mode` 为 `observe`、`append` 或 `replace`，仅 entered 可 replace。图必须属于本包。一次性传统图以 `done` 作为成功终点。传统入口与 `story.rules` 的事件调度是两套入口，避免重复挂载。

## English · Scene graphs

Each file has a namespaced `id`, a local `entry` and a `nodes` array. Every node has a unique `id`, `action:{type,data}`, and optional `next` and `on_error`. Use snake_case for action names and fields. Every target must exist. Loops must wait.

In the [choice graph](samples/demo.hello/helloScene.json), `message_box` uses text references for `title`, `body` and each choice's `text`. Give each button a unique nonempty ID and set a positive `timeout_hours`. The displayed order matches the array. Continue to a branch testing `choice:<id>` and handle closure via `on_error`. The set of `end.result` values must equal the set of event outcomes.

Bind `subject`, then `rival` if present. A `dialogue_line` needs an `actor_slot`, text and optionally a distinct `target_actor_slot`. Duration defaults to four seconds (0.5–60). Provide fallback dialogue if binding fails. Follow asynchronous requests with `wait_operation`, a timeout and an error path. See [0.4](API-0.4.md) for guests, staging and skill checks.

Branches can test `choice:ID`, `response:ID`, exact `stage:N`, `rival:preview`, `rival:meeting`, `rival:venue`, `rival:witnessed`, `capability:travel`, `capability:sexlab`, `capability:sexlab.stop_owned_scene` and `sexlab:running`. For `wait_until` use `location:LOC_INN`, `location:subject:LOC_WORK` or `near:actorSlot:refSlot:radius:maxZ`. Omit both dimensions for defaults 240 and 120.

`wait_for_observation` accepts `core:actor.cell_changed`, `core:actor.location_changed`, `core:operation.changed`, `core:message_box.closed`, `sexlab:scene_started` and `sexlab:scene_ended`. Check capabilities, offer a skip path and wait for your own operation's receipt.

Legacy `triggers` take `{on,graph,oncePerSave?}` with either actor change signal. The first sample after load establishes a baseline. `hooks` take `{id,hook,mode,graph,priority?,oncePerActor?}`. The hook is `core:actor.entered`, `core:response.committed` or `core:stage.changed`. Modes are `observe`, `append` and, only for entered, `replace`. Use local graphs and `done` for one-shot success. Avoid also scheduling the same graph as a story event.
