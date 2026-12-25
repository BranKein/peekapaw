# ADR-0102: Motions of the layered cat and what triggers them

## Status

Accepted (2026-12-24).

## Decision

One motion state in `peekapaw-layered-cat` picks one pose. The highest wins:

| Pose | Trigger | Ends |
| --- | --- | --- |
| Covering its eyes | the system protects keyboard entry | when that ends, or after 30 seconds |
| Lifted | the window follows a held button | on release |
| Agent needs attention | ADR-0103 | after 12 seconds, or a click on the cat |
| Agent finished | ADR-0103 | after 5 seconds, or a click on the cat |
| Sulking, its back turned | 3 more clicks or 2 more touches while angry | after 5 seconds, or when petted; each touch of the tail adds 1.5, up to 10 |
| Angry | 5 clicks within 3 seconds, or 4 touches of whiskers or tail within 6 | after 2 seconds, or when petted |
| Clicked | press and release on the cat | after the reaction |
| Petted | the pointer strokes the head back and forth | 1.2 seconds after the last stroke |
| Batting | the pointer moves briskly within reach | after 0.9 to 1.4 seconds; then a rest of 2 to 6 seconds |
| Hand on the mouse | the pointer moves briskly far from the cat | 1.5 seconds after it stops, or when it comes near |
| Asleep, sitting or as a loaf | 60 seconds (a setting) without input or an event, then a yawn | on any input or event |
| Yawning | that time has passed | after 2.2 seconds, by falling asleep |
| Grooming | a quiet spell, every 3 to 7 minutes at most | after 3.2 seconds |
| Playing | a quiet spell, every 2.5 to 7 minutes at most | after 7 to 14 seconds, or on any input or event |
| Idle | | |

Lifted is above the agent poses because a cat cannot sit and wave in mid-air; the
speech bubble does not depend on the pose and shows meanwhile.

Typing is not a pose: the paws tap in every pose that leaves them on the keyboard.
They take turns, left and right, whichever key is pressed. `InputState` numbers the
presses and passes on only a count per paw and whether one of its keys is still held.
A repeat is no new press, a press shorter than a frame is not lost, and a reset lifts
both paws.

A front leg has one length. What is further away is swiped at from where the paw gets
to, with the elbow bent, while chest and head lean toward it over a seat that stays
put. For the same reason the cat and its desk mouse move together before the paw rests
on it.
The eyes and the head follow the pointer in every pose with open eyes.

An agent's bubble stays visible while the eyes are covered. Up to four events
wait; one that needs attention replaces a finished one on screen.

**Agents at work.** While coding agents work (ADR-0103), one thing for each job stands
to the right of the keyboard: a mouse in a wheel, a bundle of papers or a ball of yarn,
as `cat.work_display` says, or nothing. More than five look like five; the notice has
the number. They are drawn into the cat's own canvas, where that place is free, so they
need no window of their own and clicks beside them pass (ADR-0106).

- Two or three jobs bring out a drop of sweat and make the resting eyes wander. From four
  on the ears droop, the lids hang, the cat sighs, and for three seconds in every thirty
  its eyes spin. This is a mood under the poses in which nobody does anything to the cat,
  not a pose: typing, looking, petting and sleeping go on, and every reaction comes first.
- The notice names the project of a single job, or the number and the newest project. It
  shows for five seconds when the number changes and while the pointer is on the things,
  after any event. With no display there is neither notice nor mood.
- The cat does not lie down or play with yarn meanwhile, which needs the same place.
- Work can go on for hours. The things alone never ask for more than ten frames a second,
  and everything about them is slow enough to look right at that.

**Password entry.** macOS reports `IsSecureEventInputEnabled`, one flag for the
whole session. It says nothing about the application or the keys, and nothing about
keys is read or guessed for this. An application can leave the flag on, so the pose
is capped and only comes back after the flag has been off. Windows has no such flag;
the cat does not cover its eyes there. Guessing from the focused control would need
to inspect other applications.

**Waking.** Every change from asleep to awake plays one head shake of about a second:
the eyes stay shut while the head swings less and less, then open and blink once. A
reaction to somebody (from Petted up) ends it at once, and typing paws do not wait
for it. Only batting and the gaze do.

**Small habits** fill the quiet: an ear twitches, the tail sways and flicks its tip at
a pointer worth chasing, a pointer that rests near the cat gets one slow blink, and
petting that lasts makes it knead. They never hold back a pose from the table.
Randomness comes from hashing the clock, so a test that picks the time also picks the
outcome.

**Variety.** Batting is a tap, a double tap, a hard swat or a catch with both paws; the
soft ones are likelier. A click gets a squint, a surprise or a wink. Playing is lying
down and rolling its head, batting at a ball of yarn, or lying down with one. Each of
these is picked by weight and never comes three times in a row. A click that
acknowledges an agent's event does not count towards anger, and a drag is no click.

**Touch.** A pointer folds the ear it is over, bends the whiskers it brushes, with a
twitch of that cheek and eye, and makes the tail give way. Each springs back with a
quiver. The rig tests the parts where the last frame put them, so size, mirroring and
pose need no cases of their own; the first of ear, whiskers and tail counts, and the
last two reach a little further than they are drawn. A touch is no pose. It only keeps
the cat from batting at the same pointer.

Whiskers and tail add to the one annoyance that clicks use; ears do not. What counts
is coming back, not staying: a touch counts after 100 ms, or at once if the last one
of that part ended less than 1.5 seconds before, so a pointer that merely crosses does
not count. Neither does one that pets, drags or touches a cat calling for an agent.
Movement over the whiskers does not count as petting, which leaves the strokes between
them.

**Clicks and petting** are observed, never consumed. The overlay session already
knows the pointer and the button from the input service. It publishes both with
whether the window takes pointer events; when it does not, the cat only looks.
Dragging (ADR-0080), the context menu and click-through therefore behave as before,
except that clicks beside the drawn cat pass to what is behind (ADR-0106). A
press that lasts over 400 ms or moves over 12 points on the desktop is a drag, and a
plugin's control keeps its own clicks. In click-through the cat does not react to a
click, because the click belongs to what is beneath it.

The runtime keeps these signals as a latest value beside the command queue, so they
can never delay a key release.

**Settings.** `cat.batting` turns off reaching for the pointer; the gaze stays.
`cat.desk_mouse` takes the small mouse off the desk: it fades out, a paw on it returns to
the keyboard, and nothing else moves over to fill the gap.
`cat.sleep_after_minutes` is 1 by default, and `null` means never. The settings show
these three only while a cat is active, and hide the motion, expression, sound,
key-image and behavior shortcut settings then, because a cat has none of those.

## Consequences

- Clicks and petting need the same Input Monitoring permission as typing.
- A habit costs frames only while something visibly moves (ADR-0101).
- Everything a play shows stays inside the window, so the yarn grows in near the edge
  and does not roll across it. A test draws every play of every cat to check this.
- While the flag is on, macOS hides keys from the cat, so it cannot type then.
