# 0.4.0-alpha10 进离场与一键验收 / Verification

**F8 → 常规 → 调试模式**：新档及未保存调试开关的旧档默认关闭，不写入 `NTRFramework.jsonl`。开启后，在「运行日志」选择错误、标准、详细或深度追踪。日志等级只控制记录量，选择测试人物不会自动升档。调试开关和等级随存档保存。

调试模式开放运行日志、开发者测试、已安装的测试工具和「关系模拟 → 显示模拟判定」。开启模拟判定后才显示触发诊断和隐藏剧情信息。关闭调试会停止记录、清空待写队列、关闭模拟判定和悬浮窗、清除追踪目标，保留已有日志文件。

只检查入口时，启用「同行之后」，选好目标后点 **F8 → 开发者测试 → 快速测试：步行进场、重逢对白、离场**。关闭 F8，留在同一室内等访客离场。这个按钮使用两句对白，不启动 SexLab，不改变适配开关。`verify.begin` 的 `mode=route` 表示快速测试；`mode=full` 表示下方完整验收。

按本轮 `run=` 查 `verify.live`：

* 目标在 600 单位内开始测试后，走远到 600–1400 单位时，只要仍在原 Cell、引用有效且 3D 已加载，就会看到 `state=continue`。`state=near` 表示回到近处，`state=missing` 表示本次检查未通过，`distance=-1` 表示无有效距离样本。普通剧情使用 `scene.subject` 记录这些变化。进场寻路期间有独立检查，抵达后才恢复上述检查。
* 复测时可以在访客进场后退到 900 单位左右，等两句对白和离场完成。此时 `nearby=0` 可以与正常演出同时出现。若要完整验收目击，仍需回到双方 600 单位内并保持视线至少 1.5 秒。
* `visit.candidate` 记录候选门、水平距离和高度差。`return_marker` 是对面门指回本室的落点，`nav_portal` 是门口导航三角形的中心，`floor_probe` 是朝室内搜索的备用站立点。`reject=` 表示排除原因；`no_ground` 后的 `invalid/floor/blocked/too_close` 分别统计无效坐标、未命中地面、受阻、离目标太近。
* `visit.entrance` 给出选中门；`door=00000000` 表示未选中。开发测试可继续近身演出，此时寻路验收为 SKIP。`visit.exit` 给出离场目标，另一侧未加载时走到本侧门边。
* `travel=enter` 和 `travel=exit` 记录到达结果、相对起点的最大水平位移 `displacement` 和是否跨区 `crossed`。两段均需成功，每段位移至少 32 游戏单位或变更 Cell，才计 `PASS check=live.travel`。只有到达回执而没有足够位移记为 PARTIAL。开启详细日志可同时查 `travel.sample`、`travel.reject`、`papyrus.ack`。位移证据无法区分行走和其他 Mod 移动角色。

## 完整验收

1. MO2 单独安装 `release/NTRFramework-0.4.0-alpha10.zip`，停用旧框架。保留 `SKSE/Plugins/NTRFramework/Verification`，这里的测试包不进入正常内容包列表。
2. 可选：先运行项目的 `diagnostics/watch.cmd` 收集接下来新增的日志。在 F8 常规中开启调试模式，将运行日志设为标准或更高等级以获得完整验收记录。
3. 开启框架。要做现场测试，启用「同行之后」，在有门的室内等剧情结束，F8 → 开发者测试 → 选中附近成年女性。启用 SexLab 适配时按钮会明确显示双人测试；只测普通会面时先关闭适配。建议使用测试档。
4. 点击「一键验收」，关闭 F8。留在同一区域，靠近双方并保持视线通畅，等访客离场和回收。重新打开 F8 查看汇总。停止测试、读档或超时会中断本轮。

`verify.*` 同样受调试开关和等级控制。「错误」仅记录失败项。按 `session` 和消息中的 `run=` 区分各轮：

* `verify.begin`：版本、目标、适配开关。`verify.check`：每项 PASS / FAIL / SKIP 及原因。
* `installed.pack_loader` 检查本次启动的加载结果。`sandbox.*` 使用隔离人物和模拟回执检查测试包、固定目标、主动交互、跨包与结局、重置和清理、中断、逐渐靠近、预约取消、读档去重、目击和跨区再会。存读档在内存中进行，不改玩家剧情。
* `verify.live`：现场排队、场景编号、旅行、字幕及可选演出回执。`live.*` 检查实际临时访客、进离场、双方可见性、演出结果与资源回收。看不到双方满 1.5 秒或未观察到路线会跳过相应项。未选择目标或场景忙碌会跳过现场阶段。
* `verify.result`：PASS 表示本轮启用项目全部通过，PARTIAL 表示有跳过且无失败，FAIL 表示至少一项失败。只有开始记录时按未完成处理。若 `dropped` 非零，请同时检查日志缺失。关闭 SexLab 时双人测试不计入本轮。

