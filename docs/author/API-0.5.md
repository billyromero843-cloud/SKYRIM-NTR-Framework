# 0.5 任务与编辑器 / Quests and editor

**0.5.0 · Steam Skyrim / SKSE64: 1.5.97 / 2.0.20 · 1.6.640 / 2.2.3 · 1.6.1170 / 2.2.6 · Magelight API v4**

[战斗、分支、物品和并行流程图 / Combat, branches, inventory and parallel flowcharts](Scenes-0.5.md)

## 五分钟入门 / Quick start

1. 解压作者工具包，打开 `quest-editor/index.html`。源码版入口是 `tools/quest-editor/index.html`。默认示例《渡口的暗号》点灯三次后完成目标。修改包 ID、标题和文案。改内部 ID 后手动更新引用。
2. 也可以导入工具包的 `stories/demo.beacon/manifest.json`。点左侧分类、中间卡片、右侧字段。离开输入框应用修改；源码页需点「应用源码」。撤销最多 60 步，关闭前导出 JSON 保存。
3. 「检查」检查常用引用。导出 MO2 ZIP 后先解压到空目录，运行 `.\packcheck.exe ".\SKSE\Plugins\NTRFrameworkPacks" --json`，要求 `ok:true`。传入包文件夹的父目录。检查器验证类型、表达式、图、文本和依赖；实际游戏条件仍需现场验证。
4. 框架包和任务包作为两个 MO2 模组安装。用单独测试档启用 F8 → 常规 → 启用框架、内容包 → 目标包，关闭 F8 一次，等世界刷新后重新打开。查看「任务 · 包名」。无需开启《同行之后》或 SexLab。

1. Extract the author kit and open `quest-editor/index.html` (`tools/quest-editor/index.html` in source). Switch to English. The starter quest finishes after three clicks. Set a unique pack ID and edit the text. Update references manually when renaming internal IDs.
2. Try importing `stories/demo.beacon/manifest.json`. Select a category, a card, then a field. Blur applies a field; use **Apply JSON** in Source. Undo holds 60 edits. Download JSON to keep a draft.
3. **Check** catches common reference errors. Export an MO2 ZIP, extract to an empty folder and run `.\packcheck.exe ".\SKSE\Plugins\NTRFrameworkPacks" --json` on the parent of the pack folders. Require `ok:true`. This checks expressions, types, references, graphs and dependencies. Test live world conditions separately.
4. Install framework and story separately in MO2. Enable the framework and pack in F8 on a test save. Close F8, let the world update, then reopen **Quest · pack name**. Neither After the Journey nor SexLab is required.

编辑器导入内嵌文本的单文件 `quest` 清单或编辑器项目 JSON。带场景的任务请保留 `.quest.json` 继续编辑，安装用 **MO2 ZIP**。导出的多文件清单、已有手写场景图和旧 `story` 包不能直接导入。框架不执行作者的 JS、Lua 或系统命令。

Import a standalone `quest` manifest with inline texts or an editor project. For scenes, keep the `.quest.json` project for editing and install the **MO2 ZIP**. The editor cannot re-import compiled multi-file manifests, arbitrary graphs or legacy `story` packs. The framework runs no author-supplied JS, Lua or shell code.

## 游戏动作 / Game actions

