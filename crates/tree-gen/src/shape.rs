//! Corners of a tree's mesh.

/// A mesh in the tree's own space: 1 = crown radius sideways, 1 = height upwards. UV.x is −1
/// on the trunk, else how far out in the crown a point lies (0 middle, 1 outside: darker
/// inside); UV.y the height within the crown (darker below).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Near trees: where a twig samples the twigs' picture; on wood the share round the stem.
    pub uv2s: Vec<[f32; 2]>,
    /// The point a vertex shrinks to or grows from, and the tree's height in crown radii as it was
    /// made, plus how many levels it goes early (see `grown.rs`).
    pub morphs: Vec<[f32; 4]>,
}

pub(crate) fn normalise(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    [v[0] / l, v[1] / l, v[2] / l]
}

pub(crate) fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Shape {
    pub(crate) fn push_card(
        &mut self,
        p: [[f32; 3]; 3],
        n: [[f32; 3]; 3],
        uv: [[f32; 2]; 3],
        uv2: [[f32; 2]; 3],
    ) {
        // Counter-clockwise seen from outside; written the other way round, as Godot's front
        // faces are clockwise.
        for k in [0, 2, 1] {
            self.positions.push(p[k]);
            self.normals.push(n[k]);
            self.uvs.push(uv[k]);
            self.uv2s.push(uv2[k]);
        }
    }
}
