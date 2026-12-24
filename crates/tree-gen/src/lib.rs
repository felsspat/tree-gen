//! Trees for all games: how each kind looks in four levels of detail ([`grown`], the last one a
//! single quad), the pictures of leaves and bark, Godot's shaders as text, and how a tree
//! becomes an instance of its mesh ([`Tree::write`]). Taken out of `city-simulator`.

pub mod grown;
pub mod shape;

use basics_rng::Rng;
use grown::VARIANTS;

/// The sort of tree; decides its shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A broad-leaved tree with a round crown (the most common).
    #[default]
    Round,
    /// A broad-leaved tree with a tall, narrow crown.
    Tall,
    Conifer,
    /// A small or young tree.
    Small,
    /// A high, clear trunk and a broad crown.
    Street,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Round,
        Kind::Tall,
        Kind::Conifer,
        Kind::Small,
        Kind::Street,
    ];

    /// A summer green of the kind (linear light).
    pub fn green(self) -> [f32; 3] {
        match self {
            Kind::Round => [0.066, 0.118, 0.024],
            Kind::Tall => [0.074, 0.126, 0.025],
            Kind::Conifer => [0.036, 0.059, 0.019],
            Kind::Small => [0.084, 0.138, 0.028],
            Kind::Street => [0.075, 0.130, 0.028],
        }
    }
}

/// Radius of the trunk of a tree of some height, metres.
pub fn trunk_radius(height: f32) -> f32 {
    (0.06 + 0.013 * height).clamp(0.08, 0.5)
}

/// How far from the camera each level of detail reaches, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// Every twig, with shadows.
    pub closest: f32,
    /// A third of the twigs, larger ones.
    pub near: f32,
    /// Half of those, larger again.
    pub middle: f32,
    /// One quad per tree; the trees shrink away before.
    pub far: f32,
}

impl Default for Reach {
    fn default() -> Self {
        Self {
            closest: 90.0,
            near: 300.0,
            middle: 1000.0,
            far: 5000.0,
        }
    }
}

/// Numbers per instance: transform (12, rows), colour (4), custom data (4).
pub const STRIDE: usize = 20;

/// One tree as it stands: y up, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    pub foot: [f32; 3],
    pub kind: Kind,
    pub height: f32,
    /// Radius of the crown.
    pub crown: f32,
    /// Decides everything by chance: turn, tone, which of the kind's trees.
    pub seed: u64,
}

impl Tree {
    /// Which of a kind's different trees this one is.
    pub fn variant(&self) -> usize {
        (basics_rng::hash_parts(0x7ee6, &[self.seed]) % VARIANTS as u64) as usize
    }

    /// Appends the tree to an instance buffer ([`STRIDE`] numbers): transform, colour, and the
    /// trunk's radius per crown radius with a number by chance (0 … 1) as custom data.
    pub fn write(&self, buffer: &mut Vec<f32>) {
        let mut rng = Rng::from_hash(basics_rng::hash_parts(0x7ee5, &[self.seed]));
        let (sin, cos) = (rng.range(0.0, std::f64::consts::TAU) as f32).sin_cos();
        let (r, h) = (self.crown.max(0.1), self.height);
        let [x, y, z] = self.foot;
        buffer.extend([
            r * cos,
            0.0,
            r * sin,
            x,
            0.0,
            h,
            0.0,
            y,
            -r * sin,
            0.0,
            r * cos,
            z,
        ]);
        let tone = rng.range(0.8, 1.2) as f32;
        // Some a little yellower, some a little bluer.
        let hue = rng.range(-0.12, 0.12) as f32;
        let [red, green, blue] = self.kind.green();
        buffer.extend([
            red * tone * (1.0 + hue),
            green * tone,
            blue * tone * (1.0 - hue),
            1.0,
        ]);
        let chance = rng.range(0.0, 1.0) as f32;
        buffer.extend([trunk_radius(h) / r, chance, 0.0, 0.0]);
    }
}

/// The twigs' picture (PNG), see `tools/pictures`.
pub const TWIGS: &[u8] = include_bytes!("../pictures/twigs.png");
/// Bark of broad-leaved trees and of conifers (JPEG).
pub const BARKS: [&[u8]; 2] = [
    include_bytes!("../pictures/bark.jpg"),
    include_bytes!("../pictures/bark_conifer.jpg"),
];

/// Godot's shader for a level of [`grown::grown`].
pub fn shader(level: usize) -> String {
    include_str!("shaders/tree.gdshader").replace("// DEFINES", &grown::defines(level))
}

/// How far a crown's outline on the far quad reaches beyond its radius.
pub const FAR_REACH: f32 = 1.22;

/// Godot's shader for the far quads of round crowns or (`cone`) conifers.
pub fn far_shader(cone: bool) -> String {
    let defines = if cone {
        "#define BOTTOM 0.10\n#define CONE"
    } else {
        "#define BOTTOM 0.30"
    };
    include_str!("shaders/tree_far.gdshader").replace("// DEFINES", defines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tree_becomes_the_same_instance_every_time() {
        let tree = Tree {
            foot: [5.0, 30.0, -2.0],
            kind: Kind::Round,
            height: 20.0,
            crown: 4.0,
            seed: 9,
        };
        let (mut a, mut b) = (Vec::new(), Vec::new());
        tree.write(&mut a);
        tree.write(&mut b);
        assert_eq!(a, b);
        assert_eq!(a.len(), STRIDE);
        assert_eq!([a[3], a[7], a[11]], tree.foot);
        assert_eq!(a[5], 20.0);
        assert!((a[0].hypot(a[8]) - 4.0).abs() < 1e-4);
        assert!((a[16] - trunk_radius(20.0) / 4.0).abs() < 1e-6);
        assert!((0.0..1.0).contains(&a[17]));
    }

    #[test]
    fn shaders_have_their_settings() {
        for level in 0..grown::LEVELS {
            assert!(shader(level).contains(&format!("#define LEVEL {level}")));
        }
        assert!(far_shader(true).contains("#define CONE"));
        assert!(!far_shader(false).contains("#define CONE"));
    }
}
