# tree-gen – Notes for Claude

Trees for all games: broad-leaved trees and conifers with photographed leaves and bark in four levels of detail, from every twig
down to one quad, without visible swaps. Taken out of `city-simulator` on 24.12.2026 (there `grown.rs`, `trees.rs`, `tree*.gdshader`;
it still draws with its own copy). Used by `conquer-the-stars`. Talk to the user in German; everything in the files is English.

- `crates/tree-gen`: knows no engine. `Kind`, `Tree::write` (an instance of 20 numbers), `grown.rs` (shapes, levels 0–2),
  `shaders/` (Godot's, as text with `#define`s), `pictures/`.
- `crates/tree-gen-godot`: `Trees`: meshes, materials, `MultiMesh` batches. The game decides where trees stand and which batches
  are shown; the shaders decide per tree which level draws it (`Reach`).
- The shaders work with any origin of the picture and any scale (`metres` per unit) and any "up": everything by chance comes from
  the instance's custom data, never from its place in the world.
- `haze`: light of the air and what it swallows per metre, for games with their own air.
- `cover`, `covered`: a picture of the whole screen laid over the trees (clouds before them), off by default.
- `tools/check.sh` before every commit (commit only on request), tests only through `tools/test.sh`.
- `tools/pictures/build.sh` makes the pictures anew (needs numpy, scipy, Pillow in WSL). Sources: `CREDITS.md`, all CC0.
