//! Square-rigged warships. Stations and gun positions use scaled hull coordinates.
use super::{hamlet::beam, *};

pub(super) const SCALE: f32 = 1.5;

pub(super) fn draw(mesh: &mut Batch, q: Vec3, fwd: Vec3, colors: Color, t: f32, close: bool) {
    let side = vec3(-fwd.z, 0., fwd.x);
    let p = |x: f32, y: f32, z: f32| q + (fwd * x + Vec3::Y * y + side * z) * SCALE;
    let oak = rgb(0x623822);
    let tar = rgb(0x291914);
    let brass = rgb(0xe2aa51);
    let canvas = rgb(0xffedce);
    let deck = rgb(0xb88149);
    // Distance along the keel, half-beam and sheer. The upper works rock
    // together, but the ship stays sealed below the waterline when rolling.
    let stations = [
        (-6., 2.2, 2.8),
        (-4., 2.7, 2.3),
        (1.5, 2.8, 2.1),
        (4.8, 2.1, 2.3),
        (8., 0., 2.9),
    ];
    let rim = |i: usize, s: f32| {
        let (x, w, h) = stations[i];
        p(x, h, w * s)
    };
    let mut hull = |i: usize, s: f32, j: usize, r: f32| {
        let a = rim(i, s);
        let b = rim(j, r);
        let foot =
            |k: usize, sign: f32| p(stations[k].0 * 0.91, -0.67, stations[k].1 * 0.72 * sign);
        let (c, d) = (foot(i, s), foot(j, r));
        let mut edge = (a, b);
        for (u, paint) in [
            (0.06, brass),
            (0.2, shade(colors, 0.86)),
            (0.68, oak),
            (1., tar),
        ] {
            let next = (a.lerp(c, u), b.lerp(d, u));
            mesh.quad(edge.0, edge.1, next.1, next.0, paint);
            edge = next;
        }
        if close {
            let lift = Vec3::Y * 0.74;
            beam(mesh, a, a + lift, 0.09, tar);
            beam(mesh, a + lift, b + lift, 0.078, oak);
            beam(mesh, a + lift * 0.48, b + lift * 0.48, 0.046, brass);
        }
    };
    hull(0, 1., 0, -1.);
    for i in 0..4 {
        for sign in [-1., 1.] {
            hull(i, sign, i + 1, sign);
        }
    }
    for i in 0..4 {
        mesh.tri(rim(i, -1.), rim(i, 1.), rim(i + 1, 1.), deck);
        if i < 3 {
            mesh.tri(rim(i, -1.), rim(i + 1, 1.), rim(i + 1, -1.), deck);
        }
    }
    for s in [-1., 1.] {
        for n in 0..4 {
            let x = -4. + n as f32 * 2.6;
            let muzzle = p(x, 1.15, s * 2.95);
            if close {
                beam(mesh, p(x, 1.15, s * 1.86), muzzle, 0.23, rgb(0x26252b));
                beam(mesh, muzzle - side * s * 0.2, muzzle, 0.27, rgb(0x58412a));
            }
        }
    }
    let phase = t * 2.8 + q.x * 0.12 + q.z * 0.08;
    for (off, tall) in [(2.4, 15.), (-3., 12.5)] {
        let mast = p(off, 2.1, 0.);
        let head = p(off, 2.1 + tall, 0.);
        beam(mesh, mast, head, 0.29, tar);
        if close {
            for s in [-1., 1.] {
                beam(mesh, head, p(off - 1.4, 2.27, s * 2.68), 0.044, tar);
                beam(mesh, head, p(off, 2.27, s * 2.68), 0.044, tar);
            }
            mesh.tower(head - Vec3::Y * 4., 0.81, 1.13, 0.62, 8, oak);
        }
        for (lo, hi, wd) in [(2.5, 7.5, 4.2), (8., 12., 3.4)] {
            if hi > tall - 1.5 {
                continue;
            }
            let gust = (phase + lo * 0.3 + off).sin();
            let cloth = |u: f32, v: f32| {
                let middle = 1. - u * u;
                let billow = 4. * v * (1. - v) * (0.52 + middle * (0.76 + 0.22 * gust));
                let scallop = (1. - v) * middle * (0.54 + 0.13 * gust);
                p(
                    off + 0.25 + billow + 0.25 * u,
                    2.1 + lo + v * (hi - lo) + scallop,
                    u * wd * (1. - 0.15 * v),
                )
            };
            if close {
                beam(
                    mesh,
                    cloth(-1., 1.) - side * 0.54,
                    cloth(1., 1.) + side * 0.54,
                    0.14,
                    oak,
                );
                for s in [-1., 1.] {
                    beam(mesh, cloth(s, 0.), p(off, 2.27, s * 2.68), 0.045, tar);
                }
            }
            let mark = mesh.mark();
            let (cols, rows) = if close { (8, 6) } else { (2, 2) };
            for row in 0..rows {
                let v = row as f32 / rows as f32;
                let w = (row + 1) as f32 / rows as f32;
                for col in 0..cols {
                    let a = 2. * col as f32 / cols as f32 - 1.;
                    let b = 2. * (col + 1) as f32 / cols as f32 - 1.;
                    // A dyed cross on linen keeps the faction readable in silhouette.
                    let dyed = !close || row == 2 || row == 3 || col == 3 || col == 4;
                    mesh.quad(
                        cloth(a, v),
                        cloth(b, v),
                        cloth(b, w),
                        cloth(a, w),
                        if dyed { colors } else { canvas },
                    );
                }
            }
            mesh.canvas_since(mark, mast, side);
        }
        let flag = |u: f32| {
            head - fwd * 6. * u + side * u * (1.2 + (phase * 2. - u * 5.).sin())
                - Vec3::Y * 0.64 * u
        };
        for i in 0..4 {
            let u = i as f32 * 0.25;
            let v = u + 0.25;
            let a = flag(u);
            let b = flag(v);
            mesh.quad(
                a,
                b,
                b - Vec3::Y * 1.7 * (1. - v),
                a - Vec3::Y * 1.7 * (1. - u),
                if i == 0 { brass } else { colors },
            );
        }
    }
    if close {
        let tip = p(10.5, 3.95, 0.);
        beam(mesh, p(6., 2.4, 0.), tip, 0.16, oak);
        beam(mesh, tip, p(2.4, 16., 0.), 0.055, tar);
        beam(mesh, p(-3., 14., 0.), p(2.4, 17., 0.), 0.065, tar);
        for sign in [-1., 1.] {
            let lamp = rim(0, sign) + Vec3::Y * 1.45;
            beam(mesh, rim(0, sign), lamp, 0.11, tar);
            mesh.tower(lamp, 0.23, 0.27, 0.51, 5, luminous(0xffbf6a));
            mesh.tower(lamp + Vec3::Y * 0.51, 0.34, 0.05, 0.27, 5, brass);
        }
    }
}
