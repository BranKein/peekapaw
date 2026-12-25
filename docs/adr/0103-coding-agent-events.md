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
- There are two kinds: *finished* and *needs attention*. Prompts, messages, paths and
  session ids are never stored or logged.
- The bubble names the project under the agent. The command walks up from the payload's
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
- The page tells five states apart: connected, not connected, connected to another
  copy of the app or only in part, agent never started here, and file unreadable. It
  reads them again on every visit, on the settings worker. Its test button sends the
  running cat a *finished* event and touches no file.
- Input is bounded: 16 MiB streamed for a payload, 512 bytes for an event file, 64
  waiting files, 30 seconds of age. Symbolic links are not followed.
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

- Codex runs a new hook only after the user trusts it in `/hooks`. The app neither
  does nor suggests bypassing this.
- The hook names the app's path. After moving the app, install again. Development and
  Production share one entry, so the last one installed receives the events.
- Hooks that are already connected send the name without connecting again, because the
  command they run did not change.
- The Windows hook command and the text drawing there have not been run on Windows.
