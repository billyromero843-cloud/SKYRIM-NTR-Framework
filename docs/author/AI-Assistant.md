# 任务编辑器 AI 助手 / Quest Editor AI · 0.6.0-preview.1

[中文](#中文) · [English](#english) · [MCP](#mcp)

## 中文

FOMOD **0.5.0.2** 的最后一页勾选「可视化编辑器与 AI 助手预览版」。在 MO2 左栏右键模组，打开目录，进入 `NTR-Extras/Author-Kit/`。使用独立作者包时，完整解压到游戏目录外。保留 `packcheck.exe` 与 `quest-editor/` 的相对位置，自己的工程另存到模组目录外。导出任务仍使用 NTR Framework **0.5.0**，游戏端无需 Node.js、模型或密钥。

### 第一段剧情

1. 安装 [Node.js 22+](https://nodejs.org/)，双击 `quest-editor/Start-AI.cmd`。保留命令窗口，浏览器会打开 `127.0.0.1` 的随机端口。未自动打开时复制窗口中的地址。结束后按 Ctrl+C。
2. 打开 **AI 助手 → 模型连接**。本地用户先启动 Ollama 或 LM Studio 的模型服务，点 **读取模型列表**，选择实际可用的模型。也可选 OpenAI、DeepSeek 或兼容服务，填写基础地址（如 `https://api.openai.com/v1`）、模型 ID 和密钥。仅使用可信服务，密钥不写入工程、ZIP 或浏览器存储。
3. 保存当前工作，选择 **从零创建任务**，输入要求，点 **生成预览**。例如：

> 制作双语小任务 author.lighthouse《灯塔》。玩家按 F8 按钮进入 beacon 场景，选择点灯或熄灯。两个分支各说一句不同的简短玩家对白，跳转到同一结尾。无其他人物。完成后记一条日志。请检查按钮文本键、yes 分支末尾的 jump 和两个 mark。

4. 红色是原值，绿色是新值。新建会替换整个工程，确认后可在流程图继续编辑。一次**撤销**即可恢复上一版。中途手动改过工程时，放弃过期预览并重新生成。
5. 选择 **修改当前工程**，例如「只把熄灯后的中英文对白改成守夜人终于可以休息了，保留其他所有内容」。翻译模式只允许修改目标语言的文本。
6. 下载 **项目 JSON** 保存可编辑底稿，**MO2 ZIP** 用于安装。备份配套 `.ess`、`.skse`，用独立测试档验证每个分支和读档。这个练习只演示选择与对白，不改变游戏里的实际灯光。

### 数据和校验

- 新建发送要求与编辑器规范；修改会包含整个工程；翻译发送要求和文本表。读取模型列表会请求服务的 `/models`。选用云服务时数据会离开电脑。请勿将密钥或私人信息写入提示词。
- 校验失败不会改工程。**发送错误，请 AI 修正**会再发一次请求，包含原要求、上下文、上次回复与诊断，云端可能另计费。也可以在手动对接区自行修正 JSON。复杂任务建议每次只改一个场景。
- 本地连接程序用 `packcheck.exe` 检查临时编译结果，随后删除临时目录。只检查当前包，有依赖时另用 `Check-Packs.cmd` 一起检查。实际 FormID、寻路与结局仍需进游戏验证。
- 不用 Node.js 时，双击 `quest-editor/index.html` 可继续离线编辑。**手动对接**可复制提示词给自选 AI，粘贴回复预览。直连模型需要服务允许浏览器跨域；遇到限制改用 `Start-AI.cmd`。直接打开 HTML 只做编辑器和编译检查，发布前另跑 `packcheck`。
- 模型只返回 `{"operations":[...]}`，最多 512 项操作、1 MiB 回复。编辑器不向模型提供文件路径或命令执行接口。MCP 共享包括未保存的修改，收起侧栏仍保持共享。取消勾选、导入、新建、应用源码及撤销可停止共享。

## English

Select **Visual Quest Editor + AI preview** on the last page of FOMOD **0.5.0.2**. Right-click the mod in MO2, choose **Open in Explorer** and go to `NTR-Extras/Author-Kit/`. For the standalone kit, extract the entire archive outside the game. Keep `packcheck.exe` beside the `quest-editor/` directory and save your work outside the mod folder. Quests still target **NTR Framework 0.5.0**. Skyrim needs no model, API key or Node.js.

1. Install [Node.js 22+](https://nodejs.org/). Run `quest-editor/Start-AI.cmd` and keep the console open. If necessary, copy its loopback URL to your browser. Ctrl+C stops the bridge.
2. Choose **AI Assistant → Model connection**. Start a local Ollama or LM Studio service and click **List models**, or enter an OpenAI, DeepSeek or compatible Chat Completions base URL, model ID and key. Keys stay in memory for this page session. Use trusted services only.
3. Save your work. Choose **Create a new quest**, then **Generate preview**. Try:

> Create a bilingual quest author.lighthouse. Use one F8 button to launch a scene named beacon. Let me light or extinguish a beacon, with one short player line per branch. Jump to a shared ending and log completion. Check the button label key, jump and both marks.

4. Review removals in red and additions in green. Creating replaces the project. Apply or discard. One **Undo** restores the previous version. For a follow-up, choose **Edit current project** and describe only what should change. Translation modes restrict changes to one language.
5. Download **Project JSON** to keep editing and **MO2 ZIP** for players. Back up matching `.ess` and `.skse` files and try both paths on a test save. The exercise changes dialogue only.

Create sends the request and editor contract. Edit includes the entire project. Translation includes the text tables. **Send error for repair** sends another potentially billable request including the previous reply and diagnostic. Model discovery requests `/models`. Keep private data out of cloud prompts.

The bridge compiles and validates the current pack in a temporary folder with `packcheck`. Check dependencies together before publishing. Verify paths, actors and narrative outcomes in game. Open `quest-editor/index.html` for offline use, manual prompt/JSON exchange or direct browser requests where CORS permits. Direct file mode provides basic and compile checks; run `packcheck` separately. Replies must contain `{"operations":[...]}` with at most 512 operations and 1 MiB.

## MCP

配置支持 **stdio** 的 MCP 客户端，将示例路径替换为实际绝对路径。源码版脚本在 `tools/quest-editor/bridge.cjs`，请先构建 Windows x64 MSVC 的 `packcheck`。

Configure a **stdio** MCP client. Replace the sample path with the absolute path to your extracted kit. From source, build the MSVC x64 `packcheck` first and point to `tools/quest-editor/bridge.cjs`.

```json
{
  "mcpServers": {
    "ntr-quests": {
      "command": "node",
      "args": ["D:/Author-Kit/quest-editor/bridge.cjs", "--mcp"]
    }
  }
}
```

让客户端调用 `get_editor_url`，用浏览器打开返回的本机地址，载入工程，在 AI 面板勾选 **实时共享当前工程给 MCP 客户端**。普通启动器与 MCP 会话彼此独立，必须使用该客户端给出的地址。也可在 `--mcp` 后加 `--open` 自动打开。

Ask the client to call `get_editor_url`. Open that **specific** URL locally, load your project and enable **Live share** in the AI panel. The regular launcher runs a separate session. Append `--open` to launch a browser automatically. Collapsing the panel keeps sharing active. Uncheck to stop; import, new, source replacement and undo also stop sharing. A disconnected session expires after ten seconds without a heartbeat.

| Tool | 用途 / Purpose |
| --- | --- |
| `get_editor_url` | 当前会话的本机链接 / This client's editor URL |
| `get_capabilities` | 操作、动作模板与限制 / Discover operations, templates and limits |
| `get_project` | 读取已共享的工程、修订号及确认状态 / Read project, revision and review status |
| `validate_project` | 检查当前工程或候选操作 / Check a revision with optional proposed operations |
| `propose_changes` | 提交整组修改供作者确认 / Stage one batch for approval |
| `export_mod` | 请求浏览器确认下载当前版本 / Request a browser download of the approved revision |

`propose_changes` 示例 / example:

```json
{
  "revision": "replace-with-get_project-revision",
  "mode": "edit",
  "operations": [
    {"op":"set_dialogue","key":"title","zh":"雾中的渡口","en":"The Ferry in the Mist"}
  ]
}
```

`mode`: `edit`, `create`, `zh-CN`, `en-US`. 通过 `get_capabilities` 查看 `create_quest`、`add_actor`、`add_scene`、`add_action`、`add_branch`、`add_rule`、`set_dialogue`、`translate_project` 等操作。把互相引用的步骤放在同一批次，等待作者确认后重新读取修订号。

Use `get_capabilities` for operation parameters. Submit interdependent steps in the same batch. Read the new revision after approval. No tool accepts a filesystem path or a shell command.
