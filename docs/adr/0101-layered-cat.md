# ADR-0101: A layered cat beside the Live2D models

## Status

Accepted (2026-12-24).

## Context

The product needs its own cat, drawn from scratch. A new Live2D model needs a rig
made by hand in the Cubism Editor, and its `.moc3` can only be changed there. The
motions this cat needs (ADR-0102) are reactions to state, not authored clips.

## Decision

- The cat is a set of separately drawn parts that code places every frame. The
  crate `bongocat-layered-cat` owns the parts and turns them into the existing
  `RenderSnapshot`: one quad per part, one texture atlas. The Metal and D3D11
  renderers do not change and do not know which kind of model they draw.
- It is an ordinary model package. Its `model3.json` names a layer list,
  `*.layers.json`, where a Live2D package names its moc. That is the only thing
  that tells the two apart; path safety, limits, textures and the cover are shared.
- Every frame emits the same drawables in the same order. Parts that a pose does
  not use are invisible, because the renderers match drawables by position.
- `tools/peekapaw-art/build.py` is the source of the drawing. It writes the atlas
  and the layer list; both are committed so that a build needs no Python.
- `peekapaw` is the default model and the fallback when a selection is unusable.
  A selection a user already saved is kept. The three Live2D presets stay.
- The cat has no motions or expressions to trigger, no key images, and binds every
  key by the half of the keyboard it is on.

## Consequences

- The cat scales with the same bilinear sampling as Live2D textures. The atlas is
  drawn at 1.5 times the canvas, which is sharp up to the default size on a Retina
  display and softens above roughly 140%.
- Importing a layered package is not offered: the rig in code knows only these
  parts, so another drawing would have to use the same names and places.
- Removing the Live2D presets later needs new fixtures first: the Cubism, runtime,
  settings, shortcut and packaging tests all run on them.
