# 进阶：两段剧情只完成了一段，重试时从哪里开始？

[English](Advanced.en.md) · [返回入门教程](README.md) · **0.5.0-alpha7**

这一课用 `demo.wives.ntr` 1.1.0 拆解一个实际问题：第一段已经完成，第二段被跳过。玩家读档后点「继续」，应当重新布置现场、跳过已完成的部分，并且只在整轮结束时计数。

原例是独立成人内容，含性暴力主题。这里仅讲任务结构，不附原台词。没有原包也能完成下面两次练习，只需作者工具包里的 `quest-editor/crossroads.quest.json` 和 `rally.quest.json`。有原工程的作者可另开标签页导入 `demo.wives.ntr.quest.json` 对照。

## 1. 先看一条能走通的分支

导入《岔路口》，点 **游戏动作 → 分支流程图**，选择 `route`。向下箭头表示继续，金色箭头表示跳转；点击节点可定位右侧参数。

![岔路口：二选一跳到 bank，两路在 report 汇合](images/branch.png)

1. 沿 **上山** 向下读：`ridge = true`，然后跳到 `report`。沿 **沿河** 的金线读：到 `bank`，写入 `ridge = false`，再到 `report`。汇合后调用 `describe`，最后 `visits` 加 1。
2. 点「进入子场景」。`when` 条件为真时继续，为假时跳转。因此 `ridge` 为假会跳到 `low`，读到河岸对白。
3. 回到 `route`，试把第二步的「连线」接到 `report`。这会绕过 `ridge = false`，若上次上山，这次沿河也会听到山顶对白。点 **撤销**，确认连线回到 `bank`。结构检查很难发现这种错误，验收时要在**同一测试档**先后走两条路。

## 2. 对照安装包找到代码对应的卡片

```text
工作目录/
├── demo.wives.ntr.quest.json       可编辑工程，单独保存
└── demo.wives.ntr.zip             安装包，解压后从 SKSE 开始
    └── SKSE/Plugins/NTRFrameworkPacks/demo.wives.ntr/
        ├── manifest.json          双语文本、变量、人物、面板、规则、文件路径
        └── scenes/
            ├── actors.json        两个场景共五条临时人物定义
            ├── scene_ambush.json  首次场景，工程中 44 步
            └── scene_train.json   后续场景，工程中 22 步
```

`manifest.json` 的 `graphs` 指向两个 `scene_*.json`，`resources` 指向 `scenes/actors.json`。路径相对清单。运行图会多出绑定、确认、回执和错误处理节点。排查日志中的 `stepN` 时在导出图里找同名节点，再按动作和人物回到工程，不能直接按第 N 张卡定位。

比如按钮出现却没开场，从 **F8 面板** 查 `action=start`，再到 **剧情流程** 查 `action.start` 的条件和 `scene=ambush`，最后看 **游戏动作 → ambush**。`scene` 只排队，完成结算应放在 `scene.ambush.done`。别把安装包的 `manifest.json` 当成工程导入。

## 3. 锁定人物，安排同时入场

在 **人物** 页对照 `falada` 和 `nierya`。原工程沿用了这两个局部标识。两人的 `references` 分别是 `Skyrim.esm:01C1A5` 和 `Skyrim.esm:01C1A9`，均为放置引用，筛选 `female`，半径 `400`。这两个条件只校验本人是否在附近，婚姻关系由故事设定，**不会检查原版婚姻状态**。

启动按钮和规则都要求 `near.falada && near.nierya && !world.combat`，再附加阶段条件。两个场景开头都对本人执行「等待靠近目标」：目标玩家，半径 400，高差 120，每步限 0.05 游戏小时。这样能处理点击后才离开的情况。两人不占临时生成名额。

**第二次练习**：导入《山口集结》，点第一组「多人并行动作」。东西两人分别沿自己的路走向玩家，等两路都到再进入第二组。对照 `ambush`，那里的 `b1` 和 `b2` 同时寻路，`b3` 只转身。并行上限五人，两路寻路。`train` 只生成两人。前一场的临时人物会回收，下场的同名 ID 代表另一批新实例。

## 4. 把一次完成和整轮完成分开

| 检查点 | 编辑器中要找的字段 | 中断之后 |
| --- | --- | --- |
| 开局 | `stage == 0`，`cleared == false` | 近距离且脱战可 `start`。战败、超时、离区或干扰不增加次数。 |
| 保护成功 | `scene.ambush.victory` 设置 `rescued=true` | `protect` 完成，`fall` 隐藏。即使阶段仍为 0，也没有再次启动入口。 |
| 序幕已通过 | `cleared=true`，`stage < 2` | 显示 `resume`。重新布置现场后，`when !cleared` 为假，跳到 `parts`，不再开战。 |
| 第一段完成 | `nierya_done=true` 触发 `change.nierya_done` | 阶段变 1，`protect` 失败，`fall` 激活。`when !nierya_done` 为假，跳到 `second`。 |
| 第二段完成 | `falada_done=true`，两个标记齐全，再收到 `scene.ambush.done` | 阶段变 2，`times` 从 0 到 1。仅两个标记为真还不能提前结算。 |
| 下一轮 | `again` 开始；`train_first=true` 后用 `continue_train` | `train_first` 和 `train_second` 都为真且收到 `scene.train.done`，清掉本轮标记，次数加 1，阶段变 3。首次进 3 时完成目标，之后可再玩。 |

`ambush` 选择抵抗时，三名临时攻击者对玩家，3 次未格挡受击或生命值降至 40% 即请求停战，限 45 现实秒。达标并脱战才继续；战斗胜利有单独结局。玩家没有临时保护。请在独立测试档验证。

编排同类任务时，把「场景内赋值」放在每个实际完成的步骤之后。先放 `second`、`finish` 两个向前标记，再连条件分支。跳过、不可用、失败分别处理 `skipped`、`unavailable`、`failed`。原例的适配器步骤需要成年人物、玩家确认和真实运行、结束回执。跳过后保留已完成标记，未完成的部分可以重试。也可以用普通对白练习同样的结构。

## 5. 验收表

从作者包目录运行 `.\packcheck.exe "D:\TestMod\SKSE\Plugins\NTRFrameworkPacks" --json`。确认 `ok:true`、ID、版本和警告，再用独立测试档记录：

- [ ] 一人缺席时没有入口；更近的同名人物不会替补。
- [ ] 保护成功没有后续按钮。超时后可重试，`times` 未增加。
- [ ] 第一段完成、第二段跳过：`stage=1`、`times=0`。另存读回，点继续，无重复战斗或第一段。两段完成后 `stage=2`、`times=1`。
- [ ] 下一轮中断再继续，完成后 `stage=3`、`times=2`；再完成一次次数为 3，结局日志仍只有一次。
- [ ] 寻路失败后没有残留临时人物。战斗或并行等待期间读档会走错误路径；结束提示后再看任务入口。记录物品、生命和位置的实际变化。

遇到异常，提供包版本、场景名、步骤、变量值和已脱敏日志片段即可。[提交反馈](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/issues/new/choose)
