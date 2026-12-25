# NTR Framework 与内容包接口规范 v0.1

> 当前发布接口 / Current API 0.4.0: [作者手册 / Handbook](docs/author/README.md) · [字段表 / Reference](docs/author/API-Reference.md) · [新增能力 / Changes](docs/author/API-0.4.md)。下文为原始设计。 / The text below is the original design draft.

**v0.1 设计草案。** 本文约定发布边界、数据格式和扩展行为。十三轴的玩法定义见 [内容设计文档](Skyrim_NTR_Sustainable_Content_Design.md)。下文中的协议、节点类型和接口名是首版实现目标。

## 1. 架构约束

- 核心可在零内容包时初始化。官方通用包和第三方包通过同一套注册、校验、执行和结算接口接入。
- **内容包必须是 JSON-only。** 内容作者不提供 ESP/ESL、Papyrus 或 DLL；角色筛选、资源定义、节点图、动作参数、对白引用、样板、钩子及本地化均由 JSON 声明。
- 框架的核心 SKSE 插件统一拥有并执行所有 Skyrim 侧能力。内容 JSON 仅从经验证的基础游戏/已安装模组模板中引用资源，并提交声明式创建、显示或交互请求；运行时实例和所有权由 Framework 管理。
- NPC 首期只允许引用现有 ActorBase 模板创建运行时 Actor，并覆盖显示名等已验证属性；不承诺动态创建新的 ActorBase、模型、面部、配音或原生 Quest 记录。
- 动态字条首期优先用框架的数据记录和通用查看界面呈现本地化标题与正文，不为每条内容生成永久 BOOK Form。若道具栏拾取入口不可避免需要物品，则复用框架提供的通用纸条物品记录，实例数据与文字仍存于 Framework，不为包或每条字条生成新的 BOOK 记录。
- 框架管理身边圈资格、逐角色状态、动态资源生命周期、调度和存档。专属图结束后释放当前节点的控制权，角色继续参与后续调度。
- Magelight UI 是唯一设置界面前置。HTML 负责渲染和发送操作，运行时负责校验、结算和保存。
- **Rust → C++ → Papyrus 的实现优先级仅适用于 Framework 自身及其内置适配层。** 官方和第三方内容包均不受此语言优先级约束，可自由选择创作工具和实现语言，但须遵守公开 API、数据格式、版本及生命周期契约。

## 2. 工程与部署布局

源码按职责分为 Rust 运行时、Skyrim/SKSE 原生适配、可选 Papyrus 兼容层和 Magelight HTML。JSON Schema、校验器和示例包随创作 SDK 发布。Rust 内部是否拆成多个 crate 由实现决定。

拟定安装路径如下，均相对于游戏虚拟 `Data` 目录。

```text
SKSE/Plugins/NTRFramework.dll
SKSE/Plugins/NTRFramework/
  config.json
  locales/<language-tag>.json
  locale-patches/<patch-id>/<language-tag>.json
SKSE/Plugins/NTRFrameworkPacks/
  official.relationships/
    manifest.json
    definitions/
    graphs/
    locales/<language-tag>.json
    locale-patches/<patch-id>/<language-tag>.json
  author.example/
    manifest.json
    definitions/
    graphs/
    locales/<language-tag>.json
    locale-patches/<patch-id>/<language-tag>.json
Magelight/NTRFramework/
  index.html
```

框架、官方通用包和第三方包可作为独立 MO2 模组安装。翻译只覆盖资源所属项目的语言路径。框架从 MO2 提供的有效 `Data` 视图读取包。包目录名须等于清单 ID，可选的 ESP/ESL 随其拥有者提供。

## 3. 框架内部的 Rust、C++ 与 Papyrus 分工

