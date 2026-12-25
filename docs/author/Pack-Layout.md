# 开发者工具和内容包目录 / Developer tools and pack layout

**0.5.0-alpha7** · [中文](#中文) · [English](#english) · [API](API-0.5.md) · [动作 / Actions](Scenes-0.5.md) · [诊断 / Diagnostics](Testing.md)

## 中文

### 先选一种工作方式

| 你拿到的文件 | 用什么打开 | 得到什么 |
| --- | --- | --- |
| 作者工具包里的 `quest-editor/index.html` | 解压整个工具包，双击网页，保留相邻 JS 文件 | 离线编辑器。源码版在 `tools/quest-editor/`。 |
| `*.quest.json` | 编辑器 → 导入 | 可继续修改的步骤、分支、人物和规则。改完先保存「项目 JSON」，再导出「MO2 ZIP」。 |
| `stories/demo.beacon/manifest.json` | 编辑器 → 导入 | 自带内联文本的单文件 `quest`。没有游戏动作时，「JSON ↓」保存清单。 |
| `samples/demo.hello/`、`stories/ntr.inn.night/` | 文本编辑器 + `packcheck.exe` | 手写的多文件包。保留所有被引用的图、资源和语言表。 |
| `Check-Packs.cmd` | 双击，或把**已解压**的包目录拖上去 | 双击验证随附 `samples` 和 `stories`；拖放验证指定目录。 |
| `rust-api/` | 文本编辑器 | 框架类型和字段的源码参考。制作普通任务无需 Rust 或 Papyrus。 |

选择 **新建**，直接导出《渡口的暗号》。解压后 `SKSE/Plugins/NTRFrameworkPacks/author.crossing/` 里只有 `manifest.json`。启用后在任务页点灯三次，进度应停在 3，按钮消失，任务记一条日志。把次数改为 5 时，变量上限、进度条、按钮条件、规则条件、完成条件和双语目标都要改。

### 从一个场景到两个场景

下图对比两个独立安装包的内容。安装任一包时，压缩包第一层是 `SKSE/`。MO2 的虚拟 `Data/` 已经是根目录。不要再套 `Data/`、工程目录或另一个 ZIP。

```text
SKSE/Plugins/NTRFrameworkPacks/
├── learn.ferry/
│   ├── manifest.json
│   └── scenes/
│       ├── actors.json
│       └── scene_meet.json
└── demo.wives.ntr/
    ├── manifest.json
    └── scenes/
        ├── actors.json
        ├── scene_ambush.json
        └── scene_train.json
```

《渡口的口信》1.1.0 的 `meet` 等脱战、生成信使、转身、说话。`scene.meet.done` 才让两种答复出现。进阶例 `demo.wives.ntr` 1.1.0 为单独的成人剧情，下文只说明文件结构。无需安装它即可完成教程。两个工程的 `.quest.json` 都留在作者工作目录。

```json
{
  "id": "demo.wives.ntr",
  "version": "1.1.0",
  "schemaVersion": 2,
  "frameworkApi": "^0.5.0",
  "graphs": ["scenes/scene_ambush.json", "scenes/scene_train.json"],
  "resources": ["scenes/actors.json"]
}
```

这是清单节选。完整清单还含 `defaultLocale`、`title`、`texts` 和 `quest`。文件路径相对 `manifest.json`。`texts` 内已有中英文时无需另建语言文件。`quest` 含人物、变量、目标、F8 面板和规则。`graphs` 指向运行节点图；`resources` 指向生成资源定义。这里 `actors.json` 的资源格式为 1，外层清单格式为 2。

沿着一个按钮向下查：`start` → `action.start` → `scene: ambush` → `demo.wives.ntr:ambush` → `scene.ambush.done` 等结果规则。已有的两位人物用 `quest.roles.*.references` 锁定放置引用；临时 NPC 用 `actors.json` 里的基础模板。不要用同名路人或把基础模板填进 `references`。导出会增加绑定、等待和错误处理节点，自动生成的 `stepN` 会随步骤变化。修工程再导出，避免手改运行图后被覆盖。

### 出包前

1. 新作品给自己独立的包 ID，如 `lin.ferry`。核对文件夹、清单 `id`、`title.owner`、文本归属和图 ID 前缀。已发布作品保持 ID 稳定，升级时改版本并说明存档影响。
2. 编辑器点「检查」，再把导出的 ZIP 解压到空目录。在作者工具包根目录运行下方命令，检查 `ok`、`packs` 中的 ID 和版本、`warnings`。有依赖时把所有包放在同一父目录。
3. `packcheck` 不检查游戏插件、路径可达性、外部回执或全部剧情路线。用测试档走成功、失败重试、两种结局和读档回收。开发者验收需打开调试模式，日志至少选标准。若要公开工程，请与安装 ZIP 分开发送。

```powershell
.\packcheck.exe "D:\TestMod\SKSE\Plugins\NTRFrameworkPacks" --json
.\Check-Packs.cmd "D:\TestMod\SKSE\Plugins\NTRFrameworkPacks" --ci
```

[起步与完成版工程](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/tree/main/Editor-Tutorial/projects) · [进阶案例逐步拆解](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/blob/main/Editor-Tutorial/Advanced.md)

## English

### Choose a workflow

| Input | Open with | Purpose |
| --- | --- | --- |
| `quest-editor/index.html` | Extract the entire author kit and open the page with its adjacent JS files intact | Offline authoring. In source, use `tools/quest-editor/`. |
| `*.quest.json` | **Import** in the editor | Editable actions, branches, roles and rules. Save **Project JSON**, then export **MO2 ZIP**. |
| `stories/demo.beacon/manifest.json` | **Import** in the editor | Standalone `quest` with inline text. Without game actions, **JSON ↓** saves the manifest. |
| `samples/demo.hello/`, `stories/ntr.inn.night/` | Text editor and `packcheck.exe` | Handwritten multi-file packs. Keep all referenced graphs, resources and catalogs. |
| `Check-Packs.cmd` | Double-click or drop an **extracted** folder onto the script | Double-click checks `samples` and `stories`. Dropping checks the supplied path. |
| `rust-api/` | Text editor | Source reference for data types. Writing ordinary quests requires no Rust or Papyrus. |

Click **New** and export *The Signal*. Its `SKSE/Plugins/NTRFrameworkPacks/author.crossing/` folder contains only `manifest.json`. Enable it and light three lanterns. The meter should stop at 3, the button disappear and a single entry appear. To require five, update the variable limit, meter, panel visibility, action guard, completion condition and both objective translations.

### One scene versus two

The file tree and JSON excerpt above compare two individual exports. `SKSE/` is at the archive root. MO2 supplies the virtual `Data/` directory. Extra `Data/`, project or ZIP layers will hide the pack. Keep editable projects outside the installation.

*A Message from the Ferry* 1.1.0 waits for combat to end, spawns the messenger, turns him and plays a line in `meet`. Only `scene.meet.done` unlocks the replies. `demo.wives.ntr` 1.1.0 is a separate adult story used here as a technical example. You can complete the tutorial without it.

The full manifest also contains `defaultLocale`, `title`, `texts` and `quest`. Paths are relative to `manifest.json`. Inline bilingual `texts` need no additional language files. `quest` defines roles, variables, objectives, panels and rules. `graphs` lists runtime node files; `resources` lists definitions. The actor resource file uses schema 1 inside a schema 2 pack.

Trace one button: `start` → `action.start` → `scene: ambush` → `demo.wives.ntr:ambush` → result handlers such as `scene.ambush.done`. `quest.roles.*.references` identifies existing placed actors. Temporary actors use base templates from `actors.json`. Base IDs cannot identify an existing actor. Export adds binding, waiting and error nodes. Generated `stepN` names can change. Edit the source project and re-export to preserve your changes.

### Before sharing

1. Give a new work its own ID such as `lin.ferry`. Match folder name, manifest `id`, `title.owner`, text owners and graph prefixes. Keep an established ID stable. Document save impact when changing `version`.
2. Run **Check**, extract the ZIP into an empty directory, then run either PowerShell command above from the kit directory. Include sibling dependencies. Check `ok`, the IDs and versions in `packs`, and all `warnings`.
3. `packcheck` cannot verify game plugins, reachable paths, external receipts or every story route. Test success, retry, both endings and cleanup after reload in a test save. In-game developer verification requires debug mode and at least Standard logging for a full report. Share editable projects separately from installable ZIPs.

[Starter and finished projects](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/tree/main/Editor-Tutorial/projects) · [Advanced walkthrough](https://github.com/billyromero843-cloud/SKYRIM-NTR-Framework/blob/main/Editor-Tutorial/Advanced.en.md)
