# 08 · 预约与历史访客

参照 [旅人再访规则](samples/demo.visit/manifest.json) 和 [人物、线索与事件](samples/demo.visit/events.json)。把下列对象放在 `story.rules` 的原型 ID 下，字段均必填：

```json
{
  "meeting": {
    "appointmentHours": [1, 2],
    "crossCellHours": 2,
    "durationHours": 3,
    "greeting": "arrival",
    "arrival": true,
    "departure": true,
    "reuseActor": false
  }
}
```

`appointmentHours` 两项依次为访客主动和目标主动的固定提前量。访客上次所在 Cell 与目的地已知且不同时再加 `crossCellHours`，均为 0–720 模拟小时。`durationHours` 是到期后的现场窗口，0.01–720 小时。`greeting` 填语言文件中的键。省略整个 meeting 时沿用即时结算。

预约到期才核对目标状态和地点，成功后记录会面。玩家错过窗口仍可阅读线索。`arrival`、`departure` 控制使用现有旅行桥进、离场；已知目的地缺少入口时允许退回线索。跨区主要使用时间模拟。`reuseActor` 控制线索图交给同一事件紧随的脚本时是否保留现场引用。后续脚本仍须 `bind_actor`。后台身份保存与这个开关独立。

`fromEvent:"demo.visit:first"` 读取**同一目标在该事件 ID 下最近记录的访客**，保存的是稳定身份。想固定首次人物，给初遇原型加 `not completed` 并使用不同的再会 ID。只有原型和有关联访客的来源脚本能提供该记录。找不到记录、模板不可用、人物忙碌或已退出时不会随机换人。跨包复用还需要必需依赖和源包导出，模板要可访问。

对白变体写作 `variants:[{requires,texts}]`，按顺序选第一项命中规则。`texts` 将 `dialogue_line` 节点局部 ID 映射到本包语言键；自动问候用 `greeting`。原型规则先应用，后续脚本规则可以覆盖同名节点。文本替换不改变图结构。需要不同结局时请写独立事件或 `branch`。

## English · Appointments and returning guests

Place the complete `meeting` object above under a prototype ID in `story.rules`. See [demo.visit](samples/demo.visit/manifest.json). `appointmentHours` gives the lead time for guest and subject initiation, in that order. Add `crossCellHours` if the last and destination cells are known and different. Both delays accept 0–720 simulated hours. `durationHours` sets the live window after the deadline (0.01–720). `greeting` takes a locale key. Omit `meeting` for immediate settlement.

At the deadline the framework checks subject and location, then records a successful meeting. A missed window can still leave a clue. `arrival` and `departure` request travel. A missing entrance can lead to a clue-only path. Travel between cells mostly uses simulated time. `reuseActor` keeps the live reference across an immediate handoff within one event. Bind it again in the next script. The background identity persists separately.

`fromEvent:"demo.visit:first"` recalls the last guest for that subject and event ID. To remember the first guest, gate the first encounter on `not completed` and use another event ID for the reunion. Only prototypes and follow-ups with a guest can provide this record. Missing, busy, retired or unavailable guests have no random replacement. Cross-pack recall requires a hard dependency, an export and access to the template.

In `variants:[{requires,texts}]`, the first matching entry maps local dialogue node IDs to locale keys. Use `greeting` for automatic greetings. Follow-up mappings can override prototype mappings. Use `branch` or separate events for changes to the story path.
