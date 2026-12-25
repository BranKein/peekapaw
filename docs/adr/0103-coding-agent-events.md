# ADR-0103: Coding agent events through a private spool

## Status

Accepted (2026-12-24). Takes up #927, which ADR-0090 deferred for lack of a local
transport that needs no authentication and no port.

## Decision

- Claude Code and Codex run a command from their own hooks. That command is the app
  itself: `agent-event <claude|codex>` reads the payload from standard input, keeps
  only the event's name and the project's, and writes one small file into `agent-events/` in the
  storage root of its environment.
- The running app owns that directory, polls it every 250 ms and removes it on exit.
  Without it the command does nothing. There is no socket and no port. The directory
  is private to the user.
- There are five kinds. *Finished*, *needs attention* and *failed* are announced, the
  last two alike; *started* and *stopped* only tell which agents work. Prompts, messages, paths and session ids are
  never stored or logged. A 64-bit hash of the session id tells sessions apart.
- `UserPromptSubmit` starts a session's work; `Stop`, `StopFailure`, `Interrupt` and
  `SessionEnd` end it.
  The watcher keeps the list, newest first, and gives the runtime the project of each.
- Work that is silent for two hours is given up. A crash, a power cut or a closed
  terminal may send nothing, and a turn can well take more than an hour.
- Nothing says that the user granted a permission. `PostToolUse` would, for a process
  after every tool call. A session that asked for something therefore keeps counting as
  working until one of the events above ends it, though it may just wait for the user.
- The notice names the project first. The command walks up from the payload's
  `cwd` to the nearest `.git` and takes that folder's name, or the main repository's if
  `.git` is a worktree's file, so T3 Code's worktrees show the project. Without a
  repository it is the name of `cwd` itself; the home folder and the root are no
  projects, and a repository of dotfiles in the home folder does not count. It reads
  directory entries and one small file, never starts git, and gives up after half a
  second: the event then goes without a name.
- Only the name reaches the event file, at most 64 characters, without control,
  line-breaking, bidirectional and invisible characters. It is cleaned again when read,
  is never logged, and may be missing.
- The snapshot carries the name as text, and the overlay has the operating system draw
  it into a small texture when it or its size changes: Core Text on macOS, GDI on Windows. Both
  find a font for any script, so none is bundled. The plugin HUD's rasterizer has one
  font per platform and lacks Hangul on macOS. Text the system cannot draw is left out.
- The set of hooks has a version, `HOOKS_VERSION`, which every installed command carries
  as an argument, `agent-event claude v2`; without one it is version 1. The command
  ignores what follows the agent. Hooks need an update when their version is lower, some
  are missing, or the app they start is gone. Those of a later version, and those of
  another copy of the app that still exists, are left alone.
- After a start, once nobody has pressed anything for three seconds, the app opens its
  settings and asks whether to update such hooks, naming each file. Only a yes changes
  one. *Later* is remembered as `cat.declined_hooks_version`, so the same version is not
  asked about again; the page keeps offering it. Asking at every start would nag
  somebody whose old hooks work. Agents that were never connected are not asked about.
- The page tells six states apart: connected, not connected, in need of an update,
  connected to another copy of the app, agent never started here, and file unreadable. It
  reads them again on every visit, on the settings worker. Its test button has the
  running cat show one, three and five jobs and then a finished one. It touches no file,
  and the list of what really runs stays as it is.
- Input is bounded: 16 MiB streamed for a payload, 512 bytes for an event file, 64
  waiting files, 30 seconds of age, 64 sessions. Symbolic links are not followed.
- The command never fails or talks, and stops after two seconds, since an agent takes
  a hook's output or exit code as an answer.
- T3 Code starts the same two agents with the user's configuration, so their hooks
  already run there. It is recognised by the variable each agent receives from it and
  needs no integration of its own.
- `agent-hooks <install|uninstall|status> <claude|codex>` edits `settings.json` or
  `hooks.json`. The settings page "Coding agents" does the same through the same code,
  names the file first, and changes it only when the user presses a button. It appends to existing hooks, keeps a
  private backup, refuses a file it cannot parse, and removes only its own entries.

## Consequences

- Codex runs a new hook only after the user trusts it in `/hooks`, and a changed one only
  after they trust it again, because it records a hash of the hook. The app says so when
  it asks, and neither does nor suggests bypassing it.
- Claude Code has `Interrupt` since 2.1.335. An older one ignores that hook with a warning
  when it starts.
- The hook names the app's path. After moving the app, install again. Development and
  Production share one entry, so the last one installed receives the events.
- The Windows hook command and the text drawing there have not been run on Windows.
