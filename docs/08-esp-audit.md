# NTRFramework.esp 全记录审查（0.2.1-test）

**结论：未发现 ESP 结构损坏、错误 FormID、A/B 接反、缺失模板或脏覆盖。** 当前保存的 MO2 配置没有加载该插件。启用后仍需确认任务启动及实际取得 AI 控制权。未改动 ESP、脚本、DLL、发行包或 MO2 配置。

## 1. 范围与方法

- 根目录、0.2.1 发行目录、ZIP 内和旧独立安装的 ESP 均为 1,086 字节，SHA256 `DE9DD276E358EF5F349BBDD163D96F61DC0157D5AE00551C58613E38387304BC`。旧目录 `MO2/mods/NTR framework` 的 DLL、`NTRTravelBridge.pex` 与新版哈希不同。新版 ZIP 的两项分别与本次 Release DLL、Papyrus 构建记录吻合。
- 直接按小端序解析文件，逐条检查 24 字节记录头、GRUP 边界和每个子记录长度，覆盖 2 个组、4 条含文件头的记录、81 个子记录。字段按 [xEdit TES5 定义](https://github.com/TES5Edit/TES5Edit/blob/dev-4.1.5/Core/wbDefinitionsTES5.pas) 对照，另外读取本地 Skyrim.esm、官方扩展、已启用插件、CommonLibSSE-NG、Papyrus 源码和桥接逻辑。没有运行 SSEEdit 的 Check for Errors、自动清理或游戏。
- 下列偏移均为十六进制，范围右端不含；子记录偏移指四字节标签起点。长度为十进制，不含自身头部（GRUP 长度按格式含组头）。

| 范围 | 类型 | 长度 | 文件内 FormID | 结果 |
|---|---|---:|---|---|
| 000–080 | TES4 | 104 | 00000000 | 文件头 |
| 080–1D6 | GRUP QUST | 342 | — | 顶层类型 0，恰好容纳一个任务 |
| 098–1D6 | QUST | 294 | 02000D61 | TravelQuest |
| 1D6–43E | GRUP PACK | 616 | — | 顶层类型 0，恰好容纳两个包 |
| 1EE–316 | PACK | 272 | 02000D62 | TravelPackageA |
| 316–43E | PACK | 272 | 02000D63 | TravelPackageB；43E 为文件末尾 |

各记录头 Form Version 均为 44，标志均为 0，无压缩、删除或初始禁用记录。两组及三条业务记录的修订信息为 `89 35 00 00`，记录头末尾保留字段为零。无重复 ID、越界、截断或尾随数据。

## 2. TES4：7 个子记录

| 偏移 | 字段（字节） | 值与判断 |
|---|---|---|
| 018 | HEDR (12) | 1.70；计数 5 = 2 GRUP + 3 条业务记录；下一对象 ID `000D64` 正确 |
| 02A | CNAM (8) | `DEFAULT`，仅作者元数据 |
| 038 / 049 | MAST (11) / DATA (8) | `Skyrim.esm` / 零，提供 Travel 模板 |
| 057 / 068 | MAST (11) / DATA (8) | `Update.esm` / 零；本地存在，未发现直接指向其新增记录的引用 |
| 076 | INTV (4) | 1，保留原值 |

普通 ESP，未设 ESM、ESL 或本地化字符串标记。文件内前缀 `02` 表示两个 Master 之后的本插件，运行时由加载顺序决定。三个局部 ID 都在 `800–FFF` 范围。不可直接删除第二个 Master 而保留现有前缀。没有把省一个插件槽作为改动现有存档身份的理由。

三条均为自有新增记录，故不存在对 Master 的相同覆盖（ITM）。没有 REFR、ACHR、NAVM、CELL、WRLD、NPC_ 等记录，也没有删除引用、删除导航网格或原版 NPC 修改。此结论限该 ESP。

## 3. QUST 02000D61：26 个子记录

| 偏移 | 字段（字节） | 值与判断 |
|---|---|---|
| 0B0 | EDID (12) | `TravelQuest` |
| 0C2 | DNAM (12) | `01 00 50 0C 00 00 00 00 00 00 00 00`。标志 `0001` Start Game Enabled；优先级 `50` 即 80；内部版本 12；保留值 0；类型 None。未设 Run Once、Warn on alias fill failure 或独立的 `0010` 位。不能据此推断当前存档已运行。 |
| 0D4 | NEXT (0) | 空分隔标记，无任务条件 |
| 0DA | ANAM (4) | 下一 Alias ID 为 4，与已用 0–3 对应 |

其余 22 个子记录按磁盘顺序列出。ALST、FNAM、ALPC、VTCK 分别为 4 字节，ALED 为 0 字节；两个目标名 ALID 各 14 字节，两个演员名各 13 字节。

| ALST 偏移 / ID | ALID 偏移 / 名称 | FNAM | ALPC 偏移 / 包 | VTCK | ALED |
|---|---|---|---|---|---|
| 0E4 / 0 | 0EE TravelTargetA | 102 | 无 | 10C | 116 |
| 11C / 3 | 126 TravelTargetB | 13A | 无 | 144 | 14E |
| 154 / 1 | 15E TravelActorA | 171 | 17B / 02000D62 | 185 | 18F |
| 195 / 2 | 19F TravelActorB | 1B2 | 1BC / 02000D63 | 1C6 | 1D0 |

四个均为 Reference Alias，FNAM 都是 `00000002`（仅 Optional），VTCK 均为空。没有 Reserves、Allow Reserved、Allow Reuse、Essential、Protected 或 Quest Object。没有指定固定引用、唯一演员、额外派系、物品或法术。Optional 允许空槽，不保证强制绑定一定成功。同目标并发和已被其他任务占用的演员需另测。

无 VMAD、任务阶段、目标、对话、任务片段、启动事件或停止片段。旅行依赖 DLL 调用全局脚本。ZIP 中无 `SEQ/NTRFramework.seq`；该任务没有对话，单凭缺少 SEQ 不能判定启动失败。DLL 只检查 `IsRunning()`，未发现主动启动此任务的路径。新档、旧档中途安装和任务停止后应分别测试。

## 4. 两个 PACK：各 24 个子记录

| A / B 偏移 | 字段（字节） | 内容 |
|---|---|---|
| 206 / 32E | EDID (15) | TravelPackageA / TravelPackageB |
| 21B / 343 | PKDT (12) | `00 00 00 00 12 00 02 00 FF FE 00 00`，详见下文 |
| 22D / 355 | PSDT (12) | `FF FF 00 FF FF 00 00 00 00 00 00 00`；月、星期、小时、分钟 -1，日期 0，时长 0；与原版模板一致 |
| 23F / 367 | QNAM (4) | 均指向本任务 `02000D61` |
| 249 / 371 | PKCU (12) | 3 个输入，模板 `00016FAA`，版本计数 3 |
| 25B / 383 | ANAM (9) | Location |
| 26A / 392 | PLDT (12) | 类型 8（Alias），A 取目标 0，B 取目标 3；半径均为 0 |
| 27C / 3A4 | ANAM (5) | Bool，骑马 |
| 287 / 3AF | CNAM (1) | 0，否 |
| 28E / 3B6 | ANAM (5) | Bool，优先路径 |
| 299 / 3C1 | CNAM (1) | 0，否 |
| 2A0 / 3C8 | UNAM (1) | 输入索引 0 |
| 2A7 / 3CF | UNAM (1) | 输入索引 2 |
| 2AE / 3D6 | UNAM (1) | 输入索引 4 |
| 2B5 / 3DD | XNAM (1) | `05`，与模板标记一致 |
| 2BC / 3E4 | POBA (0) | 开始动作段 |
| 2C2 / 3EA | INAM (4) | 0 |
| 2CC / 3F4 | PDTO (8) | 全零 |
| 2DA / 402 | POEA (0) | 结束动作段 |
| 2E0 / 408 | INAM (4) | 0 |
| 2EA / 412 | PDTO (8) | 全零 |
| 2F8 / 420 | POCA (0) | 改变动作段 |
| 2FE / 426 | INAM (4) | 0 |
| 308 / 430 | PDTO (8) | 全零 |

- **包差异**：包括记录头逐字节比较，只有相对偏移 `0C`（ID）、`2B`（名称 A/B）、`86`（目标 0/3）三处不同。两条链路为 `1 → D62 → 0`、`2 → D63 → 3`。
- **执行条件**：无 CTDA、VMAD 或自定义过程树，继承原版 `Travel`。直接读取 Skyrim.esm 确认它是类型 19 模板，根 Sequence 含一个 Travel 过程，输入 `00/02/04` 顺序为 `Place to Travel`、`Ride Horse if possible?`、`Prefer Preferred Path?`，版本 3。模板及过程均无附加条件。包开始、结束和切换没有自定义回调；成功由宿主检查位置。
- **行为标志**：PKDT 通用标志 0，类型 18 Package，Interrupt Override 为 None，速度字段 2 Run，但 Preferred Speed 位未启用，不能认定强制跑步。Must Complete、Ignore Combat 及自动解锁均关闭。Interrupt Flags `FEFF` 含问候、随机交谈、观察战斗、尸体反应、闲聊和世界交互等位；部分位含义未定。Dawnguard 的 `DLC1_WESC04_StayAtCenterMarker` 有相同 PKDT。允许中断存在运行时干扰的可能。
- **半径**：Skyrim.esm 里首个位置输入为 Alias 的 263 条 Travel 实例中，86 条半径也是 0。零半径本身不足以证明错误。原生桥传入的 `radius` 仅用于宿主抵达判定，不会写入 PLDT。默认同 Cell、水平距离 ≤240、垂直差 <120，可能提前结束，也可能因障碍或高度无法结束。

## 5. 配置、冲突与桥接风险（按处理顺序）

1. **当前配置缺少插件，已确认。** MO2 的 `3-大绅士模式-新档1` 记录 `-NTR framework`、`+NTR World v1.1`。后者下的项目子目录不会自动成为 Data 根目录。根据保存的 `modlist.txt`、`plugins.txt`、Data 和 overwrite 重建根层插件清单，含五个官方主文件共 1,690 个，全部找到。无 `NTRFramework.esp`，无声明它为 Master 的插件。旧独立目录也不等于 0.2.1 整套发行文件。
2. **AI 控制权需实机判断。** 扫描上述插件共 5,385 条 QUST、14,798 条 PACK（含覆盖记录）。三条 EDID 未见同类型重名，`Skyrim.esm:016FAA` 仅原版提供。Dawnguard 的 `DLC1NPCMentalModel` 优先级 80，`ResponsiveNPC` 有 9 个包；`DLC1SeranaCureSelfQuest` 为 81。NFF 的 `nwsFollowerPack_Serana` 为 81，`SeranaImport` 挂 13 个包，含等待、骑马及跟随。只有任务运行、Alias 绑定且条件成立时才构成竞争。旧 `serana_test` 日志三次 Stuck、两次到达，未记录当时的实际包，无法归因于 NFF。扫描不包含运行时动态覆盖或 MO2 虚拟文件系统实测。
3. **能力检查可能误报可用。** [travel_bridge.cpp:146–158](../native/src/travel_bridge.cpp#L146) 校验任务、四个 Optional Alias、脚本类型及本地槽位。实际 Alias 是否空闲到 `Request` 第 182 行才检查；包 FormID 到 3D 加载后的第 286 行才查。若两组 Alias 均有残留而本地槽为空，能力检查可以成功，实际请求仍会拒绝。建议统一槽位判定，启动时检查两个包。
4. **清理存在异步时序风险。** [NTRTravelBridge.psc](../native/papyrus/NTRTravelBridge.psc) 按 ID 调用 `GetAlias`，与 DLL 的 `1/0、2/3` 相符；先放目标再放演员，清理先演员后目标。令牌检查与 `ForceRefTo/Clear` 分多个调用。若任务停运，[Tick:222–226](../native/src/travel_bridge.cpp#L222) 报失败并清除操作名，未同步作废两槽令牌。任务重新运行会扫描残留，但在途旧调用仍有时间窗口。隔离后只在 Alias 都空时回收，F8 的 Rust 资源重试不会直接重置原生旅行槽。
5. **跨区诊断有限。** [Tick:275–305](../native/src/travel_bridge.cpp#L275) 先认定到达；未加载 3D 时跳过实际包检查与停滞采样，总超时仍生效。有 3D 时冲突持续 10 秒或同区/跨区停滞 16/30 秒触发有限重评。`EvaluatePackage` 无法保证取代其他任务。未锁直达门的 `ActivateRef` 仍可能触发其他模组脚本。历史日志中的 Stuck 不足以定位障碍。

Rust 的 [旅行请求](../crates/framework-core/src/native_scenes.rs#L1090) 传递 `radius:max_z:timeout_seconds`，原生桥接受范围 1–4096、1–120、1–1800。返回值 `completed / failed / stuck / timeout / stopped` 与 [Rust 接收端](../crates/framework-core/src/native_scenes.rs#L520) 一致。

## 6. 实机验收

在独立配置启用同一发行包的 ESP、DLL、PEX。分别用新档和已有测试档执行 `sqv TravelQuest`，确认任务运行、空闲时四个 Alias 无残留。用测试图分别验证 A、B 和并发同目标；记录演员、Alias、目标 Cell、实际与期望 Package。对照普通演员、未导入及已导入 NFF 的瑟拉娜。每组覆盖同室、跨门、暂停、战斗、取消、中途存读档和结束后恢复。若受阻，先比对 `[travel] ... package=... expected=...`，再判断是否需要调整包条件或优先级。未取得运行证据前不建议直接升至 100。
