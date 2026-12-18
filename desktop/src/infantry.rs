//! Detailed close-range infantry. The strategic view keeps the cheap silhouette.
use super::*;

fn shaft(b: &mut Batch, a: Vec3, z: Vec3, r: f32, s: f32, c: Color) {
    let axis = (z - a).normalize_or(Vec3::Y);
    let u = axis.any_orthonormal_vector();
    let v = axis.cross(u);
    let ring = |k: usize| {
        let t = k as f32 * std::f32::consts::TAU / 7.;
        u * t.cos() + v * t.sin()
    };
    for j in 0..7 {
        let (l, h) = (ring(j), ring(j + 1));
        b.quad(a + l * r, a + h * r, z + h * s, z + l * s, c);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    pub stride: f32,
    pub lift: f32,
    pub strike: f32,
    pub braced: bool,
}
impl Pose {
    pub fn at(t: f32, phase: f32, braced: bool) -> Self {
        let cycle = t * 7. + phase;
        let strike = if braced {
            (t * 4.6 + phase).cos().max(0.).powi(4)
        } else {
            0.
        };
        Self {
            stride: if braced {
                0.77 + strike * 0.42
            } else {
                cycle.sin()
            },
            lift: if braced { 0. } else { cycle.cos() },
            strike,
            braced,
        }
    }
    pub fn spear(self, fwd: Vec3) -> Vec3 {
        let tilt = if self.braced {
            0.83 + self.strike * 0.7
        } else {
            0.14 + 0.055 * self.stride
        };
        Vec3::Y * tilt.cos() + fwd * tilt.sin()
    }
}

pub(super) fn guard(b: &mut Batch, p: Vec3, fwd: Vec3, side: Vec3, col: Color, pose: Pose) {
    let walk = pose.stride;
    let bounce = if pose.braced {
        -0.12 * pose.strike
    } else {
        walk.abs() * 0.083
    };
    let at = |x: f32, y: f32, z: f32| {
        p + side * x + Vec3::Y * (y + bounce) + fwd * (z + pose.strike * y * 0.13)
    };
    let grip = |sign: f32| {
        let reach = if sign > 0. {
            0.46 * pose.strike
        } else {
            -0.13 * pose.strike
        };
        at(sign * 0.585, 2.02, 0.36 + reach - 0.08 * walk * sign)
    };
    let steel = rgb(0x8c949a);
    let leather = rgb(0x462f26);
    let brass = rgb(0xc48c43);
    let mail = rgb(0x444951);
    for sign in [-1., 1.] {
        let foot = p
            + side * sign * 0.21
            + Vec3::Y * (0.1 + 0.19 * (pose.lift * sign).max(0.))
            + fwd * walk * sign * 0.38;
        let knee = at(sign * 0.21, 0.73, 0.16 + walk * sign * 0.19);
        shaft(b, at(sign * 0.19, 1.5, 0.), knee, 0.225, 0.155, mail);
        shaft(b, knee, foot, 0.17, 0.113, leather);
        shaft(
            b,
            foot - fwd * 0.12,
            foot + fwd * 0.315,
            0.152,
            0.1,
            leather,
        );
        b.tower(
            foot + fwd * 0.31 - Vec3::Y * 0.08,
            0.108,
            0.11,
            0.15,
            7,
            leather,
        );
        let shoulder = at(sign * 0.46, 2.34, 0.);
        let hand = grip(sign);
        let elbow = shoulder.lerp(hand, 0.49) - Vec3::Y * (0.27 - pose.strike * 0.16);
        shaft(b, shoulder, elbow, 0.19, 0.137, shade(col, 0.68));
        shaft(b, elbow, hand, 0.142, 0.09, steel);
        b.tower(shoulder - Vec3::Y * 0.12, 0.23, 0.11, 0.245, 9, steel);
        b.tower(hand - Vec3::Y * 0.1, 0.13, 0.103, 0.21, 7, leather);
    }
    // Surcoat, belt, steel gorget, bevor, visor slit and ridged helmet.
    for (y, r, top, h, color) in [
        (1.05, 0.55, 0.42, 0.6, col),
        (1.63, 0.44, 0.5, 0.66, shade(col, 0.88)),
        (1.62, 0.468, 0.46, 0.14, leather),
        (2.23, 0.5, 0.29, 0.32, steel),
        (2.48, 0.32, 0.25, 0.22, mail),
        (2.6, 0.26, 0.32, 0.32, steel),
        (2.91, 0.316, 0.316, 0.09, rgb(0x191e20)),
        (3., 0.39, 0.34, 0.086, brass),
        (3.08, 0.346, 0.27, 0.19, steel),
        (3.27, 0.27, 0.085, 0.11, steel),
    ] {
        b.tower(at(0., y, 0.), r, top, h, 10, color);
    }
    shaft(b, at(0., 3.34, 0.), at(0., 3.52, 0.), 0.091, 0.05, brass);
    b.tri(
        at(0., 3.46, 0.),
        at(0., 3.72, -0.16),
        at(0., 3.37, -0.51),
        col,
    );
    let spear = grip(1.);
    let lean = pose.spear(fwd);
    let tip = spear + lean * 2.7;
    shaft(b, spear - lean * 1.83, tip, 0.044, 0.036, leather);
    shaft(b, tip, tip + lean * 0.46, 0.103, 0.0, steel);
    // Round wooden shield with brass edging, painted quarters and a steel boss.
    let center = grip(-1.) + fwd * 0.17 - Vec3::Y * 0.08;
    let rim = |i: usize| {
        let angle = i as f32 * std::f32::consts::TAU / 20.;
        side * angle.cos() + Vec3::Y * angle.sin()
    };
    for i in 0..20 {
        let (a, d) = (rim(i), rim(i + 1));
        b.tri(
            center + fwd * 0.11,
            center + a * 0.58,
            center + d * 0.58,
            if (i / 5) % 2 == 0 { col } else { rgb(0xe2d1a7) },
        );
        b.quad(
            center + a * 0.58,
            center + d * 0.58,
            center + d * 0.65,
            center + a * 0.65,
            brass,
        );
        b.tri(
            center + fwd * 0.24,
            center + a * 0.16 + fwd * 0.11,
            center + d * 0.16 + fwd * 0.11,
            steel,
        );
        b.tri(
            center - fwd * 0.05,
            center + d * 0.65,
            center + a * 0.65,
            leather,
        );
    }
}