1. 导入 `quest-editor/meeting.quest.json`（仓库：`tools/quest-editor/meeting.quest.json`），打开「游戏动作」。示例《门边的访客》有两个独立的 F8 按钮。第一个在旅店等待访客从附近的门走来，再转身说话。建议站在距可用的门 600 单位内。第二个可选按钮会创建另一名临时访客，单独演示 SexLab。每场结束后回收访客。
2. 在「剧情流程」选中触发规则，点「＋ 游戏动作：前往地点、SexLab…」。也可直接在「游戏动作」添加步骤，再点「创建 F8 启动按钮」。从已有规则调用同一场景时选「后果 → 运行游戏动作」。点步骤跳转至参数，用 ↑ ↓ 调整顺序。
3. 让 NPC 自己走过去用「NPC 前往地点」，需要旅行适配器。目标可选玩家、附近的门或座椅，或填写放置引用 `Plugin.esp:00ABCD`（十六进制，不带加载序号）。旅行超时按现实秒，收到到达回执才继续。让玩家自己走则选「等待进入地点」或「等待靠近目标」，按游戏小时超时；前者判断地点类型，后者检测同区距离和高度差。附近目标在绑定时选定。
4. 人物可选附近角色、固定放置引用或任务生成的 NPC。两种生成步骤都填成年 NPC 基础 ID，都可以「绑定人物」。用「移动 NPC」直接移动本场临时 NPC 或本包永久 NPC。人物、玩家和目的地必须在同一区域。战斗中或人物被其他场景、旅行或演出占用时会失败。
5. 「启动 SexLab 场景」选择 1–5 位不同的已加载成年人物。需启用可用的适配器，玩家确认后才请求；等待 `running` 和 `ended` 回执。`ended` 表示播放已结束，无法判断结束原因。动作不指定动画或标签。
6. 同条规则的其他后果立即执行。需要等场景结束时，点「结果 → 后续规则」新建或跳转，编辑默认的日志后果。例如 `scene.visit.done`。动作失败、跳过或适配器不可用会中止剩余步骤。前台一次运行一个场景，长时间等待会占用前台。确认框本身超时或显示失败时，框架可抑制结果事件，保留手动重试入口。

| 结果 / Result | 触发条件 / When |
|---|---|
| `done` | 全部步骤执行结束 / All steps finished |
| `failed` | 动作失败或超时后，玩家确认失败提示 / Action failed or timed out and the player acknowledged the prompt |
| `unavailable` | 旅行或 SexLab 适配器不可用 / Travel or SexLab adapter unavailable |
| `skipped` | 玩家跳过或关闭 SexLab 确认框 / Player skipped or dismissed the SexLab prompt |

1. Import `quest-editor/meeting.quest.json` (`tools/quest-editor/meeting.quest.json` in source). **The Visitor at the Door** has two F8 buttons. At an inn, stand within 600 units of an accessible door. A visitor walks over, turns and speaks. The separate optional SexLab button creates a new visitor. Temporary actors are cleaned up after each scene.
2. In **Rules**, select a trigger and choose **＋ Game actions: Travel, SexLab…**. Alternatively, add steps in **Game actions** and create an F8 launch button. Reuse a scene via **Effect → scene**. Click a step to edit it, then reorder with ↑ ↓.
3. **Send NPC to destination** needs the travel adapter. Choose the player, a nearby door or seat, or a placed reference `Plugin.esp:00ABCD` (local hex ID). Travel uses real seconds and waits for arrival. For the player walking independently, wait for a location type or for same-cell proximity with a radius and height tolerance. These waits use game hours. Nearby targets are selected at bind time.
4. Choose a nearby role, placed actor or generated NPC. Both spawn steps take an adult NPC base ID and support **Bind role**. **Move NPC** directly moves a temporary actor from this scene or a persistent actor from this pack. The player, actor and destination must share a cell. Combat and active scene, travel or performance control block moves.
5. **Start SexLab scene** takes 1–5 distinct loaded adults. It checks the adapter, asks for player confirmation, then waits for `running` and `ended`. The end receipt does not establish why playback ended. Animation and tag selection are outside this action.
6. Other effects in the same rule run immediately. Use **Result → follow-up rule** to wait, then replace the default log effect. Unavailable, skipped and failed steps end the sequence. Only one foreground scene runs at a time, including waits. Keep a manual retry available: if the prompt itself times out or cannot be displayed, the framework may suppress the result event.

## 绑定人物 / Bind role

在「人物」添加人物，例如 `watchman`。打开「游戏动作 → 生成临时 NPC」或「生成永久任务 NPC」，从「绑定人物」选择 `watchman`，也可直接「＋ 新建并绑定人物」。添加「移动 NPC」或「人物对白」，在执行人物中选择 `watchman · keeper`。每个人物只能绑定一个生成步骤。临时人物只能在本场生成后选用，永久人物可在其他场景选用。