监控报告在 `diagnostics/reports/<时间>/`，优先查看 `acceptance.txt` 和 `summary.txt`；如有失败，保留 `session.jsonl` 便于追查。验收只覆盖上述路径，实际 SKSE 存盘再读、其他内容包的各条剧情仍需单独测试。

### 2026-12-24 实机记录 · 0.4.0-alpha10

开启 SexLab 适配后，完整验收用时 184.998 秒，15 项加载与沙箱检查、7 项现场检查全部通过，无跳过、无质量告警。进场用时 12.661 秒，同区离场用时 4.618 秒，抵达后 210 毫秒完成回收。两段寻路均无重试或绕路。

独立生命周期报告为 `PARTIAL`：本轮未记录到配对的 SKSE 存读档或自然事件从生成到结算的完整过程。跨区离场也需另测。

## F8 剧情档案与触发诊断

* **剧情档案**：按人物查看已公开的线索和预约、已确认的访客、内容包声明的进度与结局、最近的选择或确认记录。选择框或对白进行时显示当前场景状态。选择文字按当前内容包和语言解析，缺少文本时使用通用说明。附近优先，最多显示 48 人，每人最近 6 条决定或确认；历史沿用 128 条滚动记录，剧情进度独立保存。姓名在当前读档会话中缓存，尚未遇到时显示稳定 ID。
* **触发诊断**：在「关系模拟」打开「显示模拟判定（含隐藏信息）」。用「运行日志」选择追踪人物；未选时按标识顺序取附近人物，若附近无人则取已登记人物。页面列出包加载与依赖问题、待办、重试和冷却时间、人物资格、阶段、需求、地点、关系保护和剧情池等限制。最多检查 64 个启用的定义。显示静态条件通过时，事件仍需实际调度，访客和随机抽取也会影响结果。仅供调试，含剧透。
* **搜索与刷新**：档案、触发诊断、第三方档案和内容包可按文字过滤。刷新请求最新状态，不会启动交互。读入另一份存档时清空过滤词。
* **验收项目数**：完整沙箱和加载检查共 15 项（含过期回执拒绝、证据时限与读档）。加上开启双人适配的全部现场检查合计 22 项。只执行快速路线时仍为 5 项。质量告警独立计数。
* **Verification**: Install the framework separately in MO2. Keep the `Verification` directory. The full suite has 15 loader and sandbox checks, up to 22 including live checks. Quick route mode has five. Quality warnings are counted separately. See [Testing](author/Testing.md) for offline checks and per-launch reports.

## 自然触发和跨存档

一键验收新增 `sandbox.natural_reload_once`（接近自动触发、选择前读档、两次重读后去重）、`sandbox.independent_saves`（在分支前后两份快照之间切换）和 `sandbox.disabled_appointment`（禁用后读档、重新启用、确认计数）。这三项使用隔离沙箱。

实机另用测试档，进入游戏后启动 `diagnostics/watch.cmd`，保持标准或更详细的日志。让一段自动事件自然生成并结算，在新槽存档，读取这个存档。报告中的 `lifecycle.json` 按 `snapshot` 对应 SKSE 写入和读回，比较剧情计数及模拟时间；记录自动生成、预约、履约、取消和结算。`matched` 是摘要相同的读档次数；`completed` 只统计本次游戏会话中观察到生成或履约后又结算的事件。自动验收成绩不计入实机证据。

`PASS` 要求同次启动内有匹配的存读档和自然事件生成、结算。首次加载外部旧档单独计数，之后无法配对、丢失日志或没有自然结算为 `PARTIAL`；摘要不一致或同一分支重复结算为 `FAIL`。也可执行 `node diagnostics/lifecycle.cjs 早期.jsonl 后期.jsonl`，按时间顺序传入互不重叠的日志，输出最后一次启动的结果。

## 质量告警

`verify.quality` 记录慢旅行（单次超过 30 秒）、重试、绕路、持续包冲突（采样达到 5 秒）、备用离场、没有路线和回收超过 2 秒。`verify.result warnings=` 单独计数，成功绕路可以 PASS。`verify.phase` 列出当前超时预算，按世界更新时间估算，单次间隔最多计一秒。队列 45、进场 100、对白 120、外部演出 1920、离场 135、回收 60 秒，总上限 2400 秒。底层 AI 与外部适配器仍有独立超时。

