# 11 · 存档、重置和迁移

所有操作均作用于本框架当前存档状态。先另存，结束场景和离场后，在 F8 确认操作，再另存保留结果。设置、人物基础关系、长期访客身份和累计会面保留。已经发生的世界变化、其他 Mod 的任务、装备和记录不回滚。

| 操作 | 一次性触发与冷却 | 剧情变量、选择、结局 | 事件待办、预约、断点和历史 |
|---|---|---|---|
| 内容包 → 重置触发 | 恢复该包重玩资格，重置池计数和冷却 | 保留 | 保留 |
| 内容包 → 重置剧情 | 恢复该包初始资格 | 清除本包专属状态 | 清除本包来源事件 |
| 内容包 → 清理事件 | 保留 | 保留 | 清除本包来源事件 |
| 存档清理 → 清理本 Mod 的事件 | 保留 | 保留 | 清除框架全部事件 |

`completed` 是剧情事实，重置触发不会令 `not completed` 变为真。需要从头走完整分支时用重置剧情。清理按来源事件划分，一条来源事件中附带的后续脚本随来源处理。作者不要将剧情进度只存在共享关系数值里。老版本没有归属的关系决定无法精确按包删除。

自动重复默认关闭。开启后，已完成的一次性自动独立脚本需离开至少 1 模拟小时再返回；先进入约 1400 单位范围再靠近到 600 也能取得资格。主动脚本须由玩家再次点选，来源脚本须有新来源事件。人物条件、状态门槛、保护设置和冷却仍然生效。

SKSE 共存档保存最近 128 条事件摘要及独立的长期事实。旧档能从尚存的摘要补回来源完成、访客和确认记录，无法推算已轮转丢失的选项。内容包升级时保留旧 ID、节点、结果和文本引用；仅在确认兼容后把旧版完整版本号加入 `story.compatibleSaves`。缺包或版本不匹配的旧待办暂停，恢复兼容版本后可继续。格式 1 按 API 0.1.0 读取；不含 `story` 的格式 2 仍可声明支持 0.2.0。新版写出的状态不承诺能由旧 DLL 读取。

## English · Saves, resets and upgrades

Make a separate save, finish active scenes and departures, confirm the operation in F8, then save the result separately. The scope is this framework's state in the current save. Settings, underlying relationships, guest identities and meeting totals remain. World changes, equipment and other mods' quest records remain in place.

| Operation | Effect |
|---|---|
| Rearm triggers | Restore eligibility and reset pool counts and cooldowns. Story facts and existing events remain. |
| Restart story | Restore initial eligibility, clear pack-specific story state and remove events originating in that pack. |
| Clear pack events | Remove its pending events, appointments, checkpoints and history. Preserve story state and eligibility flags. |
| Clear framework events | Apply event cleanup across the framework. |

`completed` is a fact, so rearming cannot satisfy `not completed`. Restart the story to replay such branches. Follow-ups are cleaned with their source. Store progress in dedicated keys: older shared relationship decisions may lack ownership information.

Automatic repeat defaults off. When enabled, a completed automatic one-shot standalone event needs at least one simulated hour away followed by a return. Entering the 1,400-unit vicinity and then moving within 600 units also works. Player actions need another click. Follow-ups need a fresh source event. Eligibility, state, protection and cooldowns still apply.

The SKSE co-save stores 128 recent event summaries plus independent long-term facts. Migration can recover completion, guests and confirmation from retained records only. Preserve IDs, nodes, outcomes and text references. Add exact old versions to `story.compatibleSaves` only after testing. Missing or incompatible content suspends pending events until restored. Schema 1 loads as API 0.1; schema 2 without `story` may still target 0.2. Keep a pre-upgrade save for rollback.