| 层 | 职责与选用条件 |
|---|---|
| **Rust** | 默认实现。负责包发现和校验、规则与节点解释、角色状态、候选筛选、调度、结算、配置、存档编解码和迁移、本地化、UI 消息协议、离线工具。已有受支持的 SKSE 或宿主绑定时，原生接入也优先用 Rust。 |
| **C++** | 原生薄桥。游戏类、事件接收、游戏线程调用、SKSE 回调或第三方 SDK 确实需要 C++ 接口时，用 CommonLibSSE NG 等可用 SDK 适配。跨桥交付的内容是稳定 ID、结构化数据和操作结果。 |
| **Papyrus** | 最后使用。外部前置只提供 Papyrus 入口时，转发少量调用和完成事件。例如特定 SexLab 版本的通知与回调。调度、状态结算或逐角色轮询仍由 Rust 管理。 |

常规安装以一个框架 SKSE DLL 为目标。原生入口可由 Rust 实现。若目标环境需要 C++ 入口，可将 Rust 编译为 `staticlib`，与 C++ 薄桥链接为同一个 Win64 DLL。Skyrim 运行时及 SKSE 版本按实际通过的测试组合标注。

跨语言边界用版本化 C ABI、固定宽度类型、不透明句柄、指针加长度的 UTF-8 数据。分配方提供释放函数。调用方只在约定生命周期内使用借用数据。Rust panic 和 C++ 异常留在所属侧并转成错误码。游戏对象访问按宿主线程规则派发，后台只处理纯数据。持久化只使用稳定引用和数据。

**Magelight 接入状态。** 本机 `Magelight.psc` 已确认 1.7.1 有视图创建、输入焦点、JS 消息和关闭接口。生产实现先核对该版本公开的原生 SDK，验证注册、生命周期回调和视图消息后选择 Rust 绑定或 C++ 薄桥。原生接口不可用时才启用脚本桥。脚本桥只操作脚本所有的视图，读档时重新注册事件。现有 HTML 仍处于浏览器原型阶段。

## 4. 包注册与版本

包根目录的 `manifest.json` 声明版本、依赖及资源路径。以下示例给进入身边圈的角色追加一次问候。图和语言表分别见第 6、7 节。

```json
{
  "id": "author.example",
  "version": "1.0.0",
  "schemaVersion": 1,
  "frameworkApi": ">=1.0.0, <2.0.0",
  "defaultLocale": "en-US",
  "dependencies": [],
  "definitions": [],
  "graphs": ["graphs/greeting.json"],
  "locales": {"en-US": "locales/en-US.json", "zh-CN": "locales/zh-CN.json"},
  "hooks": [
    {
      "id": "author.example:welcome",
      "hook": "core:actor.entered",
      "mode": "append",
      "graph": "author.example:greeting",
      "oncePerActor": true
    }
  ]
}
```

- 包 ID 唯一且稳定，使用小写 ASCII，`core` 为框架保留。定义和钩子绑定使用 `包ID:本地ID`。节点 ID 在所属图内唯一。跨包引用要求声明目标包依赖。
- 包版本使用 SemVer。`frameworkApi` 与 `dependencies` 中的 `{id, version}` 采用 Rust `semver::VersionReq` 的区间语法。API、包、JSON Schema、UI 协议、原生 ABI 和存档格式分别版本化。兼容新增字段使用可选项，语义破坏性变更升级对应版本并提供迁移规则。
- 先发现和解析，再按依赖校验及提交。重复 ID、循环依赖、版本不兼容和缺失引用禁用受影响的包并记录诊断。其余包可以独立进入运行时注册表。
- 清单资源路径相对于包根目录，解析后的路径必须仍在包目录内。运行时限制单包资源数量、文件大小和图深度。JSON 的执行能力限于已注册的声明式规则与节点。普通数据包只需 JSON，游戏资产和原生扩展按需单独安装。

## 5. 数据与公开接口

核心定义角色引用、调度、类型化状态、事件事实、曝光记录、玩家选择及节点实例。包定义扩展字段的类型、默认值、范围、可见性，并通过命名空间隔离。场上按 Actor 引用识别实例；作者可用插件名加本地 FormID 匹配具名对象，并显式声明匹配的是 ActorBase 还是固定引用。存档由游戏适配层重映射引用，动态引用仅在已验证可跨存档恢复时持久化。显示名和加载序号不作持久 ID。

