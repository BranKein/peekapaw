# ADR-0107: The cat leaves the display for full screen

## Status

Accepted (2026-12-25).

## Decision

**What makes it leave.** `overlay.hide_on_fullscreen`, on by default, is one switch with
a meaning for each system. `peekapaw_platform::full_screen_wants(display)` answers it
with yes or no, once a second, and nothing about the program is kept or logged.

- Windows: the foreground window covers the whole display the cat is on. The desktop,
  the taskbars, hidden and cloaked windows, windows of our own and maximized windows
  with a title do not count.
- macOS: a video does. There is no public way to ask that, so two facts have to meet: an
  ordinary window of a program covers the display, and that same program keeps the
  display awake (`PreventUserIdleDisplaySleep` or `NoDisplaySleepAssertion`). Neither
  list needs a permission as long as window names are not read.
  - Beside a camera housing a full-screen window begins below it, exactly where a zoomed
    one begins. The menu bar's window tells them apart: while it is on the display, only
    a window over the whole of it counts. macOS 27 keeps
    listing the menu bar there, but under a strip as wide as the display that a zoomed
    window does not have (seen with a full-screen video in Chrome).
  - A browser may hold the assertion through a helper. A helper belongs to the
    application it says it acts for, whose bundle it lies in, or which the system holds
    responsible for a WebKit service. `caffeinate` belongs to nobody.
- The answer must stay the same for a second, and for three before the cat returns on
  macOS, where a pause or a seek drops the assertion.

**The trip.** `trip.rs` in the overlay crate is a state machine with an injected clock:
startled, walking, outside, one of three peeks at random, gone, and the walk back. A
change of mind turns it around where it is.

- The cat leaves by the nearest side edge, or by the other one if a display is joined to
  the nearest. The window itself never leaves the display: the picture is shifted inside
  it and its edge cuts the cat off, so nothing shows on a display beside or below.
- `Trip::home` is where the window belongs. It is what gets saved, also on quitting, and
  the correction of ADR-0045 rests meanwhile. A changed display, setting or model ends
  the trip at once, at home or at the nearest visible place.
- Away from home the window lets the pointer through, the cat takes no input, and plugin
  panels and notices are not shown. A notice that is still current appears on return.
- The runtime learns of it through `CompanionSignals::outing`, like the pointer, and
  draws nothing while the cat is gone.
- On macOS the cat steps eleven times a second on its way. Moving the window costs more
  than drawing it, and at the full frame rate the walk took 12% of a core instead of 5.
- `RenderSnapshot::can_walk` is false for Live2D models, which fade out and in instead.
- The Windows window mode is a capture source and stays as it is.

**The walk** has a body, legs and paws of its own in the atlas. Head, eyes and tail are
the seated cat's, so all five cats and every later change to a face apply to it.

## Consequences

- A program that fills the display and keeps it awake for another reason, such as a
  presentation or a call in full screen, counts as a video on macOS.
- A video whose program does not keep the display awake is not noticed.
- On Windows a click on another display makes another window the foreground one, and the
  cat returns to the display with the full-screen program.
- Real full-screen videos and everything on Windows still have to be tried by hand.
