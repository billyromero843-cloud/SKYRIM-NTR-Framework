# 12 · 离线验收和排错

作者工具包解压后，在该目录打开 PowerShell：

```powershell
.\packcheck.exe .\samples
.\packcheck.exe "D:\MyMod\SKSE\Plugins\NTRFrameworkPacks"
```

第一条应有六个 `OK`。第二条替换为实际路径，把必需依赖放在同一父目录。退出码 0 表示所有子包通过加载器，1 表示存在错误或没有包，2 表示缺少目录参数。检查器不会启动 Skyrim、访问游戏存档或运行剧情。通过加载仍可能有写错的状态键、不可达分支、无效游戏记录和缺少入口等问题。

| 症状 | 先检查 |
|---|---|
| 找不到包 | `manifest.json` 路径与目录名、编码、版本范围、默认语言、依赖是否一起安装 |
| `invalid story rule` | 是否误用图 ID、写入外包键、把 meeting 放到脚本上、对 retry 结果写入状态 |
| `choice does not match outcome path` | 从每个带 decision 的终点向前追溯最近的选项 ID；不同名就指定 `choice` |
| F8 没有按钮 | 框架和包是否启用；行动是否属于 player；当前人物、距离、条件、一次性标记和原待办 |
| 无法再次触发 | 查 `not completed`、池次数、阶段、冷却及访客可用性；重置触发保留剧情状态 |
| 有信但没看到人 | 检查会面窗口、Cell、地点、基底、入口及旅行桥。错过约定可保留线索 |

游戏日志位于 SkyrimSE.exe 所在目录的 `NTRFramework.jsonl`。确认 `startup` 版本，按需开启开发日志，查看 `scene.node`、`sim.result`、`visit.result`、`events.rearm`、`story.reset`、`events.purge` 和 `events.clear`。F8 一键演出测试使用提供了 `testCaptions` 的已启用包和内建测试图，不能代替自编剧情验收。实际视线、门、NavMesh、插件覆盖和外部演出回执只能在游戏中确认。

## English · Offline checks and troubleshooting

Run the PowerShell commands above from the extracted author kit. Expect six `OK` entries for `samples`. Point the second command at the parent containing your packs and their hard dependencies. Exit codes are 0 for success, 1 for a loader error or no packs, and 2 for a missing argument. The tool does not start Skyrim, read saves or execute scenes. Check state spelling, reachable branches, game forms and entrances separately.

| Symptom | Check first |
|---|---|
| Missing pack | Manifest path, folder name, encoding, version range, default locale and dependencies. |
| `invalid story rule` | Event ID, namespace, meeting on a prototype, and no changes on retry. |
| `choice does not match outcome path` | Trace the last choice before each decision. Set `choice` if IDs differ. |
| Missing F8 action | Enabled framework and pack, `when:"player"`, subject, distance, conditions, one-shot flags and pending events. |
| Cannot repeat | `not completed`, pool limits, stage, cooldown and guest availability. Rearming preserves story facts. |
| Clue without guest | Meeting window, cell, location, base form, entrance and travel bridge. A missed meeting can still leave a clue. |

Check the `startup` version in `NTRFramework.jsonl` beside SkyrimSE.exe. Enable developer logging as needed and inspect the topic names above. F8 verification uses built-in graphs and an enabled pack with `testCaptions`. Test custom stories separately. Actual sight lines, doors, NavMesh, plugin overrides and external scene receipts require in-game verification.
