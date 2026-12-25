# 10 · 跨包联动

两个可运行的样本：[发布方](samples/demo.mystery/manifest.json) 和 [读取方](samples/demo.news/manifest.json)。同一人物先调查、选择归还、完成归还事件，之后才出现“询问镇上的传闻”。

1. 提供方将允许外部读取的完整键列在 `story.exports` 中。本例为 `demo.mystery:return` 和 `demo.mystery:stage`。导出事件 ID 也允许按该 ID 查询完成、结果、知情、目击和访客记录。需要隐藏的状态请用单独的私有键。
2. 消费方写 `story.optional:["demo.mystery"]`。如果包必须存在，改用 manifest 顶层 `dependencies:[{"id":"demo.mystery","version":"^1.0.0"}]`。两处不要重复声明。硬依赖按版本拓扑加载，缺失、冲突或成环会报告错误。可选依赖仅用于条件数据，不提供图、模板和翻译文件。
3. 读取方用 `all` 同时判断本人物的 `completed` 和 `global` 的 `state`。全局变量按最近写入覆盖；要保证多个目标各自的结局互不影响，用 `actor`，不要用全局变量作唯一判据。
4. 所有写入必须使用声明者自己的命名空间。缺包、停用或未导出时相关条件无法满足；`any` 可提供独立的本地备选。框架在下次筛选时读取状态，没有跨包递归调用。仍需用终点、冷却或次数限制防止反复触发。

联动包独立保留进度。重置提供方会改变读取方今后的资格，不会回滚读取方已结算的剧情。建议用本地独立事件读取导出事实，便于按包独立清理。

## English · Cross-pack data

In [demo.mystery](samples/demo.mystery/manifest.json) investigate, choose to return the item and finish the return event. The same subject can then discuss rumors in [demo.news](samples/demo.news/manifest.json).

1. The provider lists full keys in `story.exports`, here `demo.mystery:return` and `demo.mystery:stage`. An exported event ID exposes completion, result, knowledge, witnessing and guest records for that ID. Keep secrets under separate private keys.
2. The consumer declares `story.optional:["demo.mystery"]` or a required top-level `dependencies:[{"id":"demo.mystery","version":"^1.0.0"}]`. Choose one. Hard dependencies load in dependency order and reject missing versions, conflicts and cycles. Optional providers supply condition data only.
3. Use `all` to combine actor completion with a global state. Global writes replace the previous value. Use actor scope for independent endings.
4. Write only in your own namespace. Missing, disabled or unexported data cannot unlock a condition. Use `any` with an independent local fallback. Reads occur at selection time. Add endings, cooldowns or limits to prevent repeated activation.

Each pack retains its own progress. Resetting a provider affects future eligibility and leaves settled consumer events intact. Read exported facts from local standalone events to simplify cleanup.