### 5.1 十三轴如何接入

内容包可注册轴、样板和事件配方。**轴**声明 ID 和来源，**样板**声明所属轴、匹配条件、权重与文本或节点引用，**配方**配置启用的轴、必选项与可选项、兼容条件、回落顺序和反重复键。十三轴由官方包声明。扩展作者可给既有轴追加样板，也可注册新轴并在自己的配方中引用。状态谓词基于稳定 ID 和类型化字段求值。

1. `PERS/REL/SIT/LOC/STG/MOD` 从角色状态和当前游戏上下文获取合法值。角色可以有多个关系标签，情境也可同时成立。配方从这些已成立的值中选择叙事重点。
2. `EVT/INT/MOT/RIV/EXP/CLU/AFT` 先筛选再加权。缺少可选项时按配方省略或回落。必选项耗尽时换合法配方或跳过本次调度。后续节点可以把新的曝光和证据关联到同一事件实例。
3. 调度按角色处理资格、冷却和历史，重要演出服从共享预算。离开身边圈可暂停跟踪并保留档案。事件提交后保存关键事实和选中的样板 ID，读档、切换语言和升级包时沿用已经作出的决定。

事件实例分别记录**实际事实、玩家掌握的证据和玩家主动选择**。关系阶段与长期模式读取这些记录和已注册的状态规则。玩家没看到、明确暂缓和明确默许各有独立语义。

### 5.2 公开 API 能力

公开接口按能力分组（逻辑名称，非已实现函数）：

| 接口 | 职责 |
|---|---|
| Registry | 查询包、定义、能力及版本 |
| Actors | 注册、读取、暂停及退出成年角色 |
| State | 查询类型化状态快照及提交经校验的变化 |
| Events | 记录游戏事件、观察和用户明确选择 |
| Graph | 启动、恢复、取消节点实例 |
| Hooks | 注册扩展点及订阅通知 |
| Locale | 解析所属命名空间的文本引用 |
| Settings | 读取设置定义和提交经校验的设置修改 |

### 5.3 内容包的接入方式

| 方式 | 用途 |
|---|---|
| 纯 JSON | 注册样板、对白、选项、剧情图与钩子，无需编写脚本或编译插件。 |
| JSON + ESP/ESL | 可提供新角色、地点、物品及其他游戏资产，也可接入原生任务。 |
| JSON + Papyrus | 可通过公开脚本接口接入 Skyrim 游戏事件或实现专属任务行为。 |
| 原生 DLL 扩展 | 可用任何兼容公开 ABI 的语言实现自定义节点或其他公开扩展能力。 |

这些方式可以混用，没有语言优先级。各组件通过公开接口注册扩展、提交状态变化并归还节点控制权，不得直接写核心内存或存档。原生 DLL 由用户自行安装；JSON 内容不会自行加载 DLL。各包继续独立管理本地化资源。

## 6. 节点与扩展点通用契约

节点是可独立执行的一步，钩子是稳定的公开扩展时机。定义与实例分离；节点 ID、输入输出类型、版本及实例 ID 明确。基础节点仅提供通用游戏对话展示、显式选择、等待、条件分支和状态提交能力。内容定义与翻译分离。

通用示例：

```json
{
  "id": "author.example:greeting",
  "entry": "hello",
  "nodes": [
    {"id": "hello", "type": "core:message", "text": {"key": "greeting.hello"}, "next": "end"},
    {"id": "end", "type": "core:end"}
  ]
}
```

节点返回 completed、waiting、failed、cancelled 等通用结果。等待使用可恢复记录，不持有跨存档的函数指针。图校验入口、目标节点、参数类型、不可达节点及无等待无限循环。执行限制每次 tick 的工作量。

