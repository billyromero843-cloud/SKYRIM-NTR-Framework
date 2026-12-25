# 03｜内容包接口与完整示例

> 历史设计。当前接口见 [API 0.4.0](author/API-0.4.md) 与 [作者手册](author/README.md)。 / Historical design. Use the [current author handbook](author/README.md) for new content.

[索引](README.md) · [模拟](02-simulation.md) · [结算](04-persistence.md)

## 先选版本

| | 当前可用：API 0.1.0，清单 1 | 目标提案：API 0.2.0，清单 2 |
|---|---|---|
| 入口 | Hook、世界触发器、测试按钮 | 保留兼容读取器；增加素材、原型和固定剧情定义 |
| 完整样例 | [甲包](../examples/ntr.circle-alpha/manifest.json) 的 [入口图](../examples/ntr.circle-alpha/entry.json)、[回应图](../examples/ntr.circle-alpha/response.json)、[中文](../examples/ntr.circle-alpha/zh-CN.json)、[英文](../examples/ntr.circle-alpha/en-US.json) | [旅馆样包](samples/author.inn/manifest.json)，仅用于设计评审和未来契约测试 |
| `definitions` | `packages.rs:126–134` 只解析 JSON 值，不注册玩法语义 | 逐项强类型解析，校验引用后一次性注册 |
| 结算 | `commit_state` 写 Hook 的角色档案；观察 Hook 禁止写入 | 图返回结果，事件事务校验并写入关联实例 |

当前包应安装到 `Data/SKSE/Plugins/NTRFrameworkPacks/<包ID>/`。包只提供 JSON；依赖的游戏模板和适配能力由宿主校验。不要将下面的目标样包放进游戏目录，也不要只改清单版本来绕过校验。

当前离线检查（在项目根目录）：

```powershell
cargo run --locked --offline -p framework-skyrim --bin framework-skyrim -- check-pack examples/ntr.circle-alpha
```

这条命令会经 Cargo 构建旧实验库，**不要部署 Cargo 生成的同名 DLL**。离线成功只说明包可注册；场景能否找到角色、模板或游戏能力要在宿主检查。当前 `core:actor.entered` 支持 `observe/append/replace`，`core:response.committed` 和 `core:stage.changed` 只支持前两种。现有 `replace` 会压掉该次入圈的全部 `append`，请勿把它当作局部台词覆盖。

## 一个样包，三种创作入口

以下五个文件是完整 JSON，无注释、占位符或省略字段。均相对 `samples/author.inn/`。

| 文件 | 作者可以直接查看的内容 |
|---|---|
| [manifest.json](samples/author.inn/manifest.json) | ID、版本要求、定义文件、图和语言表 |
| [materials.json](samples/author.inn/materials.json) | 资格、性格、动态旅人、两条传闻 |
| [events.json](samples/author.inn/events.json) | 离场会面原型和独立手写后续的进入条件、结算映射 |
| [conversation.json](samples/author.inn/conversation.json) | 绑定、对白、选择、分支、回答、推迟和结束 |
| [zh-CN.json](samples/author.inn/zh-CN.json) | 所有可见文字，语言表继续使用格式 1 |

**作者选择**：只写素材时可省略图和事件，由声明依赖的包引用素材；只写原型可使用 `core:read_clue`；完全手写时声明 `scriptedEvent`、固定参与者、进入条件、图及每个结局，不要求先提供随机原型。样包把三者串起来，便于跟踪同一件事。固定剧情可独立使用 `when: subject_nearby` 和 `oncePerActor: true`，省略 `sourceEvent/oncePerSource/requiresExperience`；有来源时继承来源实例的参与者，不能临时重抽。

## 目标协议字段

### 清单与引用

- 目录名等于 `id`。`version` 为包版本，`frameworkApi` 为兼容范围，`schemaVersion` 为文件格式。旧包按旧协议验证；新运行时如支持旧 API，须走显式兼容适配，不能直接拿新版本号匹配旧包的 `<0.2.0`。
- `definitions`、`graphs`、`resources` 默认空数组；文件路径相对包根，拒绝绝对路径、越界、重复和不可读条目。依赖项为 `id/version`，按依赖顺序加载。禁用依赖时下游暂停，保留玩家开关。
- 全局标识 `包ID:局部ID`；声明只能写本包空间。引用只读本包、显式依赖及公开 `core:` 能力。局部节点、选择和池条目的 ID 只能在所属对象中使用。`TextRef` 由 `owner/key` 和可选 `args` 构成；默认语言必须完整，切换语言不重抽条目。
- 定义文件为 `schemaVersion/definitions[]`。顶层使用 camelCase，已有图节点的 `action.data` 继续用 snake_case。新协议未知字段报错并列出文件、JSON 路径和期望类型；有错误的包不得部分注册。

