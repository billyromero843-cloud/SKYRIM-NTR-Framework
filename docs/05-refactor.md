# 05｜现有代码逐文件审查与重构顺序

[索引](README.md) · [目标架构](01-architecture.md) · [存档约束](04-persistence.md)

范围：工作区手写源码、配置、测试、示例与部署入口。路径按各表标题拼接。`target/`、第三方下载依赖、历史发行副本不作为源码逐份审查。行号对应本轮审查快照。以下处置均为建议，本次未改动运行时代码或部署文件。

## 先处理的风险

| 优先级 | 证据与复现场景 | 建议验收 |
|---|---|---|
| P0 存档丢失风险 | `main.cpp:893–928`、`settings_bridge.rs:415`；超 4 MiB 跳过场景写入，其他记录读写限制不对称 | 边界前后、中文、多角色、损坏数据测试；不可恢复时提示，禁止静默重置 |
| P0 结算语义分散 | `profiles.rs:113–189,222–283` 有多条写入路径；`native_scenes.rs:929–982` 仅允许带角色作用域的图提交，关键字段依赖选择 | 同一事务处理所有来源，区分模拟/玩家/兼容写入，约束只检查一次，失败无部分更新 |
| P0 一次性内容中断 | `native_scenes.rs:437–460,964–968` 在提交和 `done` 两处写一次标记；存档不保存后续队列 | 提交后、后续显示前存读档：状态不重复，必需后续仍可呈现 |
| P1 后台无法脱离现场 | `main.cpp:522–531,864–868`；`native_scenes.rs:279–294,388–396`。换 Cell 或视图启动失败时不能依靠现场队列维持模拟 | 跨 Cell 后台仍可产生事实，视图失败时延后曝光 |
| P1 作者误判加载成功 | `packages.rs:126–134` 只解析 `definitions`；`native_scenes.rs:1068–1078` 不自动解析任意命名槽 | 对未支持定义给出能力诊断；入口、槽位、输出与宿主能力分别验收 |
| P1 重复发布入口 | `framework-skyrim/Cargo.toml:7–9` 和 `native/CMakeLists.txt:23–32` 均可产出 `NTRFramework.dll` | 发布只取原生目标；CLI 独立构建不生成同名实验库 |

## 根目录与工具链

| 文件 | 处置 | 理由及边界 |
|---|---|---|
| `Cargo.toml` | 修改 | 先保留工作区，后续将 CLI 与实验 DLL 分开；区分 crate 版本和内容 API |
| `Cargo.lock` | 保留 | 依赖变更时用 Cargo 更新并锁定构建 |
| `.cargo/config.toml` | 修改 | GNU 离线工具链硬编码 D 盘；记录 UCRT64 运行时 PATH，避免影响生产目标 |
| `.cargo/config-msvc.toml` | 保留 | 与 CMake 显式 MSVC target 一起核对 |
| `.vscode/c_cpp_properties.json` | 修改 | 区分原生桥 MSVC 头文件与 GNU 工具 |
| `.vscode/launch.json` | 修改 | 调试目标区分 CLI 和游戏宿主 |
| `.vscode/settings.json` | 保留 | 编辑器偏好不参与交付 |
| `.vscode/tasks.json` | 修改 | 默认单文件 UCRT64 编译无法构建插件，另列 CMake 目标 |
| `NTRFramework.esp` | 保留 | 旅行任务与 Alias 依赖，按原生 README 做实机验收；本轮未解析二进制 |
| 四份根目录设计文档 | 保留 | 各自定位与冲突按[索引](README.md)逐份记录 |

## `crates/framework-api/`

| 文件 | 处置 | 理由及边界 |
|---|---|---|
| `Cargo.toml` | 保留 | 数据协议不引入宿主依赖 |
| `src/lib.rs` | 修改 | 保留 `TextRef` 与 `GameHost`，增加版本兼容表、领域 ID 与能力声明 |
| `src/locale.rs` | 保留 | 语言表格式 1 独立演进 |
| `src/pack.rs` | 拆分 | 旧清单独立解码；分离素材、原型、固定剧情和覆盖类型 |
| `src/resource.rs` | 修改 | 分清 ActorBase、逻辑人物、现场实例，增加约束与回退 |
| `src/scene.rs` | 修改 | 保留图和动作枚举，新增事件上下文、受限结果回执；保持旧字段拼写 |

## `crates/framework-core/`