| 扩展点 ID | 默认行为 | 允许接入 |
|---|---|---|
| `core:actor.entered` | 初始化或恢复角色跟踪 | 通知；追加开场 |
| `core:incident.first.prepare` | 选择首次事件 | 替换该角色当前事件图 |
| `core:exposure.first.present` | 呈现首次曝光及回应 | 替换演出；按同一契约返回曝光和回应 |
| `core:response.committed` | 提交关系方针 | 通知；追加后续节点，无权回改该次提交 |
| `core:stage.changed` | 更新阶段并继续调度 | 通知；追加阶段演出 |
| `core:rival.choose` | 从候选池选择席位 | 追加筛选约束或提交经验证的候选 |

扩展声明包含钩子 ID、角色谓词、`observe / append / replace` 行为、图 ID、优先级和可选的一次性记录键。相同节点至多接受一个替换者，依玩家设置、声明优先级和包 ID 升序决定；追加者按同一规则排序。运行时报告生效者及落选原因。替换图只能操作当前角色与事件，使用和通用图相同的输入输出以及同一结算接口。

等待阶段只保存可恢复的实例和条件。取消、超时、缺失依赖时释放输入、演员占用和调度席位。若一个节点尚未提交结果，可回到通用节点；已经提交则从已知结果继续，不重演或回退结算。提交以节点实例和操作 ID 去重。专属图的 `core:end` 只结束该图，保留角色档案并归还通用调度。

## 7. 本地化（强制规范）

### 7.1 两套语言资源

框架语言资源存放在 `SKSE/Plugins/NTRFramework/locales/`，内容包语言资源存放各包自己的 `locales/`。不能把官方或第三方剧情翻译混入框架语言表。框架默认语言建议 en-US，首发提供 zh-CN；内容包独立声明默认语言。框架语言和内容语言可分别选择，内容语言默认跟随框架，单个包可覆盖。

框架语言表同时服务原生后端和 HTML：

```json
{
  "meta": {"locale": "zh-CN", "schemaVersion": 1},
  "strings": {
    "ui.settings.title": "框架设置",
    "ui.common.close": "关闭",
    "ui.settings.enabled.label": "启用框架",
    "ui.settings.enabled.help": "暂停时保留已有记录。",
    "notification.ready": "框架已就绪。",
    "error.package.invalid": "内容包 {package} 校验失败。"
  }
}
```

内容包示例语言表（只在所属包内解析）：

```json
{
  "meta": {"locale": "zh-CN", "schemaVersion": 1},
  "strings": {"greeting.hello": "很高兴再次见到你，{player}。"}
}
```

### 7.2 文本引用与查找

文本引用包含 owner、key、args；包内省略 owner 时固定为声明它的包，框架自身固定为 core。跨包引用必须声明依赖。文字本身不是条件、命令或 ID。参数为类型化值，支持命名占位符，禁止通过模板表达式调用代码。

每个命名空间依次查找：所选语言 → 可用且语义兼容的父语言 → 该命名空间默认语言 → 缺失标记和诊断。有独立书写系统的语言优先保留脚本，例如 `zh-Hant-TW` 可回落到 `zh-Hant`，不在简繁之间自动映射。缺失键不向别的包查找。语言标签使用规范化 BCP 47；翻译目录使用 UTF-8。所有翻译用默认语言的参数定义校验占位符，并支持整句翻译、复数和按语言格式化数字。对同一 `owner/locale/key`，独立补丁按玩家配置的顺序覆盖，诊断保留来源。

### 7.3 前后端覆盖范围

- HTML 标题、按钮、分类、设置名称及说明、悬停提示、错误、状态、空列表、确认弹窗、无障碍标签全部使用键；HTML lang 随语言更新。
- Rust/C++/Papyrus 面向用户的通知、错误、进度和设置说明均经统一语言服务。机器日志保留稳定错误码、上下文参数；面向玩家的诊断界面再本地化。
- UI 不内置第二份生产语言表；后端向 UI 下发当前所需框架目录或已解析文本。初始连接前可使用随构建从框架目录生成的最小启动语言资源。
- 内容包对白、选项及自定义定义的显示名以该包语言为准。第三方设置标签也由所属包语言目录提供。
- 存档保存 TextRef 和语义参数，不保存唯一的翻译结果；切换语言后重新呈现。NPC 原生名称由游戏提供，不用框架语言表重新翻译。
- 字体依赖本机可用字体，布局支持长文本、换行和中文；不依赖固定宽度文本或图片文字。测试英语、简体中文以及缺失翻译回落。

