//! A broad-beamed trading cog. The caller supplies the bobbing origin and map scale.
use super::*;

pub(super) fn cog(
    mesh: &mut Batch,
    q: Vec3,
    fwd: Vec3,
    side: Vec3,
    colors: Color,
    t: f32,
    close: bool,
) {
    let p = |x: f32, y: f32, z: f32| q + fwd * x + Vec3::Y * y + side * z;
    let oak = rgb(0x623923);
    let tar = rgb(0x39251e);
    let honey = rgb(0xe1aa61);
    let linen = rgb(0xfff3d6);
    let wind = (t * 2.6 + q.x * 0.12 + q.z * 0.08).sin();

    // Longitudinal stations: distance from mast, sheer, half-beam. The waterline
    // is shorter than the deck so both stem and transom rake outwards.
    let stations = [
        (-3.9, 1.95, 1.37),
        (-2.8, 1.65, 2.02),
        (-1.4, 1.40, 2.26),
        (0.7, 1.34, 2.30),
        (2.6, 1.44, 1.91),
        (4.1, 1.69, 1.13),
        (5.5, 2.13, 0.),
    ];
    let rim = |i: usize, s: f32| {
        let (x, y, w) = stations[i];
        p(x, y, s * w)
    };
    let foot = |i: usize, s: f32| {
        let (x, _, w) = stations[i];
        p(x * 0.83, -0.9, s * w * 0.65)
    };
    let order: &[usize] = if close {
        &[0, 1, 2, 3, 4, 5, 6]
    } else {
        &[0, 3, 4, 6]
    };
    let hull = |mesh: &mut Batch, i, s, j, r| {
        let (a, b) = (rim(i, s), rim(j, r));
        let (c, d) = (foot(i, s), foot(j, r));
        if !close {
            mesh.quad(a, b, d, c, oak);
            return;
        }
        let plank = |top: Vec3, base: Vec3, k: f32| {
            let v = top - q;
            top.lerp(base, k) + (v - Vec3::Y * v.y) * (0.42 * k * (1. - k))
        };
        let mut edge = (a, b);
        for (k, paint) in [
            (0.08, honey),
            (0.24, shade(colors, 0.78)),
            (0.54, rgb(0x965630)),
            (1., tar),
        ] {
            let next = (plank(a, c, k), plank(b, d, k));
            mesh.quad(edge.0, edge.1, next.1, next.0, paint);
            edge = next;
        }
    };
    hull(mesh, 0, 1., 0, -1.);
    for pair in order.windows(2) {
        let (i, j) = (pair[0], pair[1]);
        for s in [-1., 1.] {
            hull(mesh, i, s, j, s);
        }
        let deck = if i % 2 == 0 {
            rgb(0xc98c50)
        } else {
            rgb(0xd69e60)
        };
        mesh.tri(rim(i, -1.), rim(i, 1.), rim(j, 1.), deck);
        if j != 6 {
            mesh.tri(rim(i, -1.), rim(j, 1.), rim(j, -1.), deck);
        }
    }

    mesh.tower(
        p(0., 1.25, 0.),
        0.2,
        0.10,
        9.55,
        if close { 5 } else { 3 },
        tar,
    );
    let canvas = mesh.mark();
    // The fabric and dyed band share vertices. Ease the foot into a scallop,
    // keeping the head straight along the yard and the corners under tension.
    let cloth = |u: f32, v: f32| {
        let center = 1. - u * u;
        let depth = 4. * v * (1. - v) * (0.57 + center * (0.83 + 0.12 * wind));
        p(
            0.18 + depth + 0.23 * u,
            3.72 + 6.08 * v + 0.52 * center * (1. - v),
            u * (3.05 - 0.47 * v),
        )
    };
    let rows: &[f32] = if close {
        &[0., 0.20, 0.41, 0.61, 0.82, 1.]
    } else {
        &[0., 0.41, 0.61, 1.]
    };
    let cols = if close { 6 } else { 2 };
    for row in rows.windows(2) {
        let dye = if row[0] == 0.41 { colors } else { linen };
        let mut prev = (cloth(-1., row[0]), cloth(-1., row[1]));
        for i in 1..=cols {
            let u = 2. * i as f32 / cols as f32 - 1.;
            let next = (cloth(u, row[0]), cloth(u, row[1]));
            let light = 0.94 + 0.05 * row[0] - 0.045 * (i % 2) as f32;
            mesh.quad(prev.0, next.0, next.1, prev.1, shade(dye, light));
            prev = next;
        }
    }
    mesh.canvas_since(canvas, q, side);
    let flag = p(-1.23, 10.74, 0.29 * wind);
    mesh.quad(
        p(0., 10.8, 0.),
        flag,
        flag - Vec3::Y * 0.71,
        p(0., 10., 0.),
        colors,
    );
    mesh.tri(
        flag,
        flag - Vec3::Y * 0.71,
        p(-2.72, 10.46, -0.36 * wind),
        colors,
    );

    // A small triangular headsail keeps the silhouette legible broadside.
    let head = p(0., 10.03, 0.);
    let tack = p(6.24, 2.62, 0.);
    let clew = p(2.15, 3.04, 0.34);
    let belly = p(2.82, 5.21, 0.77 + wind * 0.09);
    let jib = mesh.mark();
    mesh.tri(head, tack, belly, linen);
    mesh.tri(tack, clew, belly, rgb(0xe6cda1));
    mesh.tri(clew, head, belly, rgb(0xf1e1be));
    mesh.canvas_since(jib, q, fwd);
    if !close {
        return;
    }

    // Crossed strips give spars thickness from both the map and horizon views.
    for axis in [Vec3::Y, fwd] {
        strip(
            mesh,
            cloth(-1., 1.) - side * 0.34,
            cloth(1., 1.) + side * 0.34,
            axis * 0.095,
            oak,
        );
    }
    for axis in [Vec3::Y, side] {
        strip(mesh, p(3.4, 1.46, 0.), p(6.52, 2.73, 0.), axis * 0.105, oak);
    }
    // Stanchions, cap rails and diagonal shrouds follow the hull's sheer.
    let rise = Vec3::Y * 0.49;
    for s in [-1., 1.] {
        for i in 0..6 {
            let a = rim(i, s);
            let b = rim(i + 1, s);
            mesh.tower(a, 0.07, 0.06, 0.54, 4, tar);
            strip(mesh, a + rise, b + rise, Vec3::Y * 0.064, oak);
            strip(mesh, a + rise, b + rise, side * 0.063, honey);
            strip(mesh, a + rise * 0.46, b + rise * 0.46, Vec3::Y * 0.024, tar);
        }
        let stay = head;
        for i in 1..7 {
            let u = i as f32 * 0.1;
            strip(
                mesh,
                rim(1, s).lerp(stay, u),
                rim(2, s).lerp(stay, u),
                Vec3::Y * 0.021,
                tar,
            );
        }
        strip(mesh, head, rim(1, s), fwd * 0.043, tar);
        strip(mesh, head, rim(2, s), side * 0.045, tar);
        strip(mesh, cloth(s, 0.), rim(3, s), fwd * 0.05, oak);
        // Hooped casks stowed abaft the mast.
        let base = p(-2.21, 1.51, s * 0.89);
        mesh.tower(base, 0.52, 0.63, 0.58, 6, oak);
        mesh.tower(base + Vec3::Y * 0.58, 0.63, 0.60, 0.16, 6, tar);
        mesh.tower(base + Vec3::Y * 0.74, 0.60, 0.51, 0.48, 6, rgb(0xba7942));
    }
    strip(
        mesh,
        rim(0, -1.) + rise,
        rim(0, 1.) + rise,
        Vec3::Y * 0.075,
        oak,
    );
    mesh.tower(rim(6, 0.), 0.1, 0.08, 0.6, 5, honey);
    // A brass-capped stern light above the after rail.
    let stern = p(-3.87, 1.94, 0.);
    mesh.tower(stern, 0.09, 0.08, 1.17, 5, tar);
    mesh.tower(
        stern + Vec3::Y * 1.15,
        0.17,
        0.2,
        0.35,
        5,
        luminous(0xffbd65),
    );
    mesh.tower(stern + Vec3::Y * 1.5, 0.24, 0.05, 0.17, 5, honey);
    mesh.tower(p(0., 10.78, 0.), 0.19, 0.11, 0.26, 5, honey);
}

fn strip(mesh: &mut Batch, a: Vec3, b: Vec3, offset: Vec3, color: Color) {
    mesh.quad(a - offset, b - offset, b + offset, a + offset, color);
}
