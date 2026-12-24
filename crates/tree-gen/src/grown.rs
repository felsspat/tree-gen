//! Trees as seen near: a bent, tapering trunk with bark, branches into a dozen or
//! more boughs, and on every bough twigs of photographed leaves (beech, oak, maple; spruce
//! branches in whorls on conifers; `pictures/twigs.png`, made by `tools/pictures/build.sh`).
//!
//! Three levels of the same tree: the closest has every twig, the near one a third of them, larger,
//! the middle one half of those, larger again. Every vertex knows what it belongs to and up to which
//! level it stays ([`Shape::morphs`]), so a level turns into the next one smoothly in the vertex
//! shader before it is swapped.
//!
//! Worked out in a space where the crown's radius is 1 in every direction ("metric": heights
//! times [`Habit::aspect`]); the shader keeps the twigs' shape on crowns of other proportions.

use std::f32::consts::{PI, TAU};

use crate::Kind;
use crate::shape::{Shape, add, cross, normalise, scale};

/// The levels of detail ([`grown`]).
pub const CLOSEST: usize = 0;
pub const NEAR: usize = 1;
pub const MIDDLE: usize = 2;
pub const LEVELS: usize = 3;

/// How large the twigs are in each level.
const SIZE: [f32; LEVELS] = [1.0, 1.6, 2.15];
/// [`Shape::morphs`]'s last number: the tree's height plus this for every level more a vertex
/// would have to stay to be in the middle one.
const RANK: f32 = 100.0;
/// Trunks and branches are stored with this radius (crown radii) per trunk radius; the shader
/// gives them the tree's real one.
const BARK: f32 = 0.1;
/// How far the halves of a broad-leaved twig are folded up (share of its half width).
const FOLD: f32 = 0.55;
/// The trunk reaches this far below the ground (slopes, the ground's coarser grid).
pub const TRUNK_FOOT: f32 = -0.04;

/// How many different trees there are of a kind.
pub const VARIANTS: usize = 2;

/// A cell of the twigs' picture (column, row).
type Cell = [f32; 2];
const BEECH: Cell = [0.0, 0.0];
const OAK: Cell = [1.0, 0.0];
const MAPLE: Cell = [0.0, 1.0];
const SPRUCE: Cell = [1.0, 1.0];

/// How a kind grows.
struct Habit {
    /// The crown's bottom (share of the height).
    bottom: f32,
    /// Where the crown is widest (share of its height).
    widest: f32,
    /// The crown's height in crown radii.
    aspect: f32,
    boughs: usize,
    twigs: usize,
    cells: [Cell; VARIANTS],
}

fn habit(kind: Kind) -> Habit {
    let h = |bottom, widest, aspect, boughs, twigs, cells| Habit {
        bottom,
        widest,
        aspect,
        boughs,
        twigs,
        cells,
    };
    match kind {
        Kind::Round => h(0.2, 0.42, 2.0, 17, 420, [BEECH, OAK]),
        Kind::Tall => h(0.1, 0.4, 4.0, 20, 450, [BEECH, BEECH]),
        Kind::Conifer => h(0.06, 0.0, 4.0, 20, 0, [SPRUCE, SPRUCE]),
        Kind::Small => h(0.22, 0.45, 1.6, 11, 270, [BEECH, MAPLE]),
        Kind::Street => h(0.32, 0.42, 1.7, 15, 390, [MAPLE, BEECH]),
    }
}

/// Random numbers, the same for every tree of a kind and variant.
struct Dice(basics_rng::Rng);

impl Dice {
    fn new(kind: Kind, variant: usize) -> Self {
        Self(basics_rng::Rng::from_hash(basics_rng::hash_parts(
            0x1eaf,
            &[kind as u64, variant as u64],
        )))
    }

    fn range(&mut self, a: f32, b: f32) -> f32 {
        self.0.range(f64::from(a), f64::from(b)) as f32
    }
}

struct Grown {
    shape: Shape,
    habit: Habit,
    cell: Cell,
    level: usize,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    add(a, scale(b, -1.0))
}

