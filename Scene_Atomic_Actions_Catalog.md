# 场景原子动作目录 v0.1

> 当前可用动作 / Implemented actions: [API 0.4.0](docs/author/API-Reference.md) · [场景图 / Scene graphs](docs/author/07-Scenes.md) · [演出与角色 / Staging and cast](docs/author/API-0.4.md).

**状态：设计清单，非已实现 API。** 先用它确定内容作者能组合什么，再据此实现 Rust 节点及 Skyrim 适配器。这里的「所有」指框架承诺支持的创作能力，不是把 Skyrim 或外部 SDK 的每个函数暴露给 JSON。框架可以新增节点，扩展作者也可注册自己的命名空间。内容包用 JSON、ESP/ESL、Papyrus 或原生扩展接入的方式不变。

## 1. 区分四种接口

| 种类 | 责任 | 例子 |
|---|---|---|
| 观察信号 | 游戏或宿主报告发生了什么；用于触发规则和等待，不改变游戏 | `core:actor.cell_changed` |
| 谓词 | 对当前快照作判断，不改变状态、不等待 | `core:actor_in_cell` |
| 原子节点 | 绑定、分支、等待，或发出一个具有明确结果的操作 | `core:request_travel` |
| 子图 | 用原子节点封装常用流程；作者可以直接复用，也可以拆开自定义 | `travel_then_talk` |

同一概念可有三个入口。例如进入 Cell：`actor.cell_changed` 是发生过的信号，`actor_in_cell` 是当前判断，`request_travel` 是主动行为。作者通常应等当前条件满足，而不只等事件，因为 NPC 可能在开始等待前就已经抵达。

以下表格中的 **首批** 是设计锁定后优先实现的离线或游戏验证路径；**候选** 仍需核对游戏接口或实现成本；**前置** 表示需要外部能力。除 ID 外，表中参数与结果是语义约定，不是最终 JSON 字段拼写。

## 2. 观察信号与谓词

| 类别 | 信号 / 观察来源 | 可供作者判断的谓词 |
|---|---|---|
| 角色与位置 | `actor.cell_changed`、`actor.location_changed`；玩家也是角色，但用显式 `player` 槽位筛选 | `actor_exists`、`actor_loaded`、`actor_in_cell`、`actor_in_location`、`actors_within_distance`、`actor_near_marker` |
| 关系与追踪 | `actor.tracking_changed`、`actor.relationship_changed`（框架派生） | `actor_tracked`、`actor_has_tag`、`relationship_matches` |
| 角色可用性 | 受支持的战斗、死亡、卸载信号；其余可由宿主快照查询 | `actor_available`、`actor_in_combat`、`actor_alive` |
| 对话与输入 | 有来源的对话开始/结束；框架控件返回、选择提交 | `ui_available`、`choice_equals` |
| 时间与世界 | 游戏时间到期、受支持的任务阶段变化、已注册扩展信号 | `game_time_in_range`、`quest_stage_matches`、`capability_available` |
| 框架历史 | 事件或结算提交、角色阶段变化、图执行结果 | `field_matches`、`cooldown_ready`、`fact_exists`、`player_knows` |

这些是**候选信号和谓词**，不承诺 Skyrim 对每个信号都提供直接回调。例如远处 NPC 的 Cell 变化必须验证观察覆盖范围；没有观察数据要区分 `unknown` 和 `false`。适配层可做受预算限制、面向活跃角色的补查，不能假设能实时观察全图，也不靠逐 NPC Papyrus 高频轮询。存档读取、首次快照、真正的 Cell 转移应是不同来源，避免读档误触发。

## 3. 原子节点目录

### 3.1 流程、绑定和时间（Rust 核心）

| 节点 ID | 主要输入 | 结果 / 说明 | 批次 |
|---|---|---|---|
| `core:bind_actor` | 槽位、来源（玩家 / 具名引用 / 候选查询）、选择规则、排除槽位 | 返回角色引用或 `no_match`；已绑定角色不会在后续步骤隐式换人 | 首批 |
| `core:bind_ref` | 槽位、资源标识或上下文引用、预期类型 | 返回 Cell、Location、Marker 或其他指定类型引用；区分未安装、未找到和类型不符 | 首批 |
| `core:branch` | 类型化谓词 | `true` / `false` / `unknown`；可按规则将未知转为跳过 | 首批 |
| `core:wait_until` | 当前条件、唤醒信号、截止时间 | 先检查当前状态，再等待；`matched` / `timeout` / `invalidated` | 首批 |
| `core:delay` | 时长、时钟类型 | 游戏时钟或活动实时长；等待、快速旅行和暂停是否计时取决于所选时钟 | 首批 |
| `core:call_graph` | 子图 ID、输入槽位映射、输出映射 | 返回子图结果；验证输出并限制调用深度 | 候选 |
| `core:end` | 结果或输出 | 结束当前图；不结束角色生命周期 | 首批 |
| `core:reserve_actor` / `core:release_actor` | 已绑定演员、场景实例 | 申请或释放占用；拒绝抢占其他任务。图终止时框架兜底释放 | 首批 |

