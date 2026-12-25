# NTR Framework 动态资源系统设计 v0.1

## 1. 目标

内容包只能包含 JSON。内容作者可以声明场景需要的 NPC、物品和动态字条，Framework 负责校验定义、创建运行时实例、设置可变文本、放置或显示资源、保存实例状态，并在场景结束或资源失效时清理。

示例剧本：一个复用高精灵模板的黄毛 NPC 在场景中与艾琳温对话，移动到指定地点，并留下带有自定义正文的字条。内容包只描述模板、名字、位置、文本和动作；不携带 ESP、Papyrus、DLL 或脚本。

## 2. 设计边界

| 内容包声明 | Framework 执行 |
|---|---|
| 现有 ActorBase 模板 | 创建独立运行时 Actor 实例，覆盖实例显示名 |
| 现有物品模板 | 创建或放置由 Framework 管理的物品实例 |
| 标题、正文 TextRef | 解析内容包本地化并在通用阅读界面呈现 |
| Cell、Location、Marker 引用 | 解析、验证并报告目标是否可用 |
| 生成、移动、放置、显示、销毁 | 调用 Skyrim 适配层并接收结构化结果 |
| 资源生命周期策略 | 保存、恢复、冷却、场景结束清理 |

Framework 不承诺动态创建新的 ActorBase、模型、面部、配音、原生 BOOK、Quest 或 Scene 记录。NPC 首期必须基于现有模板；名称是实例属性，不修改模板，因此不会影响其他 NPC。字条首期使用 Framework 的动态阅读界面，不为每一张字条生成永久 BOOK Form；若需要游戏内可拾取入口，复用 Framework 提供的通用纸条物品模板，以实例 ID 关联内容。

## 3. JSON 包结构

Manifest 增加 `resources` 数组：

```json
{
  "id": "author.example",
  "version": "1.0.0",
  "schemaVersion": 1,
  "frameworkApi": ">=0.1.0, <0.2.0",
  "defaultLocale": "en-US",
  "resources": ["resources/scene_assets.json"],
  "graphs": ["graphs/greeting.json"],
  "locales": {"en-US": "locales/en-US.json"}
}
```

资源文件：

```json
{
  "schemaVersion": 1,
  "definitions": [
    {
      "id": "author.example:blond_altmer",
      "type": "npc",
      "template": {"plugin": "Skyrim.esm", "formId": "0x00013BBD"},
      "name": {"owner": "author.example", "key": "npc.blond_altmer.name"},
      "lifetime": "scene"
    },
    {
      "id": "author.example:erin_note",
      "type": "note",
      "title": {"owner": "author.example", "key": "note.title"},
      "body": {"owner": "author.example", "key": "note.body"},
      "itemTemplate": {"plugin": "NTRFramework.esp", "formId": "0x00000800"},
      "lifetime": "persistent"
    }
  ]
}
```

### 3.1 NPC 定义

- `template` 是现有 ActorBase 的插件名和 FormID；只允许已解析且类型正确的模板。
- `name` 是实例显示名 TextRef；不写入 ActorBase。
- `lifetime` 为 `scene`、`event`、`persistent` 或 `until_explicit_release`。
- 实例创建返回 `resource_instance_id` 和宿主引用；实例 ID 是 Framework 持久化 ID，不是 FormID。

### 3.2 物品定义

物品定义引用已存在的物品模板，允许数量、显示文本和放置目标。首期只允许 Framework 白名单中的模板，避免 JSON 任意生成装备、效果或脚本物品。通用纸条物品是 Framework 自有模板，具体内容由 note 实例提供。

### 3.3 字条定义

字条保存 `title`、`body`、所属包、实例 ID 和可选的 `itemTemplate`。打开时重新用当前语言解析 TextRef。存档不保存翻译后的最终文本。动态阅读界面关闭不代表玩家选择；读取事实和玩家选择分开记录。

## 4. 生命周期

```text
定义校验
  -> 请求实例
  -> 宿主创建/放置
  -> Framework 绑定实例 ID
  -> 场景使用
  -> 保存实例状态
  -> 场景结束或显式释放
  -> 宿主清理（若策略允许）
```

任何资源请求都必须是幂等的：相同 `instance_key` 重复请求返回已有实例，不生成重复 NPC 或字条。宿主命令可能只返回 `accepted`，必须等待 `resource.changed` 或等价结果后才能推进依赖该资源的节点。

读档时先恢复 Framework 实例记录，再由 Skyrim 适配层重新解析引用。找不到已生成对象时进入 `missing`，不盲目重复生成；定义声明 `recreateIfMissing` 时才允许按实例键重建。内容包卸载不删除存档事实，缺失包的资源进入 orphaned 状态。

## 5. Skyrim 适配边界

Rust 核心只发出类型化 `ResourceCommand`，不持有 Skyrim 指针：

- `SpawnActorFromTemplate`
- `SetActorDisplayName`
- `SpawnItemFromTemplate`
- `PlaceItem`
- `ShowDynamicNote`
- `DestroyOwnedInstance`
- `ResolveFormTemplate`

适配层负责主线程、Form 类型检查、Cell 加载、引用有效性和宿主错误。C++ 只在 Rust 无法直接调用的游戏 ABI 处提供薄桥；Papyrus 只在既有前置没有可用原生入口时兜底。所有异步回执转换为 Framework 的 `ResourceObservation`。

## 6. 安全与创作约束

资源路径、插件名、FormID、数量、文本长度、实例数量和生命周期均经过校验。JSON 不能执行脚本、调用任意函数、加载 DLL、写入 ESP 或修改其他包资源。内容包只能引用公共模板和自身声明的定义；跨包引用必须声明依赖。

## 7. 第一阶段验收

1. 离线加载资源 JSON，拒绝错误类型、无效 ID、缺少 TextRef 和重复定义。
2. Rust 注册 NPC、物品、字条定义并按实例键幂等创建/释放记录。
3. Mock Skyrim Host 验证生成 NPC、改实例名、生成通用纸条、放置字条和异步回执。
4. 保存/恢复资源实例状态，验证缺失对象和 `recreateIfMissing`。
5. Skyrim 1.5.97 实机验证一个现有 ActorBase 模板、一个通用纸条入口及 Magelight 动态正文显示。

首版不实现永久 BOOK 记录、不修改 ActorBase、不允许内容包携带 ESP。若实机证明动态阅读或通用纸条入口无法满足需求，再由 Framework 自己提供一个共享原生资源，而不是放宽内容包格式。

### 7.1 资源探针实机记录（2026-12-07）

用户在 Skyrim SE 1.5.97、SKSE 2.0.20、MO2 和 Magelight 环境下，使用 `NTRFramework-lookup-fix.zip` 确认下列测试全部通过：

- 现有 NPC 模板生成及实例改名。
- 生成纸张后激活，通过 Magelight 阅读自定义正文，关闭后恢复控制。
- 重复点击资源测试不重复创建 NPC 或纸张。
- 保存并退出游戏、重启 SKSE 后读档，NPC 名称及纸张内容保留；再次运行测试不重复创建。
- 切换中英文后重新打开字条，正文按所选语言呈现。

这是用户反馈的实机验收，不是自动化游戏测试。当前探针使用原版 NPC 预设和原版纸卷，不依赖 Framework ESP。此记录不涵盖自然寻路、跨 Cell 移动、通用场景图在游戏内执行、多实例/多包资源管理、缺失对象重建或 SexLab 接入；这些仍需独立实现和验证。