监控器在同一报告目录额外生成 `boot-序号.txt` 和 `verification-启动序号-轮次.txt`，从监控开启后计数。总表保留完整历史。`perf` 每约 5 秒汇总平均和峰值耗时，单次超过 16 毫秒立即上报；静止目标约 1.5 秒更新一次，移动或状态变化及时更新。

## 离场与读档恢复

* 同区固定出口连续 20 秒未缩短 32 单位时记录 `travel.detour` 并重新评估 AI。再次绕路、卡住或超时可在释放旧 Alias 后尝试一次其他门（`visit.reroute`、`visit.alternate`，最多再走 30 秒）。不会因移动中的会面对象走远而套用固定出口规则。原门不能使用时优先重新选门。
* `resource.defer` 表示仍有占用或在等待删除许可。离场后连续检查三次，再按常规周期重试。读档后 `recovery.remap` 记录重新映射、隔离数量及是否等待释放。无法确认归属的引用只隔离。上次场景的 NPC 尚未释放时暂停新演出，连续失败八次后可在诊断页手动重试。
* 用独立测试档分别在进场、对白、外部演出、离场与预约阶段存新档，再读取该档两次。检查旧回执不会触发新场景，旧临时演员先回收，预约和已完成决定没有重复结算。切换到另一个存档时不应删除前一个存档的对象。开发者场景不会随档恢复。

## English · Live verification and recovery

**2026-12-24 · 0.4.0-alpha10:** With SexLab enabled, all 15 loader and sandbox checks and all 7 live checks passed in 184.998 s, with no skips or quality warnings. Entry took 12.661 s and same-cell departure took 4.618 s, with no retries or detours. Cleanup took 210 ms after arrival. The separate lifecycle report was `PARTIAL`: the session captured neither a matching SKSE save/load pair nor a natural event from generation through settlement. Cross-cell departure remains untested.

Enable **F8 → General → Debug mode** to access Runtime logs, Developer tests, installed probes and simulation diagnostics. New saves and older saves without an explicit debug switch default to silent. Under Runtime logs choose Errors, Standard, Detail or Trace. Use Standard or higher for full verification logs. Selecting an actor leaves the level unchanged. The switch and level persist per save. Disabling debug mode discards queued entries, turns off the overlay and simulation diagnostics, clears the target and leaves existing files intact.

Use a separate MO2 profile and a test save. Enable only one framework version and its ESP. Keep the `Verification` folder. For a live run, enable `ntr.relationships` and pick a nearby eligible adult woman indoors near a door. In F8 → Developer tests, choose quick travel for two lines of dialogue and departure, or full verification for the sandbox and live checks. Disable the optional SexLab adapter for a standard meeting. Close F8 and remain in the original cell until cleanup. Stopping, loading a save or exceeding a timeout interrupts the run.

Start within 600 units. An ongoing scene can continue within 1,400 units if the reference remains loaded in the same cell. For witnessing, stay within 600 of both actors with clear sight for at least 1.5 seconds. A travel pass requires arrival on both legs and at least 32 horizontal units of displacement or a cell change on each. Displacement alone cannot identify another mod moving an actor.

`verify.begin`, `verify.check`, `verify.live` and `verify.result` share a run number within a launch. PASS means all enabled checks passed. PARTIAL means at least one skipped check and no failures; expect this without a target. FAIL means a failed check. A missing result is an incomplete run. Quality warnings, including slow travel, detours and cleanup over two seconds, are separate. Inspect `visit.candidate`, `visit.entrance`, `visit.exit`, `travel.sample` and `papyrus.ack` for route issues.

For natural events, run `diagnostics/watch.cmd` with standard logging or higher. Observe an automatic event through settlement, save to a new slot and reload that slot. Check `diagnostics/reports/<time>/` for `acceptance.txt`, `lifecycle.json`, `health-N.json` and `session.jsonl`. A lifecycle pass needs matching save/load evidence and natural settlement in the same launch. The first external load is counted separately. Missing evidence gives PARTIAL; mismatches or duplicate settlements on one branch give FAIL. Sandbox checks use simulated receipts and in-memory saves.

Repeat with separate saves during arrival, dialogue, departure and scheduled meetings. Check for duplicate settlements, stale receipts and leaked actors across saves. Eight failed cleanup attempts suspend automatic retries. Retry from Diagnostics after the actor is free. Unknown ownership stays isolated. Review logs for names, locations and story spoilers before sharing.

