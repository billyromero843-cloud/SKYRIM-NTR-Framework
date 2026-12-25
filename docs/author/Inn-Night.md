# 旅店夜话 / Inn Night · 1.2.0

独立双语短篇，ID `ntr.inn.night`，格式 2，内容 API `^0.4.0`。源码在仓库 `packs/ntr.inn.night`，作者包内为 `stories/ntr.inn.night`。这是多文件场景图示例，使用文本编辑器与 `packcheck`。0.5 单文件编辑器不能导入此包。

Standalone bilingual story, schema 2, content API `^0.4.0`. Source: `packs/ntr.inn.night` in the repository or `stories/ntr.inn.night` in the author kit. Edit these multi-file graphs in a text editor and run `packcheck`. The 0.5 single-file editor does not import this format.

## 开始 / Start

1. 用 MO2 单独安装 `Inn-Night-*.zip`。确保虚拟 `Data/SKSE/Plugins/NTRFrameworkPacks/ntr.inn.night/manifest.json` 只有一份。保留框架安装，另存测试档。重启 SKSE，F8 → 常规启用框架，内容包中启用《旅店夜话》。
2. 靠近符合条件的成年女性当前随从、潜在随从或手动登记对象，例如简拉萨。F8 → 主动交互 → **旅店夜话：陌生的气味**。关闭 F8 进入剧情。后续步骤都找同一个人。物证和结局在剧情档案中查看。
3. 旅店地点由文字交代，没有强制移动、地图标记或原版任务。建议在旅店内游玩。无需《同行之后》或 SexLab。目击时只有选择「留在门口」且已启用可用的 SexLab 才会尝试演出；使用临时访客，无法演出时继续文字路线。

1. Install `Inn-Night-*.zip` separately in MO2, with exactly one `Data/SKSE/Plugins/NTRFrameworkPacks/ntr.inn.night/manifest.json`. Keep the framework installed. Use a separate save. Restart SKSE, enable the framework in F8 → General and enable **Inn Night** under Content packs.
2. Approach an adult female current or potential follower, or a manually registered subject such as Jenassa. Choose **Interactions → Inn Night: An unfamiliar scent**, then close F8. Return to the same person for every step. Check the story archive for evidence and endings.
3. The inn is a narrative setting; there is no forced travel, map marker or vanilla quest. Playing indoors at an inn is recommended. Neither After the Journey nor SexLab is required. Only **Stay** with the adapter enabled and available attempts staging with a temporary visitor. Text covers unavailable or failed staging.

## 路线（剧透） / Routes (spoilers)

记下气味 → 问起衣领上的气味。下表时间为模拟小时，受倍率影响。选择前另存，以便切换路线。暂时不问或关闭对话不会授予证据或结算决定；一小时后在同一人物附近等待重试。

Note the scent, then ask about it. Times below are simulated hours and depend on time scaling. Save before choosing to explore another route. Deferring or dismissing a prompt grants no evidence or decision. Stay near the same subject for a retry after one hour.

| 选择 / Choice | 下一步 / Next | 结局事件 / Ending event |
|---|---|---|
| 信任 / Trust | 3 小时后听解释，接受或怀疑 / Hear her out after 3 h; accept or doubt | `trustReturn` |
| 追问 / Press | 18 小时后再问，超过 36 小时仍可继续 / Ask again after 18 h, including after 36 h | `pressReturn` |
| 调查 → 离开 / Investigate → Leave | 搜房、赴约、离开、收起短笺 / Search, follow the note, leave, put it away | `departure` |
| 调查 → 留下或打断 / Investigate → Stay or interrupt | 2 小时后决定原谅、分开或沉默 / After 2 h forgive, separate or remain silent | `aftermath` |

`story.endings` 统计上述四个事件；同一事件的不同选择用 `result` 区分。结局写入本包记录，不更改原版婚姻。`retryHours` 只写在 `events.json` 中。选择路径检查读取最后一次有效按钮，所以结局确认按钮保留相应的结果 ID，取消分支独立返回 `cancel`。

`story.endings` counts the four events above. Individual decisions within each event use `result`. Endings update pack records and leave vanilla marriage intact. Declare `retryHours` only in `events.json`. The validator checks the last valid choice, so confirmation buttons retain their result IDs and dismissals have their own retry path.

离线验证覆盖两版加载器和模拟宿主路线。仍需在游戏中检查 F8 文本、真实存读档、访客出现与回收。 / Offline checks cover both loaders and simulated routes. Verify F8 text, actual save/load and visitor placement and cleanup in game.
