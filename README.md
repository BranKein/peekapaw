<div align="center">
  <img src="docs/images/icon.png" alt="peekapaw" width="160" />
</div>

# peekapaw

<div align="center">

English | [简体中文](README.zh-CN.md)

</div>

<img src="docs/images/cats.png" alt="The five cats: watching, calling you, batting, asleep, and playing with yarn" width="100%" />

peekapaw is a desktop companion for Windows and macOS. A cat lives on your screen and types along
on its own little keyboard. Its eyes follow your pointer, and now and then it reaches out to bat at
it. Pet it, click it, pick it up, or leave it alone until it falls asleep. It waves when a coding
agent needs you, and on macOS it covers its eyes while you enter a password.

Choose between five cats, use one of the Live2D models, or bring your own.

peekapaw is based on [BongoCat](https://github.com/ayangweb/BongoCat) by
[ayangweb](https://github.com/ayangweb), which was inspired by [Bongo-Cat-Mver](https://github.com/MMmmmoko/Bongo-Cat-Mver) by
[MMmmmoko](https://github.com/MMmmmoko).

## Features

- Runs on macOS and Windows.
- Five cats with their own looks and habits.
- The cat walks off the screen for full-screen videos on macOS and full-screen apps on Windows, and comes back afterwards.
- Matches the right motion to every key, mouse button or gamepad button you press.
- Bring your own Live2D models and make the cat your own.
- Fully open source, public code, and no collection of user data.
- Works offline with no network access, so your privacy is protected.

## Coding agent notifications

The cats can tell you when Claude Code or Codex finishes or needs you. Open Settings → Coding agents
and press Connect for each agent you use.

- This adds a few hooks to `~/.claude/settings.json` or `~/.codex/hooks.json` and keeps the ones you
  already have. Disconnect removes them.
- Codex ignores new hooks until you trust them: start `codex`, open `/hooks` and trust the
  `agent-event` hooks.
- T3 Code runs the same agents, so it needs nothing more.
- Restart sessions that are already open.
- When an update of the app needs other hooks, or you moved the app, it asks before it changes them.
  Trust them again in Codex afterwards.
- While agents work, a mouse in a wheel stands beside the cat for each job, and too many jobs wear the
  cat out. The same page also offers papers, yarn or nothing instead, and four notice designs.
- On the command line, the app's own program does the same:
  `peekapaw agent-hooks <install|uninstall|status> <claude|codex>`.

The cat shows the agent and the name of the project's folder. Only that, whether the agent works,
finished or needs you, and a code that tells sessions apart reach the cat, and only on your computer.

## More models

Models made for BongoCat work here too. You can browse and download them in
[Awesome-BongoCat](https://github.com/ayangweb/Awesome-BongoCat).

## Contributing

Contributions are very welcome. Please read the [contributing guide](CONTRIBUTING.md).

## License

peekapaw is based on [BongoCat](https://github.com/ayangweb/BongoCat) and, like it, is licensed under the
[Apache License 2.0](LICENSE).
