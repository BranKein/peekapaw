# ADR-0102: Motions of the layered cat and what triggers them

## Status

Accepted (2026-12-24).

## Decision

One motion state in `bongocat-layered-cat` picks one pose. The highest wins:

| Pose | Trigger | Ends |
| --- | --- | --- |
| Covering its eyes | the system protects keyboard entry | when that ends, or after 30 seconds |
| Agent needs attention | ADR-0103 | after 12 seconds, or a click on the cat |
| Agent finished | ADR-0103 | after 5 seconds, or a click on the cat |
| Clicked | press and release on the cat | after the reaction |
| Petted | the pointer strokes the head back and forth | 1.2 seconds after the last stroke |
| Idle | | |

Typing is not a pose: the paws tap in every pose that leaves them on the keyboard.
An agent's bubble stays visible while the eyes are covered. Up to four events
wait; one that needs attention replaces a finished one on screen.

**Password entry.** macOS reports `IsSecureEventInputEnabled`, one flag for the
whole session. It says nothing about the application or the keys, and nothing about
keys is read or guessed for this. An application can leave the flag on, so the pose
is capped and only comes back after the flag has been off. Windows has no such flag;
the cat does not cover its eyes there. Guessing from the focused control would need
to inspect other applications.

**Clicks and petting** are observed, never consumed. The overlay session already
knows the pointer and the button from the input service, and publishes the pointer
only while the window takes pointer events. Dragging (ADR-0080), the context menu
and click-through therefore behave as before. A press that lasts over 400 ms or
moves over 12 points on the desktop is a drag, and a plugin's control keeps its own
clicks. In click-through the cat does not react, because the click belongs to what
is beneath it.

The runtime keeps these signals as a latest value beside the command queue, so they
can never delay a key release.

## Consequences

- Clicks and petting need the same Input Monitoring permission as typing.
- While the flag is on, macOS hides keys from the cat, so it cannot type then.