绑定期间，人物只指向这个 NPC。编辑器保留原来的附近筛选条件，解除绑定时恢复。未生成、已回收或无法确认身份时，动作失败，不会改选路人。`near.watchman` 检查该 NPC 是否在玩家同区、水平半径内（默认 600）且高度差小于 120。`enter.watchman` 和 `leave.watchman` 在采样发现靠近或离开时触发。人物和关系变量按 `identity`（未指定时按人物 ID）保留，临时 NPC 回收后仍可读取。

工程 JSON 在生成步骤上写 `"role":"watchman"`。导出的 `quest.roles` 以 `{"watchman":{"identity":"keeper","npc":"keeper"}}` 关联本包资源 `demo.resident:keeper`，场景可用 `bind_actor.reference` 的 `"role:watchman"`。`npc` 是本包资源的局部 ID，不能同时用 `filter` 或 `references`。声明绑定不会自行生成 NPC。

Add `watchman` in **Roles**. Choose it under **Bind role** in either spawn step, or select **Create and bind role**. Choose `watchman · keeper` for movement or dialogue. A role can be assigned to one spawn step. Temporary actors are available after creation in the same scene. Persistent actors can be used in later scenes.

Binding pauses nearby selection until you unbind in the editor. Missing actors cause action failure. `near.watchman` checks the same cell, a horizontal radius of 600 by default and a vertical difference under 120. `enter.watchman` and `leave.watchman` follow proximity samples. Actor and pair variables retain their `identity` or role ID even after cleanup.

Projects store `"role":"watchman"` on the spawn step. Exported `quest.roles` uses `{"watchman":{"identity":"keeper","npc":"keeper"}}` and `bind_actor.reference` accepts `"role:watchman"`. Use a local NPC resource ID without `filter` or `references`. Binding alone does not spawn the NPC.

## 永久任务 NPC / Persistent quest NPCs

本教程使用 **0.5.0 的 DLL、编辑器和 packcheck**。内容 API 仍为 `^0.5.0`。用作者包里的 `quest-editor/resident.quest.json` 继续编辑，或安装独立 `Keeper-of-the-Old-Bridge-*.zip`。在单独测试档的 F8「任务 · 旧桥的守望者」中点「请守望者现身」，关闭 F8，等对白结束。另存读回后，在同一区域点「与守望者交谈」，守望者会移动到玩家身边再说话。最后点「送别并移除守望者」，等清理完成后再存档。

1. 在一个场景中添加「生成永久任务 NPC」。填写稳定 ID、成年 NPC 模板的插件内十六进制基础 ID、双语姓名和首次生成位置。每包最多 32 名。首次执行时玩家和目标需在同一区域并有可站立的空地。
2. 在其他场景的执行人物或参与者列表选择绑定人物或「任务 NPC · ID」。再次运行生成步骤会复用原人物，保留其当前位置。直接引用一个尚未创建、已死亡或当前不可用的人物会走失败分支。跨区寻路用「NPC 前往地点」，同区直接移动用「移动 NPC」。
3. 这个人物属于当前存档和包，跨场景、剧情结局、清理事件及停用包保留。它使用原模板的 AI 和生死规则，不自动成为随从、无敌角色或固定站岗者。发布后保持包 ID、人物 ID 和基础模板稳定。读档无法确认归属时会隔离记录，禁止覆盖、复制或误删。
4. 在后续规则中选「后果 → 移除永久任务 NPC」。移除会等待场景结束和占用解除；清理完成后重新执行生成步骤会产生新人物。「重置剧情」同样会移除这个包的永久人物。卸载包或框架前请先另存，移除人物，确认清理完成。仅停用不会移除。

Use the **0.5.0 DLL, editor and packcheck** with `^0.5.0`. Import `quest-editor/resident.quest.json` or install `Keeper-of-the-Old-Bridge-*.zip`. On a separate save, open **F8 → Quest · Keeper of the Old Bridge**, meet the keeper and close F8. After the line ends, save and reload, then speak to him in the same cell. He moves to the player before speaking. Try dismissal last and wait for cleanup before saving.