| 文件 | 处置 | 理由及边界 |
|---|---|---|
| `Cargo.toml` | 保留 | 维持离线测试与静态库共用，先用内部模块划分 |
| `include/ntr_framework.h` | 修改 | 命令编号具名化，补充负载长度、所有权与总量限制；旧 ABI 保留 |
| `src/lib.rs` | 拆分 | `Runtime` 拆为只读内容目录、语言解析与会话运行态，保留兼容入口 |
| `src/game_graph.rs` | 拆分 | 发现/依赖闭包/启停归 Content，世界基线归 World，触发匹配归调度；保留优先级降序和 ID 稳定排序 |
| `src/native_scenes.rs` | 拆分 | 见下表；首要消除现场资格、档案、模拟与回调的耦合 |
| `src/packages.rs` | 拆分 | 保留路径、依赖、命名空间校验；分开版本解码、定义注册、跨文件引用和能力校验 |
| `src/profiles.rs` | 拆分 | `ActorKey`、人物、关系、事件历史分别管理；统一变更事务；旧 `commit_state` 待兼容测试后废弃 |
| `src/resources.rs` | 修改 | 保留 `InstanceKey`、重复放置保护和场景清理；补持久身份映射、所有权核验、失败重试 |
| `src/resource_probe.rs` | 修改 | 隔离探针与正式资源路径；旧探针记录可读后再关闭发行版探针入口 |
| `src/scene.rs` | 保留 | 继续负责单节点 tick、操作等待、失败分支与取消；通过宿主适配结果，不承担后台模拟 |
| `src/scene/validation.rs` | 修改 | 保留入口、可达性、参数、环检查；新增所需角色槽、回执覆盖和选择来源诊断 |
| `src/settings_bridge.rs` | 拆分 | 设置编解码、UI 协议、FFI 分发、共存档和硬编码测试按钮分开；上线前核对每个命令的读写限额 |

### `native_scenes.rs` 的迁移切口

| 现有位置 | 目标 | 首个不变性测试 |
|---|---|---|
| 44–92、162–215 | `actors/tracking` + `world` | 首次采样不触发，迟滞仍有效；离场不删除登记 |
| 217–320 | `presentation/queue` + `content/hooks` | 保持旧 Hook 顺序、去重、深度限制；队满时重要事件可重建 |
| 326–461 | `application/tick` + `events/settlement` | 没有活跃图也推进时钟；每次结算只触发一次后续 |
| 463–598 | `presentation/operations` | 过期回调、重复结束、关闭选择不改变逻辑状态 |
| 599–659 | `persistence/v1` + `resources` | 读档只清理当前档归属明确的临时资源 |
| 660–766 | `content/preferences` + `presentation` | 关包停止图，已生成字条和历史保留 |
| 767–821、1166–1209 | `integration/resource_host` | 重试不重复创建，模板不符不删除 |
| 822–1165 | `integration/scene_host` + `events` | 旧图命令保持一致；新图只能提交声明结果 |
| 1210 起 | 操作 ID 分配与测试夹具 | 保留现有甲乙包、寻路、回调、入圈、排队、取消回归测试 |

## `crates/framework-skyrim/`

| 文件 | 处置 | 理由及边界 |
|---|---|---|
| `Cargo.toml` | 修改 | 保留离线 CLI，解除默认 `cdylib` 产物同名风险 |
| `src/main.rs` | 保留 | `check-pack` 接入新注册器并增加依赖目录及能力报告 |
| `src/lib.rs` | 废弃候选 | 旧 Rust-only 实验 SKSE 引导；先迁移仍有价值的测试，确认无发布引用后归档 |
| `src/abi.rs` | 废弃候选 | 随旧引导归档，生产 C ABI 以 core 头文件为准 |

## `native/`

| 文件 | 处置 | 理由及边界 |
|---|---|---|
| `CMakeLists.txt` | 修改 | 保留 MSVC 静态链接；现有 install 仅 DLL 和 Magelight 目录，增加运行文件白名单和可选 ESP/脚本依赖核验 |
| `README.md` | 修改 | 整理旧阶段验收、明确哪项需要 ESP、脚本和外部前置；保留实机步骤 |
| `src/main.cpp` | 拆分 | 入口与生命周期、SKSE 序列化、世界采样、UI 队列、原生命令分开；保留会话号与主线程派发 |
| `src/sexlab_bridge.h` | 保留 | 维持可选能力边界 |
| `src/sexlab_bridge.cpp` | 保留 | 只处理所属线程、回调和清理；增加跨档实测 |
| `src/travel_bridge.h` | 保留 | 维持旅行请求和取消接口 |
| `src/travel_bridge.cpp` | 保留 | 保留 Alias、阻塞、超时、取消；无远处模拟职责 |
| `papyrus/NTRSexLabBridge.psc` | 保留 | 只转发外部适配，不加入关系计算 |
| `papyrus/NTRTravelBridge.psc` | 保留 | 只绑定与释放旅行 Alias，核对编译脚本部署 |

## 界面、配置及测试

下表中 `UI/` 代表 `Magelight/NTRFramework/`。

