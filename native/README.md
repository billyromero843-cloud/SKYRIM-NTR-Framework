# NTR Framework — 原生桥构建

同一份 DLL 面向 Steam 版 Skyrim SE 1.5.97（SKSE 2.0.20）、AE 1.6.640（2.2.3）和 AE 1.6.1170（2.2.6）。安装匹配的 Address Library（SE 用 `version-1-5-97-0.bin`，AE 用 `versionlib-1-6-640-0.bin` 或 `versionlib-1-6-1170-0.bin`）以及兼容 API v4 的 Magelight UI 1.7.1+。C++ 负责 SKSE 和 Magelight，`framework-core` 以 Rust MSVC 静态库链接进同一个 DLL。不要同时部署早期 Rust-only 启动插件。

## 构建

在 x64 Native Tools 环境（MSVC、Windows SDK、CMake、Ninja、Git）下，从工作区根目录执行：

```powershell
cmake -S native -B target/native-msvc -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build target/native-msvc --target NTRFramework --parallel 8
dumpbin /exports target\native-msvc\NTRFramework.dll
```

CMake 以配置中固定的版本获取 CommonLibSSE-NG、Magelight SDK 头文件、spdlog 和 rapidcsv；Cargo 使用 `stable-x86_64-pc-windows-msvc`，不修改离线 GNU 工具链。生成物为 `target/native-msvc/NTRFramework.dll`，导出 SE 使用的 `SKSEPlugin_Query`、AE 使用的 `SKSEPlugin_Version` 数据及共同的 `SKSEPlugin_Load`。三者共用明确的版本列表；不要开启会让 SKSE 忽略该列表的版本无关标志。CommonLib 在运行时按版本加载 Address Library 和选择对象布局。

关闭游戏后，在同一个 x64 开发者环境中运行 `python native/tests/skse_host.py target/native-msvc/NTRFramework.dll`。测试在临时目录中用三种版本资源、最小地址库和模拟 SKSE 接口加载实际 DLL，检查版本筛选、消息与存档回调注册。测试没有 Papyrus VM 或游戏对象。实机请分别核对 `skse64.log`、F8、存读档、拔刀收刀、旅行和清理；不要让原存档在不同运行时之间来回切换。

## MO2 验收

0.2.2 测试版：完成上面的 Release 构建后，用 `powershell -File native/build-papyrus.ps1 -Compiler <PapyrusCompiler.exe> -Sources <含标志文件的Scripts目录> -Extra <NiOverride.psc所在目录>` 编译脚本。源目录需包含 SKSE、SexLab 及依赖的 PSC。再从根目录执行 `powershell -File native/package.ps1`。脚本创建独立 MO2 压缩包，已有同名产物时请传入新 `-Name`。详见[实际功能与存档边界](../docs/06-runtime.md)和[实时诊断](../docs/09-diagnostics.md)。下文各历史测试需要对应的示例包，默认发行只带 `ntr.relationships`。

在 MO2 启用包含 `SKSE/Plugins/NTRFramework.dll` 和 `Magelight/NTRFramework/` 的模组根目录。通过 MO2 启动 SKSE，不要直接启动 Skyrim。此阶段只验证设置和存档，不需要 ESP。

1. 检查 `skse64.log` 的插件加载结果。进入测试存档，按 F8 打开设置页，确认页面标题与选项正常显示。
2. 切换语言，点关闭，确认鼠标和游戏控制恢复；再用 F8 打开和关闭一次。
3. 切换语言并保存测试档 A，再切换至另一语言保存测试档 B。交替加载，确认 F8 打开的设置页恢复对应档案的语言；退出到主菜单再开新游戏，确认使用默认设置。

目前已验证 MSVC 编译和链接、x64 PE 及导出表；游戏内验收另计。

### 对话浮层验收

在测试档带瑟拉娜进入空旷室内，按 F8 →「场景测试」→「启动信使与瑟拉娜测试」，关闭设置页。信使和瑟拉娜应依次转向对方、在屏幕底部显示名字和 JSON 台词，不占用游戏焦点。第一句可按 Enter 提前结束，第二句可等定时结束；两句完成后才弹出字条选项。另测一句播放中读档，字幕应清空，不推进旧场景。

`dialogue_line.data.presentation` 默认为 `dialogue_overlay`，也可显式设为 `notification`。`target_actor_slot` 可指定已绑定的听者，省略时以玩家为目标；`duration_seconds` 默认为 4 秒，允许 0.5–60 秒。无需 DDR 或无声对话模组。

### 自动角色圈验收

将发行目录 `NTRFramework-scene-queue` 整体作为一个 MO2 模组启用，不要同时启用旧版框架 DLL。框架 DLL、Magelight 页面与测试包由同一个模组部署；甲乙测试包仍各自位于 `SKSE/Plugins/NTRFrameworkPacks/` 下的独立子目录，不需要单独安装。使用测试存档，在同一个较大的 Cell 内与随从拉开超过 800 游戏单位的距离，再接近到 600 单位以内。读档后的首个有效采样只建立基线，所以仅在随从旁读档不会触发场景。