### 3.2 对话、文本和提示（Rust 编排 + UI / 游戏适配）

| 节点 ID | 主要输入 | 结果 / 说明 | 批次 |
|---|---|---|---|
| `core:notify` | `TextRef` | 提交非模态短通知，不退回玩家选择 | 首批 |
| `core:message_box` | 标题和正文 `TextRef`、按钮 ID 和标签 | 异步返回按钮 ID / `dismissed` / `unavailable`；关闭不视为同意，也不用显示顺序当按钮 ID | 首批 |
| `core:dialogue_line` | 说话人槽位、台词 `TextRef`、呈现方式 | 播放一行，报告完成或中断；字幕、气泡等具体验证后公布 | 首批先验证文本 |
| `core:present_choices` | 提示、选项 ID、文本和可用条件 | 返回显式选择或取消；执行前复核条件 | 首批 |
| `core:play_voice_asset` | 说话人、音频资源、可选字幕引用 | 播放作者提供的音频，处理缺资源、打断、声音与字幕同步 | 候选 |
| `skyrim:start_native_dialogue` | 内容包提供的原生对白入口、角色 | 宿主原生模式；验证有哪些入口可可靠打开及接收结束结果 | 候选 |

`message_box` 表达的是交互语义，先验证由 Magelight 渲染模态对话框；不会因为节点名就承诺能够把动态 JSON 台词直接塞进原生 Topic/INFO 或创建原生 `Message` 记录。原生对白走作者提供的游戏资产和适配能力，框架自有对白继续由 JSON 文本引用提供。前端和宿主丢失焦点或读档时，需要交还控制，不能把界面关闭伪装成分支选中。

### 3.3 NPC 行为、移动与演出（Skyrim 适配）

| 节点 ID | 主要输入 | 结果 / 说明 | 批次 |
|---|---|---|---|
| `skyrim:request_travel` | 演员、Marker 或固定目标、可选行为策略 | 接受后返回操作 ID；到达另由 `wait_until` 检查位置；不可达、临时不可用与取消分别报告 | 首批验证 |
| `skyrim:teleport_actor` | 演员、固定目标、明确的传送策略 | 宿主完成后复核位置；显式选用，不作走路失败的默认回退 | 候选 |
| `skyrim:set_facing` | 演员、目标演员或目标方向 | 朝向请求结果；必要时区分已发出和已生效 | 候选 |
| `skyrim:play_idle` | 演员、已注册 Idle 资源 | 播放普通动作，报告完成或发出失败；完成检测取决于宿主能力 | 候选 |
| `skyrim:interact_ref` | 演员、目标引用、受支持的互动类型 | 使用椅子、门等作者指定对象；各互动类型分别验证，不开放任意引用激活 | 候选 |
| `skyrim:start_native_scene` | 已注册 Quest/Scene 资源、允许的演员映射 | 启动已制作的原生 Scene；内容包自行提供场景及其 Alias 约束，不承诺动态制造 CK 记录 | 候选 |
| `skyrim:stop_owned_operation` | 本实例发起的操作 ID | 取消该项操作并清理其临时行为；不能停止其他模组或任务的操作 | 首批验证 |
| `core:wait_operation` | 操作 ID、期望状态、截止时间 | 等待宿主结果。应先查已知结果，再订阅；不能把 accepted 当 completed | 首批 |

Cell/Location 用于匹配范围，Marker/固定引用用于精确目标。跨 Cell 寻路、未加载 NPC、原版任务优先级、取消后恢复原行为必须分别在 Skyrim 内验证；离线模拟只验证节点状态机。

### 3.4 外部演出前置（能力可选）

| 节点 ID（拟定） | 主要输入 | 结果 / 说明 | 批次 |
|---|---|---|---|
| `sexlab:request_scene` | 已绑定演员、已注册的场景配置 ID | 请求由 SexLab 管理的演出，返回操作 ID；能力缺失、演员无效、忙或拒绝走错误边。请求接受不等于开始或完成 | 已接入 Skyrim，待实机验收 |
| `sexlab:stop_owned_scene` | 本实例持有的操作 ID | 仅在 `capability:sexlab.stop_owned_scene` 为真时停止本框架发起且仍未结束的演出；重复停止幂等，不停止外部场景 | 已接入 Skyrim，待实机验收 |