| 文件 | 处置 | 理由及边界 |
|---|---|---|
| `UI/index.html` | 修改 | 增加强度、良好关系开关、时长倍率、活跃数与信息模式 |
| `UI/settings.js` | 修改 | 使用授权快照，保持请求 ID、版本和会话检查；倍率标签说明小于 1 更快 |
| `UI/dialogue.html` | 保留 | 保持无焦点字幕 |
| `UI/dialogue.js` | 保留 | 保持文本渲染与清理，剧情认知由宿主处理 |
| `UI/scene.html` | 保留 | 沿用选择窗口 |
| `UI/scene.js` | 修改 | 区分关闭、明确忽略与重复点击，回传本次呈现标识 |
| `UI/note.html` | 修改 | 增加阅读确认回执，显示成功与物品生成分离 |
| `UI/tests/scene-modal.test.cjs` | 修改 | 追加旧呈现回执与明确忽略用例 |
| `tests/dialogue-overlay.test.cjs` | 保留 | 字幕切换、清理与纯文本回归 |
| `tests/settings-protocol.test.cjs` | 修改 | 补设置范围、分档恢复和隐藏信息不下发 |
| `resources/actor-circle.json` | 修改 | 旧 `activeLimit` 保留现场含义，模拟人数单列；家园名单迁移为资格来源 |
| `resources/locales/en-US.json` | 修改 | 补新设置、错误原因与诊断键 |
| `resources/locales/zh-CN.json` | 修改 | 与英文键集合一致，补示例和倍率说明 |

## 示例及部署副本

下列路径相对 `examples/`，同处置的文件合并列出。

| 包 | 文件 | 处置与用途 |
|---|---|---|
| `author.example` | `manifest.json`、`graphs/greeting.json` | 修改：图没有触发绑定，`companion` 未给显式引用，当前 Host 只自动绑定 `player/subject`；改成有作用域的入圈示例或明确离线用途 |
| `author.example` | `empty_instances.json`、`locales/en-US.json`、`resources/scene_assets.json` | 保留：旧格式夹具和本地化 |
| `ntr.circle-alpha` | `manifest.json`、`entry.json`、`response.json`、`en-US.json`、`zh-CN.json` | 保留：选择、状态与回应回归 |
| `ntr.circle-beta` | `manifest.json`、`entry.json`、`stage.json`、`en-US.json`、`zh-CN.json` | 保留：跨包阶段观察与隔离 |
| `ntr.resource-probe` | `manifest.json`、`locales/en-US.json`、`locales/zh-CN.json`、`resources/probe.json` | 保留：旧资源探针，发行默认不带 |
| `ntr.scene-example` | `manifest.json`、`locales/en-US.json`、`locales/zh-CN.json`、`resources/assets.json` | 保留：世界触发与资源测试 |
| `ntr.scene-example` | `graphs/courier.json`、`graphs/serana_test.json`、`graphs/serana_travel.json`、`graphs/goldenhair_inn.json`、`graphs/sexlab_probe.json` | 保留：分别验证触发、手动场景、旅行、地点和可选适配 |

`SKSE/Plugins/NTRFramework.dll` 是部署产物，保留供对照，不拿它推断源码版本。`NTRFramework.dll.pre-resource-probe.bak` 仅归档，不进入发包。`SKSE/Plugins/NTRFrameworkPacks/ntr.resource-probe/` 的清单、两个语言表和 `resources/probe.json` 均视为部署副本；清单与源码示例已有差异，后续从统一来源打包，不双份维护。`release/` 保留历史，不自动更新或删除。

## 实施顺序与退出条件

1. **固定基线**：增加旧档夹具和容量测试，分离生产发布与实验库；能复现旧包、旧档和上限失败。
2. **提取状态与存档**：旧读取器保持不变，先做迁移和新记录往返；对损坏、缺包、超限有明确回退。再接入统一事务和一次性标记。
3. **拆开模拟与演出**：用假时钟、假宿主跑通旅馆样例的离场、返回、明确忽略、共享情敌和永久退出。验证三档强度与倍率正交。
4. **接入新协议**：注册目标样包，建立缺键、错误来源、取消、覆盖冲突等反例。旧五包继续由兼容读取器加载。
5. **联调与发布**：主线程与 UI、资源恢复、时间跨度和性能实测；交替加载两个档，逐项执行 [原生验收](../native/README.md)。通过后才归档实验入口。

## 本轮验证边界

GNU 工具链在进程 PATH 加入 `D:\MSYS64\ucrt64\bin` 后运行 `cargo test --locked --offline --workspace`：45 项通过。`node --test tests/dialogue-overlay.test.cjs tests/settings-protocol.test.cjs Magelight/NTRFramework/tests/scene-modal.test.cjs`：11 项通过。现有 `examples/` 五包均通过当前 `check-pack`。这些测试不覆盖目标模拟、格式 2、MSVC 插件链接、Papyrus 编译或 MO2 实机表现。