1. Add **Spawn persistent quest NPC** once. Set a stable ID, an adult NPC base (local hexadecimal ID), localized display name and initial anchor in the player's cell with space to stand. Limit: 32 per pack.
2. Select the bound role or **Spawned NPC · ID** in later steps or other scenes. Repeating the creation step reuses the original actor at their current position. An ordinary reference cannot create a missing actor. Use travel to approach from another cell or **Move NPC** within the cell.
3. Actors persist per save and pack across scene endings, quest completion, event cleanup and disabling a pack. They retain their template AI and mortality. Keep IDs and templates stable. Unresolved save mappings are isolated and block replacement and deletion.
4. Use **Effect → dismissNpc** after a scene. Removal waits for active scenes and leases to end. Restarting the story also removes its persistent actors. A subsequent creation after cleanup produces a new actor. Dismiss or reset and verify cleanup on a separate save before uninstalling.

资源、创建节点、后续绑定节点和移除后果分别如下（四行独立片段）。仅 `quest` 包可引用本包的 `persistent` NPC。省略 `target` 只绑定已有实例。`recreateIfMissing` 保持 `false`。

Resource, creation action, later binding and dismissal effect (four separate fragments). Use a local persistent definition in a quest pack. Omit `target` for bind-only access. Leave `recreateIfMissing` false.

```jsonl
{"type":"npc","id":"demo.resident:keeper","template":{"plugin":"Skyrim.esm","formId":95500},"name":{"owner":"demo.resident","key":"npcName1"},"lifetime":"persistent"}
{"type":"quest_npc","data":{"id":"keeper","slot":"speaker","target":"player"}}
{"type":"quest_npc","data":{"id":"keeper","slot":"speaker","allow_other_cell":false}}
{"dismissNpc":"keeper"}
```

## 最小示例 / Minimal `author.bell/manifest.json`

```json
{
  "id":"author.bell","version":"1.0.0","schemaVersion":2,"frameworkApi":"^0.5.0",
  "title":{"owner":"author.bell","key":"title"},"defaultLocale":"en-US",
  "texts":{
    "en-US":{"title":"The bell","ring":"Ring","count":"Chimes","answer":"Someone answers."},
    "zh-CN":{"title":"夜钟","ring":"敲钟","count":"钟声","answer":"远处有人回应。"}
  },
  "quest":{
    "variables":{"n":{"initial":0,"min":0,"max":3}},
    "panels":[{"label":"count","value":"n","max":3},{"label":"ring","action":"ring","visible":"n < 3"}],
    "rules":[
      {"on":"action.ring","if":"n < 3","do":[{"set":{"target":"n","value":"n + 1"}}]},
      {"on":"change.n","if":"n == 3","do":[{"log":"answer"},{"notify":"answer"}]}
    ]
  }
}
```

`texts` 每种语言直接写键值表。仍可使用 `locales` 外部文件，同一语言只声明一次。大包可写 `"chapters":["intro.json","end.json"]`；每个文件直接写 `quest` 内部的字段。先读主文件，再依次追加章节规则和面板；变量、角色、目标禁止重复。最多 32 章，每文件 1 MiB。兼容旧包，不必改写旧 `story`。

`texts` maps locales to string tables. External `locales` files are supported; declare each language only once. Use `"chapters":["intro.json","end.json"]` to split a larger quest. Each file contains the contents of `quest` directly. Rules and panels append in order after the manifest. Variables, roles and objectives must have unique keys across chapters. Maximum 32 chapters, 1 MiB per file. Old `story` packs still load.

## 数据与表达式 / Data and expressions

```json
{
  "roles":{"witness":{"filter":"follower","radius":500},"keeper":{"identity":"keeper"}},
  "variables":{
    "guilt":{"scope":"actor","initial":0,"type":"float","min":0,"max":100},
    "trust":{"scope":"pair","initial":50},
    "reported":{"initial":false},"answer":{"initial":""}
  }
}
```