fn length(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// A corner: place, normal, UV, UV2, the point it belongs to (places and normals metric).
#[derive(Clone, Copy)]
struct Corner {
    p: [f32; 3],
    n: [f32; 3],
    uv: [f32; 2],
    uv2: [f32; 2],
    centre: [f32; 3],
}

impl Grown {
    /// Metric height of the whole tree.
    fn height(&self) -> f32 {
        self.habit.aspect / (1.0 - self.habit.bottom)
    }

    /// A metric point in the tree's own space.
    fn own(&self, p: [f32; 3]) -> [f32; 3] {
        [p[0], p[1] / self.height(), p[2]]
    }

    /// The metric height of the crown's share `t`.
    fn crown_y(&self, t: f32) -> f32 {
        (self.habit.bottom + t * (1.0 - self.habit.bottom)) * self.height()
    }

    /// A four-sided face that stays up to the level `last`.
    fn face(&mut self, q: [Corner; 4], last: usize) {
        let k = self.height();
        for t in [[0, 1, 2], [0, 2, 3]] {
            let c = t.map(|i| q[i]);
            let own = c.map(|c| self.own(c.p));
            let normals = c.map(|c| normalise([c.n[0], c.n[1] * k, c.n[2]]));
            self.shape
                .push_card(own, normals, c.map(|c| c.uv), c.map(|c| c.uv2));
            // `push_card` writes the corners in this order.
            for i in [0, 2, 1] {
                let m = self.own(c[i].centre);
                let rank = k + RANK * (MIDDLE - last) as f32;
                self.shape.morphs.push([m[0], m[1], m[2], rank]);
            }
        }
    }

    /// A twig: a card from `base` along `along` (its length), `across` half its width. Normals at
    /// its foot and its tip. `light`: how open it lies (0 deep inside .. 1 outside). `half`: only
    /// the picture's left or right half (a branch folded along its stem).
    fn twig(
        &mut self,
        [base, along, across]: [[f32; 3]; 3],
        normals: [[f32; 3]; 2],
        light: f32,
        last: usize,
        half: Option<bool>,
    ) {
        if last < self.level {
            return;
        }
        if half.is_none() {
            // Folded along its stem, so it is never seen as one flat sheet, and each half takes
            // the light a little differently.
            let up = scale(normalise(cross(along, across)), length(across) * FOLD);
            for (side, s) in [(false, -1.0), (true, 1.0)] {
                let tilted = add(across, scale(up, s));
                let out = scale(normalise(across), 0.3 * s);
                let n = normals.map(|n| normalise(add(n, out)));
                self.twig([base, along, tilted], n, light, last, Some(side));
            }
            return;
        }
        let centre = add(base, scale(along, 0.5));
        let grow = SIZE[self.level];
        let (u0, u1) = match half {
            None => (-1.0, 1.0),
            Some(false) => (-1.0, 0.0),
            Some(true) => (0.0, 1.0),
        };
        let (cell, low, aspect) = (self.cell, self.crown_y(0.0), self.habit.aspect);
        let corner = |u: f32, v: f32| {
            let p = add(base, add(scale(along, v), scale(across, u)));
            Corner {
                p: add(centre, scale(sub(p, centre), grow)),
                n: normals[usize::from(v > 0.5)],
                uv: [light, ((p[1] - low) / aspect).clamp(0.0, 1.0)],
                uv2: [
                    (cell[0] + 0.5 + u * 0.494) * 0.5,
                    (cell[1] + 0.997 - v * 0.99) * 0.5,
                ],
                centre,
            }
        };
        let q = [
            corner(u0, 0.0),
            corner(u1, 0.0),
            corner(u1, 1.0),
            corner(u0, 1.0),
        ];
        self.face(q, last);
    }

    /// Wood along points, each with its radius in trunk radii. `mark`: UV.x (−1 trunk, −2
    /// branch).
    fn wood(&mut self, line: &[([f32; 3], f32)], sides: usize, mark: f32, last: usize) {
        if last < self.level {
            return;
        }
        let (low, aspect) = (self.crown_y(0.0), self.habit.aspect);
        let corner = |i: usize, k: usize| {
            let (p, r) = line[i];
            let before = line[i.saturating_sub(1)].0;
            let after = line[(i + 1).min(line.len() - 1)].0;
            let along = normalise(sub(after, before));
            let helper = if along[1].abs() > 0.9 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let s = normalise(cross(helper, along));
            let t = cross(along, s);
            let round = k as f32 / sides as f32;
            let (sin, cos) = (round * TAU).sin_cos();
            let n = add(scale(s, cos), scale(t, sin));
            // Branches bend with the crown, the trunk stands still.
            let up = if mark < -1.5 {
                ((p[1] - low) / aspect).clamp(0.0, 1.0)
            } else {
                0.0
            };
            Corner {
                p: add(p, scale(n, r * BARK)),
                n,
                uv: [mark, up],
                uv2: [round, 0.0],
                centre: p,
            }
        };
        for i in 0..line.len() - 1 {
            for k in 0..sides {
                let q = [
                    corner(i, k),
                    corner(i, k + 1),
                    corner(i + 1, k + 1),
                    corner(i + 1, k),
                ];
                self.face(q, last);
            }
        }
    }

    /// The trunk up to the share `top` of the crown, a little crooked; its points.
    fn trunk(&mut self, dice: &mut Dice, top: f32) -> Vec<([f32; 3], f32)> {
        const STEPS: usize = 5;
        let k = self.height();
        let (from, end) = (self.crown_y(0.0).max(0.1 * k), self.crown_y(top));
        // Wider at the foot.
        let mut line = vec![
            ([0.0, TRUNK_FOOT * k, 0.0], 1.6),
            ([0.0, 0.01 * k, 0.0], 1.3),
            ([0.0, 0.045 * k, 0.0], 1.0),
        ];
        let (mut x, mut z) = (0.0, 0.0);
        for i in 0..=STEPS {
            let t = i as f32 / STEPS as f32;
            if i > 0 {
                x += dice.range(-0.05, 0.05);
                z += dice.range(-0.05, 0.05);
            }
            let r = 0.88 * (1.0 - t).powf(0.8) + 0.12;
            line.push(([x, from + (end - from) * t, z], r.min(0.93)));
        }
        if self.level == MIDDLE {
            let few = [line[0], line[2], line[5], line[8]];
            self.wood(&few, 4, -1.0, MIDDLE);
        } else {
            self.wood(&line, 8, -1.0, MIDDLE);
        }
        line
    }

    fn broadleaf(&mut self, dice: &mut Dice) {
        let h = &self.habit;
        let (n, widest, aspect, twigs) = (h.boughs, h.widest, h.aspect, h.twigs);
        // How far the crown reaches at a share of its height.
        let reach = move |t: f32| {
            let d = if t < widest {
                (widest - t) / (widest + 0.1)
            } else {
                (t - widest) / (1.0 - widest + 0.03)
            };
            (1.0 - d * d).max(0.0).sqrt()
        };
        let trunk = self.trunk(dice, 0.78);
        let on_trunk = |y: f32| {
            let i = trunk
                .iter()
                .rposition(|(p, _)| p[1] <= y)
                .unwrap_or(0)
                .min(trunk.len() - 2);
            let ((a, ra), (b, rb)) = (trunk[i], trunk[i + 1]);
            let f = ((y - a[1]) / (b[1] - a[1])).clamp(0.0, 1.0);
            (add(a, scale(sub(b, a), f)), ra + (rb - ra) * f)
        };
        let golden = PI * (3.0 - 5f32.sqrt());
        let turn = dice.range(0.0, TAU);
        // Boughs: middle and radius; the twigs of the highest ones end at the top of the tree.
        let top = 1.04 - 0.6 / aspect;
        let boughs: Vec<([f32; 3], f32)> = (0..n)
            .map(|i| {
                let t = 0.12 + (top - 0.12) * (i as f32 + dice.range(0.2, 0.8)) / n as f32;
                let r = dice.range(0.36, 0.47);
                let out = (reach(t) - r).max(0.0) * dice.range(0.82, 1.0);
                let a = turn + golden * i as f32 + dice.range(-0.25, 0.25);
                ([out * a.cos(), self.crown_y(t), out * a.sin()], r)
            })
            .collect();
        let middle = [0.0, self.crown_y(widest), 0.0];
        for (i, (c, r)) in boughs.iter().enumerate() {
            // A branch from the trunk up into the bough.
            let out = (c[0] * c[0] + c[2] * c[2]).sqrt();
            let from_y = (c[1] - 0.25 * r - 0.7 * out).max(self.crown_y(0.0) - 0.15);
            let (from, thick) = on_trunk(from_y);
            let knee = add(
                scale(add(from, *c), 0.5),
                [0.0, -0.07 + dice.range(-0.05, 0.05), 0.0],
            );
            let w = (thick * 0.6).min(0.45);
            self.wood(&[(from, w), (knee, w * 0.65), (*c, w * 0.3)], 5, -2.0, NEAR);
            for j in 0..3 {
                let d = normalise([
                    dice.range(-1.0, 1.0) + c[0],
                    dice.range(-0.2, 1.0),
                    dice.range(-1.0, 1.0) + c[2],
                ]);
                let root = add(*c, scale(sub(knee, *c), dice.range(0.0, 0.5)));
                let tip = add(*c, scale(d, r * 0.75));
                self.wood(
                    &[(root, w * 0.3), (tip, w * 0.1)],
                    3,
                    -2.0,
                    if j == 0 && i % 3 == 0 { NEAR } else { CLOSEST },
                );
            }
        }
        // Twigs all over the boughs, none deep inside a neighbouring one.
        let of = twigs.div_ceil(n) as f32;
        for k in 0..twigs {
            let (c, r) = boughs[k % n];
            let m = (k / n) as f32;
            let mut best = ([0.0; 3], f32::MIN);
            for _ in 0..5 {
                let y = 1.0 - 2.0 * ((m + dice.range(0.0, 1.0)) / of).powf(0.85);
                let ring = (1.0 - y * y).max(0.0).sqrt();
                let a = golden * m + dice.range(-0.5, 0.5) + k as f32;
                let d = [ring * a.cos(), y, ring * a.sin()];
                let tip = add(c, scale(d, r));
                // How far out of the nearest other bough it lies (1: on its surface).
                let free = boughs
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != k % n)
                    .map(|(_, (o, or))| length(sub(tip, *o)) / or)
                    .fold(f32::MAX, f32::min);
                if free > best.1 {
                    best = (d, free);
                }
                if free > 0.85 {
                    break;
                }
            }
            let (d, free) = best;
            let shell = add(c, scale(d, r));
            let crown = normalise(sub(shell, middle));
            let long = 0.37 * dice.range(0.85, 1.2);
            let jitter = [
                dice.range(-0.45, 0.45),
                dice.range(-0.35, 0.35),
                dice.range(-0.45, 0.45),
            ];
            let dir = normalise(add(add(d, scale(crown, 0.35)), jitter));
            let base = add(c, scale(d, r * dice.range(0.35, 0.75)));
            let face = normalise([
                dice.range(-0.9, 0.9),
                dice.range(0.1, 1.0),
                dice.range(-0.9, 0.9),
            ]);
            let across = scale(normalise(cross(dir, face)), long * 0.5);
            // Round like the bough and like the whole crown: clumps in light and shade.
            let normal = normalise(add(scale(d, 0.55), scale(crown, 0.6)));
            let out = (shell[0] * shell[0] + shell[2] * shell[2]).sqrt();
            let t = (shell[1] - self.crown_y(0.0)) / aspect;
            let open = (out / reach(t.clamp(0.02, 0.98)).max(0.25)).max((t - 0.75) * 4.0);
            let light = open.min(1.0) * (0.78 + 0.22 * d[1]) * free.clamp(0.5, 1.0);
            self.twig(
                [base, scale(dir, long), across],
                [normal; 2],
                light.clamp(0.0, 1.0),
                last_of(k, 3),
                None,
            );
        }
        // Leaves in the shade inside, so the sky does not show through everywhere.
        for i in 0..24 {
            let t = 0.2 + 0.6 * i as f32 / 23.0;
            let a = golden * i as f32;
            let out = reach(t) * 0.35;
            let base = [out * a.cos(), self.crown_y(t) - 0.25, out * a.sin()];
            let dir = normalise([a.cos() * 0.3, 1.0, a.sin() * 0.3]);
            let face = [a.cos(), 0.0, a.sin()];
            let across = scale(normalise(cross(dir, face)), 0.3);
            self.twig(
                [base, scale(dir, 0.6), across],
                [normalise(add(face, [0.0, 0.4, 0.0])); 2],
                0.1,
                last_of(i, 2),
                None,
            );
        }
    }

    /// Whorls of branches, long below and short above, hanging a little; each folded along its
    /// stem like a roof.
    fn conifer(&mut self, dice: &mut Dice) {
        self.trunk(dice, 0.97);
        let whorls = self.habit.boughs;
        for i in 0..whorls {
            let t = i as f32 / whorls as f32;
            let n = match t {
                t if t > 0.8 => 5,
                t if t > 0.45 => 7,
                _ => 9,
            };
            let turn = dice.range(0.0, TAU);
            for k in 0..n {
                let a = turn + (k as f32 + dice.range(-0.2, 0.2)) / n as f32 * TAU;
                let long = (0.98 * (1.0 - t).powf(0.85) + 0.06) * dice.range(0.86, 1.05);
                let y = self.crown_y(t * 0.93 + 0.05) + dice.range(-0.08, 0.08);
                // Lower branches hang, upper ones point up.
                let slope = -0.42 + 0.75 * t + dice.range(-0.08, 0.08);
                let (out, side) = ([a.cos(), 0.0, a.sin()], [-a.sin(), 0.0, a.cos()]);
                let along = scale(normalise([out[0], slope, out[2]]), long);
                let half = long * 0.36 + 0.05;
                for right in [false, true] {
                    let s = if right { 1.0 } else { -1.0 };
                    let droop = dice.range(0.35, 0.75);
                    // `across` points to the right; both halves hang down from the stem.
                    let across = add(scale(side, half), [0.0, -s * droop * half, 0.0]);
                    let normal = add(
                        add(scale(out, 0.75), [0.0, 0.55, 0.0]),
                        scale(side, s * 0.35),
                    );
                    self.twig(
                        [[0.0, y, 0.0], along, across],
                        [normalise(add(normal, [0.0, 0.3, 0.0])), normalise(normal)],
                        0.92,
                        match (k + i) % 2 {
                            0 if i % 2 == 0 => MIDDLE,
                            0 => NEAR,
                            _ => CLOSEST,
                        },
                        Some(right),
                    );
                }
            }
        }
        // The tip.
        for k in 0..3 {
            let a = k as f32 / 3.0 * PI;
            self.twig(
                [
                    [0.0, self.crown_y(0.9), 0.0],
                    [0.0, 0.1 * self.habit.aspect, 0.0],
                    [a.cos() * 0.09, 0.0, a.sin() * 0.09],
                ],
                [normalise([-a.sin(), 0.6, a.cos()]); 2],
                1.0,
                MIDDLE,
                None,
            );
        }
    }
}

