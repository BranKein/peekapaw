<div align="center">
  <img src="docs/images/icon.png" alt="peekapaw" width="160" />
</div>

# peekapaw

<div align="center">

[English](README.md) | 简体中文

</div>

<img src="docs/images/cats.png" alt="五只小猫：张望、招手、拨弄指针、睡觉和玩毛线球" width="100%" />

peekapaw 是一款面向 Windows 和 macOS 的桌面陪伴应用。一只小猫住在你的屏幕上，在自己的小键盘上跟着你打字，眼睛盯着指针，时不时伸爪拨弄一下。你可以摸摸它、点点它、把它拎起来，也可以不理它，等它自己睡着。编码 agent 需要你时它会招手；在 macOS 上输入密码时，它会捂住眼睛。

你可以在五只小猫中挑选，使用 Live2D 模型，或者换上自己的模型。

peekapaw 基于 [ayangweb](https://github.com/ayangweb) 的 [BongoCat](https://github.com/ayangweb/BongoCat) 开发，BongoCat 的灵感来自 [MMmmmoko](https://github.com/MMmmmoko) 的 [Bongo-Cat-Mver](https://github.com/MMmmmoko/Bongo-Cat-Mver)。

## 功能介绍

- 适配 macOS、Windows。
- 五只小猫，各有各的样子和小习惯。
- 在 macOS 上全屏看视频、在 Windows 上全屏使用应用时，小猫会走出屏幕，结束后再回来。
- 根据键盘、鼠标或手柄的操作，同步对应的动作。
- 支持导入自定义模型，自由打造专属猫咪形象。
- 完全开源，代码公开透明，绝不收集任何用户数据。
- 支持离线运行，无需联网，保护用户隐私。

## 编码 agent 提醒

小猫可以在 Claude Code 或 Codex 完成任务、需要你处理时提醒你。打开“设置 → 编程助手”，为你使用的每个 agent 点击“连接”。

- 连接会在 `~/.claude/settings.json` 或 `~/.codex/hooks.json` 中添加几个 hook，并保留你已有的内容。点击“断开连接”即可移除。
- Codex 会忽略未信任的新 hook：启动 `codex`，打开 `/hooks`，信任 `agent-event` 相关 hook。
- T3 Code 运行的是同样的 agent，无需额外设置。
- 重启已打开的会话。
- 应用更新后需要不同的 hook，或你移动了应用时，它会先询问再修改。之后请在 Codex 中重新信任。
- agent 工作时，每个任务都会让一只小老鼠在小猫旁边的跑轮里奔跑，任务太多时小猫会累坏。也可以在同一页面换成文件、毛线球或不显示，并从四种提醒样式中选择。
- 也可以在命令行使用应用自带的程序：`peekapaw agent-hooks <install|uninstall|status> <claude|codex>`。

小猫会显示 agent 和项目文件夹的名称。它只会收到这些信息、agent 是在工作、已完成还是需要你处理，以及用于区分会话的代码，且仅限你的电脑本地。

## 更多模型

为 BongoCat 制作的模型也能在这里使用，你可以在 [Awesome-BongoCat](https://github.com/ayangweb/Awesome-BongoCat) 里浏览和下载。

## 贡献指南

感谢大家为 peekapaw 做出的贡献！如果也希望为 peekapaw 添砖加瓦，请查阅[贡献指南](CONTRIBUTING.zh-CN.md)。

## 开源协议

peekapaw 基于 [BongoCat](https://github.com/ayangweb/BongoCat) 开发，同样采用 [Apache License 2.0](LICENSE)。
