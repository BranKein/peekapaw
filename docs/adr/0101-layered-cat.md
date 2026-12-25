# ADR-0101: Layered cats beside the Live2D models

## Status

Accepted (2026-12-24).

## Context

The product needs its own cats, drawn from scratch. A new Live2D model needs a rig
made by hand in the Cubism Editor, and its `.moc3` can only be changed there. The
motions these cats need (ADR-0102) are reactions to state, not authored clips.

## Decision

- A cat is a set of separately drawn parts that code places every frame. The
  crate `bongocat-layered-cat` owns the parts and turns them into the existing
  `RenderSnapshot`: one quad per part, or a strip bent along a curve for the legs
  and the tail, all from one texture atlas. The Metal and D3D11
  renderers do not know which kind of model they draw. The one part that is not in the
  atlas is a project's name (ADR-0103).
- It is an ordinary model package. Its `model3.json` names a layer list,
  `*.layers.json`, where a Live2D package names its moc. That is the only thing
  that tells the two apart; path safety, limits, textures and the cover are shared.
- Every frame emits the same drawables in the same order. Parts that a pose does
  not use are invisible, because the renderers match drawables by position.
- Five cats share one rig and every motion: `grey`, `calico`, `tuxedo`, `siamese`
  and `cheese`. What differs is data: the atlas, and a short `shape` list in the
  layer file (head and body size, kind of eye). A sixth cat needs no new code.
- The eyes are holes in the head part. Pupils move behind them and lids close over
  them, so nothing has to be masked.
- `tools/peekapaw-art/build.py` is the source of the drawings. It writes the
  atlases and the layer lists; both are committed so that a build needs no Python.
- `grey` is the default model and the fallback when a selection is unusable. A
  selection a user already saved is kept. The cats come first in the model library,
  under translated names; the three Live2D presets stay after them.
- A cat has no motions or expressions to trigger, no key images, and does not
  care which key is pressed (ADR-0102).
- A layered cat is drawn only as often as it visibly moves, and at most about 30
  times a second. After each frame the cat works out how long nothing on it will move
  by about a pixel, at most 100 ms, and the runtime sleeps until then. A press, an
  agent event and a password field are drawn at once; the eyes follow a pointer within
  50 ms, and a pointer that starts to move is noticed within 66 ms. Presenting a frame
  costs the same however little changed in it, so fewer frames is what saves power.
- The macOS frame loop sleeps until the runtime announces a frame or a snapshot, with
  the hidden-overlay cadence of 100 ms as a heartbeat. It ticks at the configured rate
  only while something in the overlay itself moves: a fade, a resize drag, a plugin
  layer. The Windows tick also pumps the window's messages and keeps its steady pace.
- The loops that only poll wake less often. The macOS input run loop sleeps up to
  100 ms instead of 10 ms while no gamepad is connected and no recovery is due. Its
  event tap wakes it for every edge, reconciliation keeps its 250 ms interval, and
  only pointer moves are gathered, for 30 ms.

## Consequences

- A cat scales with the same bilinear sampling as Live2D textures. The atlas is
  drawn at twice the canvas, which is sharp up to about 180% on a Retina display.
- Importing a layered package is not offered: the rig in code knows only these
  parts, so another drawing would have to use the same names and places.
- Removing the Live2D presets later needs new fixtures first: the Cubism, runtime,
  settings, shortcut and packaging tests all run on them.