- `initial` 必填。`type` 可指定 `int`、`float`、`bool`、`string`；省略时由初值推断。整数可升为浮点数。数值写入按 `min/max` 截断。字符串最多 512 字节。ID 使用字母、数字、下划线，不能数字开头，最长 48 字节。
- 默认全局 `reported`；人物 `witness.guilt`；有向边 `witness.keeper.trust` 和 `keeper.witness.trust` 独立。状态按稳定身份保存，换人不会继承前人的关系。用字符串表示关系类型、布尔值表示有无关系。每包最多 256 个变量定义、32 个角色、2048 个已写值。
- `identity` 声明逻辑人物，不生成 NPC。动态角色从现有成年候选快照中选择同区 600 范围内最近的未选人物，按角色名顺序分配。`filter` 可选 `female/male/follower/spouse/manual`，`references` 可指定放置引用列表，如 `["Skyrim.esm:0E1BA9"]`。用 `near.witness && witness.guilt > 10` 保护未绑定访问。离开事件使用旧绑定，进入事件使用新绑定。
- 运算符 `+ - * / % ! == != < <= > >= && ||`、括号、`min/max/abs/clamp/floor/round/random`；`/` 和 `random(lo,hi)` 返回浮点数。布尔短路。用 `\"open\"` 在 JSON 表达式中写字符串常量。预览不消耗存档中的随机状态。单表达式最多 512 字节、96 个解析步骤、24 层。

- `initial` is required. Infer the type or declare `int`, `float`, `bool`, `string`. Integers can widen to floats. Numeric writes clamp to optional `min/max`. Strings: 512 bytes. IDs: up to 48 ASCII letters, digits and underscores; no leading digit.
- Address globals as `reported`, actor fields as `witness.guilt` and directed pairs as `witness.keeper.trust`. The reverse edge is independent. Values follow stable identities across casting changes. Use strings for relationship kinds and flags for membership. Per pack: 256 declarations, 32 roles and 2048 written values.
- `identity` creates a logical character without spawning an NPC. Dynamic roles choose distinct nearest available adults from the existing local sample within 600 units, in role-name order. Use `filter` or placed `references` as above. Guard unbound reads with `near.witness && witness.guilt > 10`. Leave events see previous bindings; enter events see the new ones.
- Operators and functions are listed above. Division and `random(lo,hi)` return floats. Boolean evaluation short-circuits. Escape string literals inside JSON expressions. Preview reads do not advance saved randomness. Limit: 512 bytes, 96 parse steps, 24 nested levels.

## 事件 / Events

| `on` | 语义 / Meaning |
|---|---|
| `start` | 当前包首次运行或重置后 / first active sample or restart |
| `hour` | 跨过模拟小时边界。快进合并一次 / simulated hour boundary, coalesced during fast-forward |
| `cell`, `location`, `weather`, `combat`, `gold` | 两次有效世界采样间的变化 / changes between valid samples |
| `sleep`, `wait` | 未中断的睡眠或等待结束 / uninterrupted sleep or wait ended |
| `enter.ID`, `leave.ID`, `change.ID` | 角色绑定变化、变量值实际改变 / role changes, actual variable changes |
| `action.ID`, `signal.ID`, `task.ID` | 可见按钮、内部信号、后台任务到期 / visible button, internal signal, timer due |
| `note.ID`, `scene.GRAPH.RESULT` | 打开有效字条、本包场景成功结束 / validated note opened, own graph completed |
| `mod.ID` | SKSE 外部输入，正文 `event.data` / external SKSE input with string payload |

世界查询 / World reads: `world.cell`, `world.location` (runtime FormIDs), `world.hour`, `world.weekday`, `world.weather` (`dry/rain/snow`), `world.combat`, `world.interior`, `world.hours` (per-pack simulated clock), `player.gold`, `player.level`, `player.speech`, `player.sneak`, `player.illusion`, `near.ROLE`, `busy.TASK`, `objective.ID`. 缺失值不会伪装成已知观测；读取缺失字段报错。/ Unavailable fields cause an evaluation error.

## 后果与任务 / Effects and tasks

每条规则的 `if` 是可选布尔表达式。`do` 依序执行；同一事件的后续规则能读取前面已写值。派生信号按队列处理。单次派发超过 256 步、整数溢出、除零或未绑定访问会撤销该次状态和未发出的请求。自动规则出错后本次会话暂停该任务，并在 F8 显示原因。外部操作已经执行的部分不能回滚。

`if` is optional and boolean. `do` runs in order. Later handlers see earlier writes; derived signals are queued. A 256-step overflow, integer overflow, division by zero or unbound read rolls back that dispatch including unsent requests. Automatic rule errors pause that pack for the session and show in F8. Already executed world effects cannot be rolled back.