/// The last level the `k`-th twig is in: every `n`-th stays in the near one, half of those in the
/// middle one.
fn last_of(k: usize, n: usize) -> usize {
    if k.is_multiple_of(2 * n) {
        MIDDLE
    } else if k.is_multiple_of(n) {
        NEAR
    } else {
        CLOSEST
    }
}

/// A tree of a kind in a level of detail, as the level before has turned into it.
pub fn grown(kind: Kind, variant: usize, level: usize) -> Shape {
    let habit = habit(kind);
    let cell = habit.cells[variant % VARIANTS];
    let mut g = Grown {
        shape: Shape::default(),
        habit,
        cell,
        level,
    };
    let mut dice = Dice::new(kind, variant);
    if kind == Kind::Conifer {
        g.conifer(&mut dice);
    } else {
        g.broadleaf(&mut dice);
    }
    g.shape
}

/// What the shader needs to know of the shapes made here: how much the twigs that stay grow
/// before the next level, and how the wood and the ranks are stored.
pub fn defines(level: usize) -> String {
    let next = SIZE[(level + 1).min(MIDDLE)] / SIZE[level];
    format!(
        "#define LEVEL {level}\n#define GROW {next:.4}\n#define BARK_SCALE {:.3}\n#define RANK {RANK:.1}",
        1.0 / BARK
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_trees_stand_fill_their_crown_and_are_the_same_every_time() {
        for kind in Kind::ALL {
            for variant in 0..VARIANTS {
                let s = grown(kind, variant, CLOSEST);
                let tris = s.positions.len() / 3;
                assert!((600..=2900).contains(&tris), "{kind:?}: {tris} triangles");
                assert_eq!(s.morphs.len(), s.positions.len());
                assert_eq!(s.uv2s.len(), s.positions.len());
                let (mut lo, mut hi, mut side) = (f32::MAX, f32::MIN, 0.0f32);
                for p in &s.positions {
                    lo = lo.min(p[1]);
                    hi = hi.max(p[1]);
                    side = side.max((p[0] * p[0] + p[2] * p[2]).sqrt());
                }
                assert!((-0.08..=-0.03).contains(&lo), "{kind:?}: foot {lo}");
                assert!((0.95..=1.15).contains(&hi), "{kind:?}: top {hi}");
                assert!((0.85..=1.35).contains(&side), "{kind:?}: side {side}");
                assert!(s.normals.iter().all(|n| (length(*n) - 1.0).abs() < 1e-3));
                // Twigs stay in their cell of the picture.
                let cell = habit(kind).cells[variant];
                for (uv, uv2) in s.uvs.iter().zip(&s.uv2s) {
                    for k in 0..2 {
                        let t = uv2[k] * 2.0 - cell[k];
                        assert!(uv[0] < 0.0 || (0.0..=1.0).contains(&t), "{kind:?}: {uv2:?}");
                    }
                }
                assert_eq!(s, grown(kind, variant, CLOSEST));
            }
        }
    }

    /// Each level with the twigs that go shrunk away and the others grown is the next one.
    #[test]
    fn a_level_turns_into_the_next() {
        for kind in Kind::ALL {
            for level in [CLOSEST, NEAR] {
                let (now, next) = (grown(kind, 1, level), grown(kind, 1, level + 1));
                let twigs = |s: &Shape, i: &usize| s.uvs[*i][0] >= 0.0;
                let stays = |i: &usize| ((now.morphs[*i][3] / RANK) as usize) < MIDDLE - level;
                let grow = SIZE[level + 1] / SIZE[level];
                let end: Vec<[f32; 3]> = (0..now.positions.len())
                    .filter(|i| twigs(&now, i) && stays(i))
                    .map(|i| {
                        let m = now.morphs[i];
                        let c = [m[0], m[1], m[2]];
                        add(c, scale(sub(now.positions[i], c), grow))
                    })
                    .collect();
                let then: Vec<[f32; 3]> = (0..next.positions.len())
                    .filter(|i| twigs(&next, i))
                    .map(|i| next.positions[i])
                    .collect();
                assert_eq!(end.len(), then.len(), "{kind:?}");
                assert!(
                    next.positions.len() * 10 < now.positions.len() * 7,
                    "{kind:?}"
                );
                for (a, b) in end.iter().zip(&then) {
                    assert!(length(sub(*a, *b)) < 1e-4, "{kind:?}: {a:?} {b:?}");
                }
            }
        }
    }
}