场景图 JSON 使用 `request_sex_lab_scene`（`scene`、`actor_slots`、`operation_slot`）及 `stop_owned_sex_lab_scene`（`operation_slot`）。用 `branch` 的 `capability:sexlab` 选择前置或替代路径，并给请求加 `on_error` 处理个别请求失败。用 `wait_operation` 区分 `accepted`（请求已接收）、`running`（实际开始）和终态 `ended`、`completed`、`stopped`、`interrupted`、`failed`。当前 stock SexLab 的 AnimationEnd 不提供自然完成原因，所以适配层把匹配的已开始线程结束统一报告为 `ended`。这个状态表示生命周期结束，不代表玩家同意或自然播完。停止请求确认不等于 `stopped`。

SexLab 的 `AnimationStart_<Hook>` / `AnimationEnd_<Hook>` 事件用于识别实际开始和结束，C++ 同时校验唯一 Hook、线程 ID 与控制器发送者。`GetController(tid)` 可取得控制器，`sslThreadController.EndAnimation()` 发起结束；调用前必须再次验证唯一 Hook 与当前线程归属，不能仅按线程 ID 或演员停止。未安装、禁用或尚未探测到可用 API 时，能力为假，没有新增硬依赖。

### 3.5 记录与结算（Rust 核心）

| 节点 ID | 主要输入 | 结果 / 说明 | 批次 |
|---|---|---|---|
| `core:create_incident` | 角色、事件定义 ID、结构化事实 | 返回事件实例 ID；只在事件语义真正成立时记录。规则命中本身不是事实 | 候选 |
| `core:record_clue` | 事件实例、曝光或证据 ID、知情提高条件 | 追加可见记录；不把发现证据等同于玩家已回应 | 候选 |
| `core:record_response` | 事件实例、由界面或宿主明确提交的选项 ID | 保存玩家选择，不接受关闭界面或超时作为默许 | 候选 |
| `core:commit_state` | 对当前角色的类型化变更、提交操作 ID | 原子校验并提交，重复回执不重复写入；失败不部分应用 | 首批 |
| `core:mark_cooldown` | 规则或事件键、角色、时钟 | 在作者指定的提交时机标记；未开始、开始和完成可有不同冷却策略 | 候选 |

没有列为核心节点的任意脚本调用、无约束写 Quest stage、任意刷道具等功能，先由内容包自有资产或已注册扩展按需实现。以后若出现多个作者共享的实际需求，再升为公开节点。

## 4. 每个节点统一声明的字段

- **定义**：稳定类型 ID、契约版本、输入及输出 Schema、可用能力、是否等待、缺失依赖时的行为。图里的节点实例 ID 与类型 ID 分开。
- **执行结果**：同步节点返回成功或结构化错误；异步节点可返回操作 ID 并进入等待。统一结果至少包含成功、超时、取消、演员/引用失效、能力缺失；UI 额外允许玩家关闭。作者可绑定分支；未绑定的非成功结果终止当前图并清理资源。
- **所有权**：演员占用、UI 输入和临时 AI 操作归当前实例。取消、失败、新游戏或切换存档时清理自有资源，不改动不归本实例的行为。
- **保存和恢复**：保存稳定引用、节点实例、等待条件及已提交标记。宿主操作能重新识别才允许恢复；无法重连就走中断分支，不能在读档时盲目重放移动请求、弹窗或演出。
- **文本和扩展**：所有面向作者或玩家的描述、提示与按钮使用所属框架或包的文本键。第三方注册版本化节点契约，经框架接收结构化参数和结果；JSON 只引用已注册类型，不直接执行脚本。

## 5. 首条验证路径

1. 用模拟的 `actor.cell_changed` 注入「玩家进入客栈」。规则只启动符合条件的图，不立即改写角色状态。
2. `bind_actor` → `reserve_actor` → `bind_ref` → `branch`。已在 Marker 附近时跳过移动；否则 `request_travel` → `wait_until` 确认抵达。
3. `dialogue_line` → `message_box`（或 `present_choices`）→ 按选项决定是否 `commit_state` → `end`。演员缺失、移动超时、主动关闭分别走不同结果并释放占用。
4. 离线验证：已到达、先接受后到达、超时、演员被占用、取消、重复回执、读档中断。再分别在 Skyrim 验证位置快照/事件、移动和 UI；最后用前置能力验证原生或 SexLab 演出，不阻塞基础触发链路。

第一批可复用子图建议做「到指定位置并对话」和「显示信息并等待选择」。它们是原子动作的组合，作者仍可拆开修改，核心不识别客栈、具名角色或任何专属剧情。
