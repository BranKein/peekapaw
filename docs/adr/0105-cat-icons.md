# ADR-0105: The Dock icon follows the cat

## Status

Accepted (2026-12-24).

## Decision

- Each cat has two app icons, with and without the mark a pressed forehead leaves.
  `tools/peekapaw-art/icons/` holds the 1024 px originals, and
  `tools/peekapaw-art/icons.py` derives every other size from them in one step.
- The packaged icons (`.icns`, `.ico`, disk image, installer) are the grey cat with
  the mark, always.
- The running macOS app shows the active cat's icon in the Dock and the app
  switcher; any other model shows the grey one. `cat.icon_forehead_spot` picks the
  variant and is on by default. The mark is never drawn on the cat on the desktop.
- The main thread compares the wanted icon and the Dock visibility 20 times a second
  and sets the icon when either changed, because a Dock tile that appears later
  starts with the bundle's icon. The ten icons are embedded at 256 px, about 440 KB.
- The file on disk is never changed. Writing an icon into the bundle breaks its
  signature, and a custom Finder icon would outlive the choice.
- The menu bar has one glyph for all cats: a face with two holes for eyes, as a
  template image that macOS tints. Windows does not tint, so its file is a white face
  with a dark outline.

## Consequences

- While the app is not running, Finder and a pinned Dock tile show the grey cat.
- Windows keeps the packaged icon for its windows and taskbar buttons, so the switch
  is hidden there.
