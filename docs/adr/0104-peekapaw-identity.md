# ADR-0104: peekapaw is its own product

## Status

Accepted (2026-12-24), amended 2026-12-25: the executable and all internal names are renamed too. Supersedes the BongoCat bundle identifier in earlier records.

## Context

peekapaw is a fork of BongoCat. With the original name and bundle identifier it
would share settings, permissions, the login item and the single-instance lock
with an installed BongoCat, and would offer BongoCat's releases as its own updates.

## Decision

- The product name is `peekapaw` and the bundle identifier `me.yeonhyuk.peekapaw`,
  everywhere either is an identity: storage roots, login item, permission reset,
  Windows mutex and wake message, window classes, packages, schema ids.
- The two products can run side by side. peekapaw never reads, writes, locks or
  imports BongoCat's data.
- The executable is `peekapaw`: the installer, the task list and the agent hooks show
  its name.
- Internal names follow: the crates, plugin ids (`me.yeonhyuk.peekapaw.*`), environment
  variables and thread names. `BongoCat` stays only where it means that project: the
  credit on the About page and in the README, links, the name of BongoCat Mver, the
  changelog of its releases, and earlier records.
- Application updates are off. `RELEASE_SIGNING_KEY` is `None`, which already
  fails closed before any request. The menu row, the About button, the settings
  group and the automatic check all follow that one fact.
- Production lists only installed plugins (`PluginSource::InstalledOnly`). BongoCat's
  catalog and key are not used, and signature checks are unchanged. Development
  keeps the locally built plugins.
- The About page says what peekapaw is based on and links there. There is no
  feedback row: BongoCat's tracker is not ours, and our repository is private.

## Turning updates and plugins on

1. Make the repository, or a separate release repository, publicly readable.
   Updates and the catalog are plain HTTPS requests without credentials.
2. Generate two key pairs, replace `release-trust/app.pub` and `plugin.pub`, and
   store the private halves as release secrets.
3. Embed `app.pub` in `RELEASE_SIGNING_KEY` and return `PluginSource::Production`
   from `dev_plugins::source`.

## Consequences

- Changes merged from upstream arrive under the old crate names and have to be renamed.
- macOS asks for Input Monitoring again, because permissions belong to the identifier.
- Coding agent hooks name the program's path, so the app offers to update hooks whose
  program is gone. On Windows, uninstall a build that still has `bongocat-app.exe` first:
  installing over it leaves that file behind.