| 单个 `do` 元素 / One effect | 用途 / Purpose |
|---|---|
| `{"set":{"target":"witness.guilt","value":"witness.guilt + 2.5"}}` | 带类型写入 / typed assignment |
| `{"objective":{"id":"find","status":"active"}}` | `objectives` 中声明 `{"find":"labelKey"}`；状态 / states: `hidden`, `active`, `done`, `failed` |
| `{"log":"textKey"}`, `{"notify":"textKey"}` | 最近 64 行任务日志、游戏通知 / last 64 entries, in-game notification |
| `{"place":{"id":"letter","title":"titleKey","body":"bodyKey"}}` | 世界刷新时在玩家身边放置可读字条，每包 16 个 / place a readable note near the player on update, up to 16 |
| `{"remove":"letter"}` | 回收本包字条 / release an owned note |
| `{"scene":"visit"}` | 将本包已注册场景排入单前台队列 / enqueue a registered local graph |
| `{"emit":"ready"}` | 发送 `signal.ready` / enqueue internal signal |
| `{"fork":{"task":"a","hours":1}}` | 启动独立模拟计时，到期触发 `task.a` / start a timer that fires `task.a` |
| `{"join":{"tasks":["a","b"],"signal":"ready"}}` | 两个已启动任务均结束后发送信号 / signal once both running tasks finish |
| `{"cancel":"a"}` | 取消任务及等待它的汇合 / cancel the timer and dependent joins |
| `{"send":"finished"}` | 异步发送 SKSE ModEvent / asynchronous SKSE output |

并行指可同时计时和分派逻辑，现场场景仍串行。每包最多 64 个计时任务、64 个汇合。同名任务不能重复启动。任务按到期时间和名称排序；到期时重新读取当前绑定。停用包暂停时钟。重置会清除本包任务数据，清理事件会取消计时和汇合。更换包版本时旧 `quest` 暂停，需在独立存档中明确重置剧情。

Timers run concurrently; foreground scenes run serially. Up to 64 timers and 64 joins per pack. Each running task name must be unique. Due tasks run by deadline then name and use current role bindings. Disabling pauses the clock. Restart clears pack state; clearing events cancels timers and joins. Changing the pack version suspends the old quest until explicitly restarted on a separate save.

场景图中 `bind_actor.reference` 可写 `role:witness`，`branch`、`wait_until` 的 `predicate` 可写 `quest:near.witness && witness.guilt > 10`。面板 `label` 是文本键，`visible` 是条件，`action` 是动作名，`value` 是只读表达式，加 `max` 显示进度。按钮和数值分行定义。

Use `role:witness` in `bind_actor.reference`, and `quest:near.witness && witness.guilt > 10` in `branch` or `wait_until` predicates. A panel has a `label` text key, optional `visible` condition and either an `action` button or a read-only `value` expression. Add `max` for a progress bar.

## ModEvent 与实测 / Integration and live checks

Papyrus：`SendModEvent("NTRFramework_In", "demo.beacon|witness|confirm")`。只会投递给已启用、已初始化并订阅 `mod.witness` 的包。正文最长 512 字节。监听 `NTRFramework_Out`，`strArg` 为 `demo.beacon|finished`。事件无身份认证，不要用作授权凭据。

Use the call above to reach an enabled and initialized pack subscribed to `mod.witness`. Payload limit: 512 bytes. Listen for `NTRFramework_Out` with `strArg` equal to `demo.beacon|finished`. Events are unauthenticated; treat them as untrusted data.

**《北塔的两盏灯》**：启用后从专属 F8 页派出调查。1 模拟小时后检查 1/2，另存、读取，再过 1 模拟小时检查 2/2。查看脚边的信或页面副本，选择交出或隐去姓名。不发送外部事件时，两条路线信任分别为 15、65。再次读档检查没有重复信件和结算。两位调查员为逻辑人物。

**Two Lights at North Tower**: dispatch both investigators from the dedicated F8 tab. After one simulated hour check 1/2, save to a new slot, reload, then advance another hour to 2/2. Open the letter or F8 copy. Give it to the guards or withhold the name. Without external events, trust ends at 15 or 65 respectively. Reload again and check for duplicate letters or settlement. Both investigators are logical characters.