## 8. HTML 设置协议

现有 `ntrFrameworkSettingsAction` / `ntrFrameworkSettingsState` 名称保留，生产版增加协议版本、会话标识及状态 revision。以下为拟定请求：

```json
{"protocol":1,"session":"view-session","requestId":12,"action":"set","revision":7,"key":"core:enabled","value":true}
```

响应必须带 requestId、session、revision、ok、完整设置快照以及必要的错误 TextRef。界面只根据确认的快照显示值；过期会话或旧版本回执丢弃。sync 获取当前状态，close 释放输入焦点。打开、读档、重新加载视图后重新同步，不沿用上次存档的 JS 内存。

设置定义由后端注册，包含 key、类型、默认值、可选项或范围、label/help TextRef、作用域和可用条件。UI 支持 toggle、enum、number 等通用控件；不在 JS 固定具体内容包。包级设置使用所属命名空间。用户配置与存档级设置明确区分；核心校验所有写入。普通 UI 消息不开放任意脚本执行。保持已确认的顶部分类、蓝灰/青色样式，不增加美术依赖。

## 9. 持久化和生命周期

SKSE 存档回调持久化核心状态；编解码在 Rust 中完成。实际 SKSE 回调接入须测试。保存格式包含版本、实例标识、角色引用、包及定义版本、已提交事实、等待状态和随机数状态。配置文件只保存用户级设置，使用临时文件及原子替换，避免部分写入。不得用全局配置替代存档隔离。

每次读档/新游戏先清空瞬态队列和 UI 会话，再恢复对应存档。游戏对象失效时取消相关等待并释放资源。版本迁移逐级进行，失败保留原始数据和错误诊断；缺包状态保留但停止执行，重新安装兼容版本后可恢复。不能承诺带 ESP 的任意第三方包可以安全中途卸载。

## 10. 验收与实施顺序

1. Rust 工程、JSON Schema、包加载及独立本地化：无内容包也可初始化；安装两个包不串语言或状态。
2. SKSE 最小原生桥：验证目标版本、存档回调、对象解析、线程边界。
3. Magelight 设置桥：验证游戏内打开/关闭、焦点释放、读档刷新、中英文切换和设置持久化。
4. 通用节点运行时及公开注册接口：用普通问候、选择及等待示例测试 JSON 注册、恢复、取消和第三方钩子冲突。
5. 发布 SDK 文档、JSON Schema、示例包、校验器及兼容测试；第三方无需修改核心即可添加独立的普通关系事件。

上述均为待实施验收项，不代表运行时已经完成。内容设计中的具体样板与路线另行管理。本规范不改变现有 HTML 原型或实现代码。


### 游戏内内容包管理

包作者可以在 `manifest.json` 中选填 `title`、`description` 和 `author`。前两项使用包自己的 TextRef，并在包的默认语言目录中定义。框架按当前界面语言解析，缺失译文时回退到包的默认语言。`author` 为显示署名。例如：

```json
{
  "title": {"owner": "author.example", "key": "pack.title"},
  "description": {"owner": "author.example", "key": "pack.description"},
  "author": "Example Author"
}
```

F8 的「内容包」列出启动时成功加载的包。旧包继续兼容，缺少标题时显示包 ID。开关随 SKSE 共存档保存，旧存档默认开启所有有效包。关闭包时取消它的运行中场景、移除排队场景并停用触发器和 Hook。依赖关闭后，下游包暂停调度，待依赖恢复时按原开关设置恢复。角色状态、已生成的持久资源和触发记录保留。
