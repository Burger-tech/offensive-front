//! Static shoreline details for the terrain patch batch.
use super::*;

/// Place at the midpoint of a low, gently sloping land/sea edge, with `p.y`
/// on the sand and `inland` pointing toward the land cell center. Allow four
/// units along either side and three inland. Skip ports and river mouths;
/// sample roughly one edge in six, once at map creation. 65 triangles.
pub(super) fn outcrop(b: &mut Batch, p: Vec3, inland: Vec3, seed: i32) {
    let roll = |i| hash(seed, i);
    let land = vec3(inland.x, 0., inland.z).normalize_or(Vec3::Z);
    let along = land.cross(Vec3::Y);
    let sign = if roll(0) < 0.5 { -1. } else { 1. };
    let scale = 0.76 + 0.24 * roll(1);
    let axis = (along + land * (0.6 * roll(2) - 0.3)).normalize();
    let across = Vec3::Y.cross(axis);
    let stone = rgb(if roll(3) < 0.5 { 0x998e7d } else { 0x81878a });

    // Parallel fractures, with the smaller broken block set back into the surf.
    // Both blocks share a water stain even though their crowns differ in height.
    for (j, offset, radius, height) in [(0, -0.65, 1.86, 1.65), (1, 1.48, 1.12, 0.93)] {
        let center = p + along * (offset * sign * scale) - land * (0.52 * j as f32);
        let h = height * scale * (0.88 + 0.38 * roll(4 + j));
        let r = radius * scale;
        let corner = |i: i32| {
            let k = 10 + j * 20 + (i % 5) * 3;
            let t = std::f32::consts::TAU * (i % 5) as f32 / 5. + 0.45 * roll(k);
            let ray = (axis * t.cos() + across * (0.68 * t.sin())) * r;
            let foot = center + ray - Vec3::Y * 0.65;
            let tide = center + ray * 0.92 + Vec3::Y * (0.19 + 0.08 * roll(k + 1));
            let lip = center
                + ray * (0.52 + 0.26 * roll(k + 2))
                + Vec3::Y * h * (0.77 + 0.2 * t.cos() * sign);
            (foot, tide, lip)
        };
        let crown = center + axis * (r * 0.24 * sign) + Vec3::Y * h;
        let first = corner(0);
        let mut a = first;
        for i in 1..=5 {
            let c = if i == 5 { first } else { corner(i) };
            let tint = 0.78 + 0.2 * roll(50 + j * 5 + i);
            b.quad(a.0, c.0, c.1, a.1, shade(rgb(0x495858), tint));
            b.quad(a.1, c.1, c.2, a.2, shade(stone, tint));
            b.tri(a.2, c.2, crown, shade(stone, tint + 0.23));
            a = c;
        }
    }

    // A short graded drift of shingle, not a uniform scatter.
    for i in 0..3 {
        let k = 64 + i * 3;
        let q =
            p + along * sign * (2.45 + 0.52 * i as f32) + land * (0.46 + roll(k)) - Vec3::Y * 0.13;
        let r = 0.42 - 0.09 * i as f32;
        let rim = [
            q + axis * r,
            q + across * r * 0.68,
            q - axis * r,
            q - across * r * 0.8,
        ];
        let top = q + Vec3::Y * (0.17 + r * (0.5 + roll(k + 1) * 0.4));
        for n in 0..4 {
            b.tri(
                rim[n],
                rim[(n + 1) % 4],
                top,
                shade(stone, 0.84 + roll(k + 2) * 0.4),
            );
        }
    }

    // One wind-combed tuft on the sheltered side of the large block.
    let root = p - along * sign * (0.6 + roll(74)) + land * 1.58 - Vec3::Y * 0.21;
    for i in 0..3 {
        let q = root + along * (i as f32 - 1.) * 0.24;
        let width = along * 0.16 + land * (0.24 * roll(75 + i) - 0.12);
        let tip = q
            + land * 0.32
            + along * (0.52 * roll(78 + i) - 0.26)
            + Vec3::Y * (0.68 + 0.61 * roll(81 + i));
        b.tri(
            q - width,
            q + width,
            tip,
            shade(rgb(0xa7af58), 0.78 + 0.16 * i as f32),
        );
    }
}

// Walkway, iron railing and mullions around the lighthouse lens.
pub(super) fn gallery(b: &mut Batch, base: Vec3) {
    let floor = base + Vec3::Y * 10.;
    let iron = rgb(0x342d27);
    b.tower(floor - Vec3::Y * 0.32, 1.26, 1.87, 0.32, 12, iron);
    let radial = |k: usize| {
        let a = k as f32 * std::f32::consts::TAU / 12.;
        vec3(a.cos(), 0., a.sin())
    };
    for k in 0..12 {
        let post = floor + radial(k) * 1.79;
        let rail = post + Vec3::Y * 0.77;
        hamlet::beam(b, post, rail, 0.039, iron);
        hamlet::beam(
            b,
            rail,
            floor + radial(k + 1) * 1.79 + Vec3::Y * 0.77,
            0.04,
            iron,
        );
        if k % 2 == 0 {
            let frame = floor + radial(k) * 1.28;
            hamlet::beam(b, frame, frame + Vec3::Y * 1.64, 0.066, iron);
        }
    }
    b.tower(base + Vec3::Y * 13.1, 0.14, 0.04, 1.36, 5, iron);
}
