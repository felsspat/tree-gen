# tree-gen

Broad-leaved trees and conifers for games in Rust and Godot, with photographed leaves and bark in four levels of detail: from every
twig down to one quad, without visible swaps.

- `crates/tree-gen`: shapes, pictures and shaders, without any engine.
- `crates/tree-gen-godot`: meshes, materials and `MultiMesh` batches for Godot 4 (through [gdext](https://github.com/godot-rust/gdext)).

The game decides where trees stand and which batches are shown; the shaders decide per tree which level draws it.

Building it needs [rust-basics](https://github.com/felsspat/rust-basics) in a folder beside this one.

## Licence

MIT or Apache 2.0, as you like (`LICENSE-MIT`, `LICENSE-APACHE`). The pictures are CC0, see `CREDITS.md`.
