# ADR-0106: The notice has a window of its own, and clicks beside the cat pass

## Status

Accepted (2026-12-25).

## Decision

**A second window.** A coding agent's notice (ADR-0103) is drawn into a small window
of its own, above the cat's. `RenderSnapshot::notice` carries its picture for either
side of the cat, where on the cat it points, and its size. The overlay session places
it. The alternative, a larger canvas for the cat while a notice shows, would move or
resize the cat's window, its saved position and everything that depends on them.

- It always lets the pointer through, has no input of its own, is not saved, and shows
  only while the cat does, with the same opacity.
- On macOS it is a child window, on Windows an owned one, so it stays directly above
  the cat, moves with it, and waits behind the settings window with it.
- `cat.notice_scale_percent` (50 to 200, 100 by default) is its size. 100 is its size
  beside a cat at 100%, whatever the size of the cat.
- The tip of its tail stays just beside the head, out of reach of the ears however the
  head tilts, and the notice grows away from it. It stands
  on the right, or on the left of a mirrored cat; if it would leave the screen there it
  changes sides, and only if neither side has room is it moved into the screen.
- `cat.notice_design` picks one of four looks: a round bubble (the default), a dark
  pill, a sticky note or a card with paw prints. Each writes the project first and then
  what became of it, in the language of the app; only the bubble also has room to name
  the agent. Without a project the agent takes its place.
- Its text is drawn by the system, again for the size in pixels it is shown at.
- Two windows cost more than one, so once the opening hop is over the cat and the notice
  are drawn 12 times a second, and the notice is only drawn and placed when it changed.

**Clicks beside the cat.** Neither AppKit nor Windows lets a click on a transparent
part of a GPU-drawn window reach another application, so the cat's window took every
click in its rectangle. Once a frame the session now asks, for the pointer's position
only, whether a drawable, the background or a plugin's panel shows anything there, and
otherwise lets the window ignore the pointer, the way click-through does.

- The answer comes from the snapshot's triangles and one bit for each 8 by 8 texture
  pixels, made when the texture is loaded. Nothing is read back from the GPU.
- It does not change while a button is held, so a drag cannot lose its window.
- Away from the window the answer is "takes the pointer", so a quick click on the cat
  counts. A click within one frame of entering an empty part may still be lost.
- Ears, whiskers, tail and petting do not depend on it: the pointer they follow comes
  from the input service, not from the window (ADR-0102).
- In Windows window mode the window is an ordinary one and keeps its clicks.

## Consequences

- A cat can no longer be dragged, resized or right-clicked by the empty space around
  it, only by what is drawn.
- Recording a single window, as OBS can, shows the cat without its notices.
- On Windows both parts are type-checked but have not been run.
