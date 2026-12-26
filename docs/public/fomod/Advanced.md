# 进阶：让任务从上次完成的地方继续

**0.5.0 · FOMOD** · [English](Advanced.en.md) · [入门](README.md)

在 MO2 左栏右键模组，打开资源管理器。进入 `NTR-Extras/Author-Kit/quest-editor/`，用浏览器打开 `index.html`。以下三个工程都在该目录。修改前下载一份工程副本，使用独立的包 ID 和测试档。

## 1. 分支在哪里汇合？

导入 `crossroads.quest.json`，打开 **游戏动作 → 分支流程图 → route**。向下箭头表示顺序执行，金色箭头表示跳转。

![岔路口的两条路线在 report 汇合](images/branch.png)

上山设置 `ridge=true`，沿河跳到 `bank` 并设置 `ridge=false`。两路在 `report` 调用 `describe`，最后 `visits` 加 1。进入子场景，看看 `when` 为假时如何跳到 `low`。

把沿河选项直接连到 `report`，就会漏掉 `ridge=false`。玩家上次若走过山路，这次会听到错误的对白。点撤销，再在同一测试档先后走两条路。

## 2. 从按钮追到第二场戏

导入 `meeting.quest.json`。原工程中的两个入口各自独立。选择「导出 MO2 ZIP」，解压后查看 `SKSE/Plugins/NTRFrameworkPacks/demo.meeting/`：

- `manifest.json`：在 F8 面板找到 `meet`，跟到规则 `action.meet`，再到游戏动作 `visit`。
- `scenes/scene_visit.json`：等玩家进入旅店，在门边生成访客，走近、转身、交谈。寻路需要旅行适配器。
- `scenes/scene_optional.json`：另一个入口 `optional` 使用独立的临时人物。可选演出需要成年参与者和玩家确认。
- `scenes/actors.json`：生成所用的模板。下一个场景要重新安排人物。

## 3. 练习：把两场戏接起来

以下是对工程副本的改法。新增整数变量 `stage`，初值 0。给面板按钮和对应启动规则都加条件。把第二个按钮的文字改为「继续」。

| 条件或事件 | 处理 |
| --- | --- |
| `stage == 0` | 只开放 `meet`。 |
| `scene.visit.done` | 记下 `stage=1`，再显示「继续」。 |
| `stage == 1` | 只开放 `optional`。 |
| `scene.optional.skipped`、`.unavailable`、`.failed` | 写明原因，保留阶段 1，可再次尝试。 |
| `scene.optional.done` | 设为阶段 2，完成目标，隐藏两个入口。 |

没有 SexLab 时，可以把第二场的演出动作替换成新访客的一句对白，保留生成步骤。先在阶段 1 另存读回，确认不会重播第一场，再测试完成后读档是否重复结算。

## 4. 两人同时行动

导入 `rally.quest.json`。第一组并行动作让两名斥候同时靠近玩家；到齐后第二组才让一人转向玩家，另一人看向同伴。每组最多五人，其中两人可以同时寻路。在开阔平地测试，查看 `scene.rally.failed` 和 `scene.rally.unavailable` 的日志。中断后确认临时人物已回收，再尝试重开。

导出后把解压出的 `NTRFrameworkPacks` 拖到作者工具包的 `Check-Packs.cmd`。结构检查通过后，仍需在测试档验证两条分支、失败重试和存读档。