## 0.2.2-test 实机诊断（历史说明）

1. 在 MO2 测试配置中单独安装 `release/NTRFramework-0.2.2-test.zip`，启用模组和 `NTRFramework.esp`，避免旧 DLL、PEX 或网页覆盖新版。需要 Skyrim SE 1.5.97、对应 SKSE、Magelight 1.7.1+ API v4。默认内容包只有 `ntr.relationships`。瑟拉娜旅行按钮需要另装 `examples/ntr.scene-example` 到 `SKSE/Plugins/NTRFrameworkPacks/` 下，保留 `ntr.scene-example` 目录。该示例也会在切换区域时触发信使，建议用测试档。
2. 如需保存本轮报告，进游戏前双击项目中的 `diagnostics/watch.cmd`，保留窗口。它依赖 Node.js，用当前整合包目录结构定位游戏，并通过 Windows 文档目录查找 Papyrus 日志。也可用 `node diagnostics/watch.cjs "游戏根目录" "Papyrus.0.log 完整路径"`。它只读启动后新增的行，不改 INI，Papyrus 未开启日志时仍可监控框架。Ctrl+C 结束。
3. 用 MO2 启动 SKSE。按 F8 → 运行日志 → 详细 → 打开游戏内诊断悬浮窗。关闭菜单恢复游戏。选中附近列表中的一人会切到深度档；取消选择后可手动降档。设置跟随 SKSE 存档，旧档默认标准、隐藏悬浮窗。启动及读档应用设置前使用默认配置。仅开悬浮窗无需运行监控器。
4. 复现问题后记下时间和演员。监控器每 250 ms 读一次，`diagnostics/reports/<启动时间>/` 内有完整 `session.jsonl`、按主题计数的 `summary.txt`，有报警时另存 `alerts.txt` 和 `context.jsonl`（最多前 50、后 30 条，连续报警延长窗口）。报告不自动删除。仅筛选含 NTRFramework、NTRTravelBridge 或 NTRSexLabBridge 的外部 Papyrus 行，不会关联完整调用栈。

## 档位与开销

|等级|记录内容（逐级累加）|
|---|---|
|调试关闭|不记录框架日志，隐藏调试工具，清空待写队列|
|1 错误|任务异常、请求拒绝、卡住、包冲突、存档错误、主线程一次框架更新超过 16 ms 等；主动停止也可能出现告警|
|2 标准|加载、存读档、跨区、模拟摘要、事件、旅行请求与约 2 秒一次采样、Papyrus 派发与回执、SexLab 生命周期|
|3 详细|剧情节点、关系及需求、概率与抽取、资源、UI、工作线程耗时，旅行采样间隔下限 500 ms|
|4 深度追踪|额外追踪指定演员的坐标、速度估计、战斗、包与插件，活跃时约每秒 5 次；其他模块仍保留详细日志|

游戏根目录 `NTRFramework.jsonl` 取代旧 `NTRFramework-resource.log`。约每 200 ms 批量写入，当前文件达 8 MiB 后下批轮转，最多保留 3 份历史。进程突退可能丢失末批。队列上限 2048 条，`dropped` 标记丢失，`sim.limit` 记录模拟细节限流。监控器的独立报告不受轮转限制。日志含角色名、插件、位置与未揭示剧情，分享前请检查。

## 定位旅行问题

- 没有新日志：先查 `skse64.log` 的 DLL 加载结果与游戏目录写权限。`esp` 的 `running` 表示检测到任务运行和原生桥注册，另查 A/B 是否非零。缺少 DLL 时无法在游戏里自行报警。
- 以 `session`、`op` 串联 `travel.request → papyrus.ack → travel.sample → travel.cleanup → papyrus.ack → travel.end`；`papyrus.send` 用 `slot/token` 对应。`observed_ms` 包含等待主线程采样的时间。`travel.reject` 表示请求没有被受理。
- `expected` 是插件局部 ID，`actual` 为运行时 ID。以 `travel.conflict` 的同格式 ID 和 `owner` 判断包是否不同。编辑器名称可能为空。跨 Cell 的 `distance/dz=-1` 表示不可直接比较；3D 未加载时不查询实际包。包不符无法单独证明具体模组有缺陷。
- `travel.stall` 表示采样期间位移不足，`travel.timeout` 检查回执及目标，`travel.alias` 检查引用是否失效。悬浮窗显示最近一次旅行采样和约 10 秒的最近告警；并发槽以文件为准。`perf` 统计框架更新耗时，不代表整帧耗时。
