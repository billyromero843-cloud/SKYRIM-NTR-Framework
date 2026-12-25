# 01 · 做一个可以交谈的包

1. 新建空目录 `MyMod/SKSE/Plugins/NTRFrameworkPacks/`。把 `samples/demo.hello` **整个文件夹**复制进去，改名 `alice.bridge`。
2. 在复制出的文件夹内，将所有 JSON 中的 `demo.hello` 替换为 `alice.bridge`。保留 `:hello`、`:helloScene` 等后缀。目录名、manifest 的 `id`、事件 ID 前缀、文本 `owner` 四处必须一致。
3. 修改 `zh-CN.json` 中的 `title`、`hello`、`helloScene`、`helloyes`、`hellono` 的值。文本键用于查找，不随翻译改名。
4. 在作者工具包所在目录用 PowerShell 执行 `.\packcheck.exe ".\MyMod\SKSE\Plugins\NTRFrameworkPacks"`，期望 `OK alice.bridge 1.0.0`。参数指向内容包的**父目录**。工具只读，不会启动游戏。
5. 从 `SKSE` 这一层打包或加入 MO2。重启游戏，在 F8 → 内容包中启用。靠近一位符合条件的成年女随从，等当前场景结束。看到居中选择框后选择任一回答。测试第二个答案可使用“重置触发”。

### 文件之间如何连起来

打开 [events.json](samples/demo.hello/events.json)：`eligibility` 选人，`scriptedEvent.graph` 指向 [helloScene.json](samples/demo.hello/helloScene.json) 的 `id`。`message_box` 返回选项 ID，`branch` 根据 `choice:yes` 选择终点。每个 `end.result` 必须在事件 `outcomes` 中出现。取消弹窗走 `on_error → later`，一模拟小时后再试。

要改为手动触发，把脚本 `when` 改为 `player`，并把 manifest 中 `story.rules["alice.bridge:hello"]` 的值改为 `{"action":"hello"}`。重新检查并重启。靠近人物后打开 F8 → 主动交互。

## English · Your first conversation

1. Copy the entire [demo.hello](samples/demo.hello/) folder into `MyMod/SKSE/Plugins/NTRFrameworkPacks/` and rename the copy `alice.bridge`.
2. Replace `demo.hello` with `alice.bridge` in every JSON file in the copy. Keep suffixes such as `:hello` and `:helloScene`. The directory name, manifest ID, event namespace and text owner must agree.
3. Edit the values of `title`, `hello`, `helloScene`, `helloyes` and `hellono` in `zh-CN.json`. Keep the keys. To add English, copy the catalog, change `meta.locale` to `en-US`, translate its values and add `"en-US":"en-US.json"` to `locales`.
4. From the kit directory, run `.\packcheck.exe ".\MyMod\SKSE\Plugins\NTRFrameworkPacks"`. Expect `OK alice.bridge 1.0.0`. The validator reads the parent directory without starting Skyrim.
5. Install with `SKSE` at the archive root, restart Skyrim and enable the pack in F8. Approach an eligible adult female follower. After the current scene ends, pick an answer. Rearm the trigger to try another answer.

In [events.json](samples/demo.hello/events.json), eligibility selects the subject and `graph` selects the [scene](samples/demo.hello/helloScene.json). The message box returns a choice ID. The branch tests `choice:yes`. Each terminal result needs a matching outcome. Closing the box follows `on_error` to `later`, allowing a retry after one simulated hour.

For manual activation, set `when` to `player` and `story.rules["alice.bridge:hello"]` to `{"action":"hello"}`. Validate again, restart, approach the subject and open F8 → Interactions.
