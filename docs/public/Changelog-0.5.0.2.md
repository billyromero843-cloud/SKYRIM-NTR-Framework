## 0.5.0.2 — Optional AI assistant for quest authors

Already playing with the 0.5.0 FOMOD? You can skip this update unless you want the new editor. The game files, both plugin variants and all ten example quests are unchanged. Skyrim needs no AI service, API key or internet connection.

- Describe a quest, revise a single branch or translate dialogue between English and Simplified Chinese. For example: “Give the ferry scene a second ending, but keep the reward and the rest of the dialogue.”
- Review the proposed changes before applying them. Undo the entire batch in one step. The local bridge runs packcheck and lets you send validation errors back to the model for correction.
- Use Ollama, LM Studio, DeepSeek or another OpenAI-compatible service. You can also copy a prompt and paste the JSON reply. The editor still works offline.
- Connect an MCP client to a project you explicitly share. Changes and ZIP exports require your approval in the editor.

To try it, select “Visual Quest Editor + AI preview” on the last FOMOD page. In MO2, right-click the mod → Open in Explorer → NTR-Extras/Author-Kit/quest-editor. Run Start-AI.cmd with Node.js 22+ for the local bridge, or open index.html for offline editing. Keep your existing ESPFE or regular ESP selection and the same quests when reinstalling.

Editor: 0.6.0-preview.1. Framework and content API: 0.5.0. Edit mode sends the full project to your chosen provider. Use a local model for private drafts.

## 0.5.0.2 — 可视化任务编辑器新增可选 AI 助手

已经装了 0.5.0 整合包，只想玩游戏的玩家可以跳过这次更新。游戏文件、两种插件和十个示例任务均未变化。运行游戏无需 AI 服务、密钥或联网。

- 可以用自然语言创建任务、修改某一条分支，或在简体中文和英文之间翻译对白。例如：「给渡口那场戏加一个结局，保留原来的奖励和其他对白。」
- 应用前可逐项查看改动，应用后可一次撤销整批修改。使用本地连接程序时，编辑器会运行 packcheck，发现错误后可选择让模型修正。
- 支持 Ollama、LM Studio、DeepSeek 和其他兼容 OpenAI 接口的服务。也可以复制提示词，粘贴 AI 返回的 JSON。原有离线编辑功能继续保留。
- 支持外部 AI 客户端通过 MCP 读取你主动共享的工程。修改和导出 ZIP 都需要你在编辑器里确认。

体验方法：在安装器最后一页勾选「可视化编辑器与 AI 助手预览版」。右键 MO2 左栏的模组，打开目录，进入 NTR-Extras/Author-Kit/quest-editor。安装 Node.js 22+ 后双击 Start-AI.cmd 启动本地连接程序；离线编辑直接打开 index.html。重装时请保持原来的 ESPFE 或普通 ESP 类型，并选回原有任务。

编辑器版本为 0.6.0-preview.1，框架和内容 API 仍为 0.5.0。使用 AI 修改模式会将整个工程发送到所选服务，私人草稿建议使用本地模型。