1. 不点击 F8 场景测试按钮。甲包应先显示字幕并弹出选项；选择「确认」后，角色阶段更新为 2。乙包随后显示独立字幕并写入自己的标记；甲包的回应提交和乙包的阶段变更各有一条通知。
2. 检查游戏根目录的 `NTRFramework.jsonl`，应有同一角色的两条 `profile committed`，操作 ID 的包前缀分别为 `ntr.circle-alpha` 和 `ntr.circle-beta`。
3. 等两个场景及后续通知结束后保存，退出到桌面，重启并加载同一存档。在同一 Cell 再次拉开并接近，不应重播两包的入圈场景。另用未测试过的存档关闭甲包选项：不应出现甲包提交或阶段变更通知，乙包仍能独立运行。
4. 纸卷名称单独用 F8 的信使测试生成一张新字条。物品提示读取 JSON `displayName`；阅读页仍读取独立的 `title` 和 `body`。已经生成的旧纸卷不会被追溯改名。

### 角色圈与 UI 排队

框架按游戏记录中的女性性别和非儿童标记筛选活着的角色，再检查当前队友、随从、配偶或显式登记的家园住民。家园资格不根据 NPC 停留地点推断；可在 `SKSE/Plugins/NTRFramework/actor-circle.json` 的 `household` 数组中填入 `插件名:本地引用FormID`，不是 NPC 基础 FormID。`activeLimit` 默认为 4，可设为 1–16；圈内角色优先保留，空位按距离分配。这个上限限制当前活跃角色，不删除存档中既有档案。

测试时先让甲包触发，再在场景运行期间排入手动测试或让其他合格随从入圈。关闭设置页后检查字幕与选择框是否按顺序呈现。读档应丢弃未完成队列；日志应区分排队、呈现、超时及参与者离开，而不是把暂时占用视为打开失败。

### goldenhair：坞边旅馆测试

带瑟拉娜进入莫索尔的坞边旅馆，站到室内中央，开启可选 SexLab 适配，然后按 F8 → 场景测试 →「坞边旅馆：goldenhair 场景测试」并关闭设置。当前示例在旅馆室内生成临时成人男性 `goldenhair`；观察开场两句、演出中的两句字幕与结束后的清理。框架已登记为 SexLab 参与者的 NPC 在显示字幕时不执行转身逻辑。

### 地点与旅行接口

JSON 的 `branch` 和 `wait_until` 都可用 `location:LOC_INN` 查询玩家，或 `location:serana:LOC_INN` 查询已绑定角色。支持 `LOC_INN`、`LOC_TAVERN`、`LOC_HOME`、`LOC_TEMPLE`、`LOC_CASTLE`、`LOC_DUNGEON`、`LOC_WORK`、`LOC_CAMP`。框架从角色当前位置向上查询 Location 关键词。室外格子变化只更新采样基线，地点变化仍发出事件。

`near:serana:bed:300:120` 检查已绑定角色和目标在同一 Cell、水平距离最多 300 游戏单位且垂直距离小于 120 单位。省略两个数字时使用 240 和 120。房间的确切位置用 `bind_ref` 绑定持久锚点。

`request_travel` 以 `actor_slot`、`target_slot`、`operation_slot` 发起寻路，可指定 `radius`、`max_z` 和 `timeout_seconds`。图随后以 `wait_operation` 等待 `completed`，并通过 `on_error` 处理 `stuck`、`timed_out` 或请求失败。演员在玩家当前 Cell 外时，用 `bind_actor` 的 `allow_other_cell: true`，并提供显式 `reference`。独立旅行按钮使用 `ntr.scene-example:serana_travel`，不再复用旧的 `serana_test` 图。`capability:travel` 依赖 `NTRFramework.esp` 中正在运行的 `TravelQuest`（本地 FormID `000D61`）与两组可清空的 ReferenceAlias。A 组演员/目标 ID 为 `1/0`，B 组为 `2/3`；四个 Alias 都必须为 Optional。DLL 将实际 Alias ID 传给 Papyrus，不按列表顺序取槽。

已核对 ESP 中四个 Alias 都为 Optional，`TravelActorA` 挂载 `TravelPackageA`（本地 FormID `000D62`），`TravelActorB` 挂载 `TravelPackageB`（`000D63`）；两个包的目的地分别引用目标 Alias `0`、`3`。四个 Alias 保持 Optional，才能在运行时清空；不要改成必填。实机仍须确认任务启动、寻路与清理。可用 `sqv TravelQuest` 检查任务状态。

实机验收顺序：① 旅馆内选同层锚点，观察随从走到目标且完成后恢复跟随；② 从室外向旅馆内部锚点发起请求，目视确认开门及进室内，不以坐标变化替代；③ 在途中取消、阻塞或读档，确认两组 Alias 均清空、原随从包恢复，不重播旧操作。没有传送兜底。

### 可选 SexLab

F8 的 SexLab 选项默认关。安装并启用 SexLab 后，在 F8 → 常规开启「启用可选 SexLab 适配」，再从「场景测试」选择「测试 SexLab 演出与替代分支」。带瑟拉娜待在同一 Cell。探测成功后，测试应在收到所属线程的开始和结束事件后显示一条后续字幕。关闭适配、缺少 SexLab 或探测尚未成功时，同一按钮会运行替代分支。

JSON 用 `branch` 的 `capability:sexlab` 检查可用性，再用 `wait_operation` 等待所属操作的 `ended`。收到匹配的 `AnimationEnd` 后还要检查控制器释放。演员忙、启动失败、从未开始就结束、超时或框架主动停止走 `on_error`。读档丢弃旧回调，恢复图时未完成操作标记为中断。`ended` 只描述演出生命周期，场景结算仍由后续节点决定。
