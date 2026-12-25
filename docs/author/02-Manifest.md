# 02 · Manifest 与文本

工作样本：[manifest.json](samples/demo.hello/manifest.json)、[语言文件](samples/demo.hello/zh-CN.json)。

* 必填：`id`、`version`、`schemaVersion:2`、`frameworkApi:"^0.4.0"`、`defaultLocale`、`locales`。旧示例保留 `^0.3.0`。版本使用 SemVer，如 `1.0.0`。包 ID 最长 80 字节，用小写字母、数字、`-`、`_` 和点分段，不能用 `core` 首段。局部 ID 用字母、数字、`_-.`，写引用时使用 `包ID:局部ID`。
* `author` 为字符串，`title`、`description` 为文本引用，例如 `{"owner":"demo.hello","key":"title"}`。`locales` 映射语言代码到文件。语言文件含 `meta:{locale,schemaVersion:1}` 和 `strings` 字符串表。默认语言必须包含所有引用的键。
* `definitions`、`graphs`、`resources` 均为相对文件名数组，依次加载定义文件、单张场景图、资源文件。用 `/` 分隔，不允许 `..`、盘符、重复路径。单文件上限 1 MiB。
* `dependencies` 是必需依赖数组；`story.optional` 是可选数据源。见 [10](10-CrossPack.md)。`hooks`、`triggers` 属于传统图入口，见 [07](07-Scenes.md)。
* `story` 可省略。其 `rules` 按**事件定义 ID**索引，图 ID、标题、文件名均不能作为规则键。`pools` 按独立的池 ID 索引。`progress`、`endings` 是允许向玩家公开计数的本包事件 ID 数组。`compatibleSaves` 逐项列出旧包版本。

修改剧情 ID 会改变存档中的标识；只换语言时保留所有稳定 ID。框架不按作者名、包名或版本号选择特殊演出。

## English · Manifest and text

New packs require `id`, a semantic `version`, `schemaVersion:2`, `frameworkApi:"^0.4.0"`, `defaultLocale` and `locales`. The older samples declare `^0.3.0`. Pack IDs use up to 80 bytes, with lowercase letters, digits, hyphens and underscores in dot-separated segments. The first segment `core` is reserved. Local IDs allow letters, digits and `_-.`. Refer to them as `pack:local`.

`author` is a string. `title` and `description` use text references such as `{"owner":"demo.hello","key":"title"}`. Map language codes to files in `locales`. Each file contains `meta:{locale,schemaVersion:1}` and a `strings` table. Include every referenced key in the default locale.

`definitions`, `graphs` and `resources` list relative paths. Use `/`, one graph per file, at most 1 MiB per file, no drive letters, `..` or duplicate paths. Declare hard dependencies in `dependencies`, optional data providers in `story.optional`. See [legacy entries](07-Scenes.md) for `hooks` and `triggers`.

The optional `story` object indexes `rules` by event definition ID and `pools` by pool ID. List public event IDs in `progress` and `endings`. List compatible earlier versions in `compatibleSaves`. IDs persist in saves; keep them stable when translating.