### 素材

| `type` | 必要语义 | 缺失或冲突 |
|---|---|---|
| `eligibility` | `sex` 可选；`anyOf` 标签至少一个满足；可用 `references` 限定固定引用 | 多类条件取交集；未知资格不放行。成人与存活检查独立执行 |
| `personality` | `growth` 以需求名映射非负倍率；`initiative/caution` 为 0…100 | 未声明增长为 1；仅首次初始化，可由专属设定优先指定 |
| `rivalTemplate` | `actorBases` 为现有 ActorBase 候选，`name` 为 TextRef；`match` 可附 `races/voiceTypes` 列表；`locations` 限环境；`shareable` 控制复用 | 验证模板类型、成年、性别及所有指定条件。没有匹配项按 `onUnavailable` 延迟或跳过，不擅自改种族或声线 |
| `textPool` | 条目含稳定 `id`、正权重 `weight`、`text` | 先过滤再按权重抽一次；空池延迟，冻结条目 ID |

样包的十进制 `formId: 95500` 沿用[现有测试模板](../examples/ntr.scene-example/resources/assets.json)。该数值指模板的本地 ID，不是持久人物身份。样包没有假定具体种族或声线；需要限制时可使用以下完整匹配对象，候选模板是否满足须实机验证：

```json
{"adult":true,"sex":"male","races":["NordRace"],"voiceTypes":["MaleNord","MaleEvenToned"]}
```

### 事件定义

- 公共字段：`eligibility` 指向资格定义，`category` 为普通社交 `social` 或越界 `breach`，`importance` 为 `minor/significant/milestone`。效果表也须标注越界属性，按更严格的一方检查，避免只改分类就绕过保护。
- `eventPrototype`：`initialPersonality` 仅初始化空档案；`conditions` 全部满足，`absenceHours`、`cooldownHours` 为非负基础玩法小时；`lastKnownLocation` 只用于离场估算。`need.min` 为 0…100。`weight` 为正数；`initiator` 可选 `subject/rival/either`。显式 `rival.template` 优先，省略则按环境和需求选择，缺失策略 `defer/skip` 默认延迟。
- `onOccurrence` 声明一次性事实类型及有限增量；事实实例另分配 ID，`familiarityDelta` 作用于当前人物对。`presentation` 只负责曝光，`core:read_clue` 是拟新增的阅读模板，`onRead` 只在实际阅读回执后产生。作者可改用固定图。
- `scriptedEvent`：`sourceEvent` 指定义，实际执行绑定具体父实例；`requiresExperience` 全部满足才可开始。`oncePerSource` 按父实例去重。`when` 是现场条件；`graph` 指本包图。每个 `end.result` 必须对应 `outcomes` 的一个键；玩家决定必须能追溯到有效选择。`retryHours` 不写决定、不消耗一次性标志。角色失效、图取消、关闭与超时走推迟路径。
- 完全手写允许固定引用、地点、模板、逐句对白、分支及结果。不能越权写其他包状态、伪造玩家干预或跳过保护。旧图中的 `commit_state` 仅走兼容路径，新图不得同时通过它和 `outcomes` 结算。

### 专属覆盖提案

按“定义 ID + 角色条件 + 覆盖位置”匹配，位置限定 `personality/textPool/presentation/event`。观察只读，追加注册新候选，替换只影响指定位置。相同位置按显式用户选择、优先级降序、包 ID 和绑定 ID 升序选一个赢家。依赖失效时未发生事件可回落原定义；已发生的冻结内容按[缺包恢复规则](04-persistence.md)处理。调试页列出败选者及原因。

## 样包预期行为与反例

1. 合格角色在旅馆，分离达到 24 玩法小时、陪伴需求 ≥60，模板有效且抽中会面。记录事实、熟悉度 +5、72 小时冷却；传闻按 2:1 选一次。无需创建远处 Actor。
2. 回访并阅读，登记 `author.inn:heard`。后续图中的 `subject` 指同一人。询问且回答播放成功后确认事实；明确忽略只记录决定；关闭则 6 玩法小时后可重试。任一路径都不能再加 5。
3. 删除语言键、写错来源、缺少 `defer` 映射、引用另一包未声明的素材、出现无等待死循环时，应在注册期报告具体路径。缺少运行时模板则延迟，不把它当作作者文件语法错误。
