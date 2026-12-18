//! Civilian districts. Both levels share the same footprint, roof lines and palette.
use super::*;

/// `p` is the surface of the district plinth, not the terrain below it.
pub(super) fn building(b: &mut Batch, p: Vec3, kind: usize, close: bool) {
    match kind {
        0 => farm(b, p, close),
        1 => {
            for (offset, width, depth, eave, roof) in [
                (vec3(-1.95, 0., 0.), 1.55, 1.85, 3.2, 0xb55238),
                (vec3(1.65, 0., -1.55), 1.45, 1.4, 4.6, 0xd77546),
                (vec3(1.52, 0., 1.86), 1.24, 1.23, 2.65, 0x8e4031),
            ] {
                cottage(b, p + offset, width, depth, eave, rgb(roof), close);
            }
        }
        2 => market(b, p, close),
        _ => {}
    }
}

// Upright sheet centered on its bottom edge. The horizontal axis follows the wall.
fn panel(b: &mut Batch, base: Vec3, axis: Vec3, width: f32, height: f32, color: Color) {
    let half = axis * (width * 0.5);
    let up = Vec3::Y * height;
    b.quad(
        base - half,
        base - half + up,
        base + half + up,
        base + half,
        color,
    );
}

// Open at the bottom; also used for the timber beams and the market counters.
fn block(b: &mut Batch, base: Vec3, w: f32, h: f32, d: f32, color: Color) {
    let x = Vec3::X * (w * 0.5);
    let z = Vec3::Z * (d * 0.5);
    for s in [-1., 1.] {
        panel(b, base + z * s, Vec3::X * s, w, h, color);
        panel(b, base + x * s, -Vec3::Z * s, d, h, shade(color, 0.84));
    }
    let t = base + Vec3::Y * h;
    b.quad(
        t - x - z,
        t + x - z,
        t + x + z,
        t - x + z,
        shade(color, 1.1),
    );
}

pub(super) fn cottage(b: &mut Batch, p: Vec3, w: f32, d: f32, h: f32, roof: Color, close: bool) {
    let plaster = rgb(0xf1d6a4);
    let oak = rgb(0x613d30);
    let ridge = p + Vec3::Y * (h + w * 1.12);
    for s in [-1., 1.] {
        let front = p + Vec3::Z * (s * d);
        let side = p + Vec3::X * (s * w);
        let right = Vec3::X * s;
        panel(b, front - Vec3::Y * 0.1, right, 2. * w, h + 0.1, plaster);
        panel(
            b,
            side - Vec3::Y * 0.1,
            -Vec3::Z * s,
            2. * d,
            h + 0.1,
            shade(plaster, 0.88),
        );
        let lintel = front + Vec3::Y * h;
        b.tri(
            lintel - right * w,
            ridge + Vec3::Z * (s * d),
            lintel + right * w,
            plaster,
        );

        // Overhanging clay roof, with narrow sunlit lips along the tile courses.
        let run = Vec3::Z * (d + 0.16);
        let slope = vec3(s * (w + 0.17), -1.12 * (w + 0.17), 0.);
        let edge = ridge + slope;
        let clay = shade(roof, if s < 0. { 1.08 } else { 0.86 });
        b.quad(ridge - run, ridge + run, edge + run, edge - run, clay);
        if !close {
            // Keep the window lights legible even in the simplified village.
            panel(
                b,
                lintel + Vec3::Z * (s * 0.035) + Vec3::Y * 0.18,
                right,
                0.48,
                0.58,
                luminous(0x383536),
            );
            panel(
                b,
                side + Vec3::X * (s * 0.035) + Vec3::Y * 0.88,
                -Vec3::Z * s,
                0.75,
                0.95,
                luminous(0x31414b),
            );
            continue;
        }
        for i in 1..=6 {
            let lip = ridge + slope * (i as f32 / 6.);
            panel(b, lip, -Vec3::Z * s, run.z * 2., 0.047, shade(clay, 1.24));
        }
        panel(
            b,
            edge - Vec3::Y * 0.12,
            -Vec3::Z * s,
            run.z * 2.,
            0.12,
            oak,
        );
        let peak = ridge + run * s;
        for sign in [-1., 1.] {
            let end = peak + vec3(sign * (w + 0.17), slope.y, 0.);
            let trim = Vec3::Y * 0.13;
            b.quad(peak, end, end - trim, peak - trim, oak);
        }
        for (face, axis, half) in [(front, right, w), (side, -Vec3::Z * s, d)] {
            let out = axis.cross(Vec3::Y);
            let wall = face + out * 0.018;
            panel(b, wall, axis, half * 2., 0.28, rgb(0x887264));
            for sign in [-1., 1.] {
                panel(
                    b,
                    wall + axis * (sign * (half - 0.065)) + out * 0.012,
                    axis,
                    0.13,
                    h - 0.2,
                    oak,
                );
            }
            if h > 4. {
                panel(b, wall + Vec3::Y * 2.18, axis, half * 2., 0.14, oak);
            }
            if axis == Vec3::X {
                panel(b, wall + out * 0.02, axis, 0.84, 1.75, oak);
                panel(b, wall + out * 0.04, axis, 0.66, 1.58, rgb(0x98603c));
                block(b, face + out * 0.18, 1.06, 0.16, 0.32, rgb(0xb9a687));
            } else {
                window(b, wall + Vec3::Y * 0.75, axis, out);
            }
            if h > 4. {
                for sign in [-1., 1.] {
                    window(b, wall + Vec3::Y * 2.85 + axis * (sign * 0.63), axis, out);
                }
            }
        }
        let gable = lintel + Vec3::Z * (s * 0.024);
        // Braced timber gables, with pitched beams framing the attic light.
        for sign in [-1., 1.] {
            let foot = gable + right * sign * (w - 0.08);
            let shoulder = gable + right * sign * 0.33 + Vec3::Y * (w - 0.32);
            b.quad(
                foot,
                foot + Vec3::Y * 0.15,
                shoulder + Vec3::Y * 0.15,
                shoulder,
                oak,
            );
            panel(b, gable + right * sign * 0.32, right, 0.09, w * 0.82, oak);
        }
        panel(b, gable, right, 2. * w, 0.12, oak);
        panel(
            b,
            gable + Vec3::Y * 0.24,
            right,
            0.42,
            0.52,
            luminous(0x383536),
        );
    }
    if close {
        block(
            b,
            ridge - Vec3::Y * 0.055,
            0.18,
            0.13,
            2. * d + 0.34,
            shade(roof, 1.18),
        );
        let stack = ridge + vec3(-0.56, -0.95, -0.55);
        block(b, stack, 0.42, 1.52, 0.46, rgb(0x995441));
        block(b, stack + Vec3::Y * 1.52, 0.54, 0.15, 0.58, rgb(0x684137));
    } else {
        panel(b, p + Vec3::Z * (d + 0.025), Vec3::X, 0.84, 1.75, oak);
    }
}

fn window(b: &mut Batch, p: Vec3, axis: Vec3, out: Vec3) {
    let frame = rgb(0x77503a);
    panel(b, p, axis, 0.79, 1.06, frame);
    panel(
        b,
        p + vec3(0., 0.1, 0.) + out * 0.015,
        axis,
        0.62,
        0.86,
        luminous(0x31414b),
    );
    for sign in [-1., 1.] {
        let shutter = p + axis * sign * 0.58 + out * 0.012;
        panel(b, shutter, axis, 0.31, 1., rgb(0x4b5947));
        for h in [0.13, 0.82] {
            panel(
                b,
                shutter + out * 0.011 + Vec3::Y * h,
                axis,
                0.31,
                0.059,
                frame,
            );
        }
    }
    panel(b, p + out * 0.03, axis, 0.065, 1., frame);
    panel(b, p + Vec3::Y * 0.58 + out * 0.04, axis, 0.68, 0.065, frame);
    panel(b, p + out * 0.05, axis, 0.96, 0.1, rgb(0xc39d72));
}

pub(super) fn mill_hub(p: Vec3) -> Vec3 {
    p + vec3(-1.35, 4.78, 0.93)
}

pub(super) fn rotor(b: &mut Batch, hub: Vec3, phase: f32, close: bool) {
    let wood = rgb(0x795032);
    for i in 0..4 {
        let angle = phase + i as f32 * std::f32::consts::FRAC_PI_2;
        let v = vec3(angle.cos(), angle.sin(), 0.);
        let across = vec3(-v.y, v.x, 0.);
        let tip = hub + v * 3.66;
        let root = hub + v * 0.65;
        b.quad(
            root,
            tip,
            tip + across * 0.86,
            root + across * 0.36,
            rgb(0xfff6d8),
        );
        let a = hub + Vec3::Z * 0.02;
        b.quad(
            a - across * 0.08,
            a + across * 0.08,
            tip + across * 0.08 + Vec3::Z * 0.02,
            tip - across * 0.08 + Vec3::Z * 0.02,
            wood,
        );
        if close {
            for j in 1..=5 {
                let t = j as f32 / 5.;
                let bar = root.lerp(tip, t) + Vec3::Z * 0.04;
                let end = bar + across * (0.36 + 0.5 * t);
                b.quad(bar, end, end - v * 0.05, bar - v * 0.05, wood);
            }
        }
    }
}

fn farm(b: &mut Batch, p: Vec3, close: bool) {
    let wood = rgb(0x795032);
    let q = p + vec3(-1.35, -0.07, -1.05);
    let sides = if close { 12 } else { 6 };
    b.tower(q, 1.78, 1.32, 5., sides, rgb(0xffe6bc));
    b.tower(q + Vec3::Y * 5., 1.7, 0.09, 2., sides, rgb(0xad4832));
    let hub = mill_hub(p);
    if !close {
        rotor(b, hub, 0.64, false);
    }
    // Two separate plots leave a clear path from the mill door.
    for (corner, width, length, rows) in [
        (vec3(0.8, 0., -3.), 2.55, 5.8, 5),
        (vec3(-3.55, 0., 1.3), 1.65, 1.45, 3),
    ] {
        let start = p + corner;
        let row = Vec3::Z * length;
        let count = if close { rows } else { 1 };
        let step = Vec3::X * (width / count as f32);
        for i in 0..count {
            let a = start + step * i as f32;
            let wheat = if i % 2 == 0 {
                rgb(0xedb544)
            } else {
                rgb(0xd09231)
            };
            let crest = a + step * 0.46 + Vec3::Y * 0.32;
            for end in [a, a + step * 0.92] {
                b.quad(end, crest, crest + row, end + row, wheat);
            }
            if close {
                b.tri(a + row, crest + row, a + row + step * 0.92, wheat);
                b.tri(a + step * 0.92, crest, a, wheat);
            }
        }
    }
    if !close {
        return;
    }
    block(
        b,
        hub - Vec3::Z * 0.43 - Vec3::Y * 0.19,
        0.38,
        0.38,
        1.18,
        wood,
    );
    b.tower(q + Vec3::Y * 4.72, 1.4, 1.43, 0.28, sides, wood);
    for (height, width) in [(0.08, 0.84), (2.86, 0.48)] {
        let a = q + vec3(0., height, 1.78 - height * 0.092);
        let x = Vec3::X * width * 0.5;
        let up = vec3(0., 1., -0.092) * width * 1.9;
        b.quad(a - x, a + x, a + x + up, a - x + up, rgb(0x493326));
    }
    for x in [0.7, 1.95, 3.2] {
        block(b, p + vec3(x, -0.1, 3.02), 0.13, 0.93, 0.13, wood);
    }
    for y in [0.24, 0.58] {
        block(b, p + vec3(1.95, y, 3.12), 2.68, 0.12, 0.09, rgb(0xa87948));
    }
    for (x, z) in [(-0.48, 2.55), (-0.96, 1.65)] {
        let hay = p + vec3(x, -0.08, z);
        b.tower(hay, 0.59, 0.46, 0.84, 7, rgb(0xeac16a));
        b.tower(hay + Vec3::Y * 0.84, 0.46, 0.11, 0.36, 7, rgb(0xffdb84));
        b.tower(hay + Vec3::Y * 0.39, 0.55, 0.54, 0.08, 7, wood);
    }
}

fn market(b: &mut Batch, p: Vec3, close: bool) {
    let timber = rgb(0x75412a);
    for s in [-1., 1.] {
        for x in [-3., 3.] {
            block(
                b,
                p + vec3(x, -0.1, s * 2.),
                0.23,
                if close { 3.22 } else { 3.4 },
                0.23,
                timber,
            );
        }
        if close {
            block(b, p + vec3(0., 2.98, s * 2.), 6.68, 0.18, 0.26, timber);
        }
        for i in 0..8 {
            let peak = p + vec3(i as f32 - 4., 4.5, 0.);
            let hem = peak + vec3(0., -1.8, s * 3.);
            let cloth = if i % 2 == 0 {
                rgb(0xd73e39)
            } else {
                rgb(0xffefc0)
            };
            if close {
                let fold = peak.lerp(hem, 0.54) - Vec3::Y * 0.22;
                b.quad(peak, peak + Vec3::X, fold + Vec3::X, fold, cloth);
                b.quad(fold, fold + Vec3::X, hem + Vec3::X, hem, shade(cloth, 0.94));
                let center = hem + Vec3::X * 0.5;
                panel(b, center - Vec3::Y * 0.26, Vec3::X * s, 1., 0.26, cloth);
                b.tri(
                    hem - Vec3::Y * 0.26,
                    hem + Vec3::X - Vec3::Y * 0.26,
                    center - Vec3::Y * 0.43,
                    cloth,
                );
            } else {
                b.quad(peak, peak + Vec3::X, hem + Vec3::X, hem, cloth);
            }
        }
    }
    block(b, p + vec3(0., -0.09, 1.9), 5.72, 1.22, 1.18, rgb(0xaf6934));
    if !close {
        return;
    }
    block(b, p + vec3(0., 1.13, 1.9), 5.88, 0.12, 1.29, rgb(0xd59c55));
    for (x, fruit) in [(-1.86, 0xa53227), (0., 0x829533), (1.86, 0xf1a634)] {
        let tray = p + vec3(x, 1.25, 1.9);
        block(b, tray, 1.71, 0.27, 1.05, rgb(0x90522f));
        panel(
            b,
            tray + vec3(0., 0.12, 0.54),
            Vec3::X,
            1.68,
            0.05,
            rgb(0xd59757),
        );
        for i in -1..=1 {
            let heap = tray + vec3(i as f32 * 0.5, 0.27, 0.);
            b.tower(
                heap,
                0.36,
                0.16,
                if i == 0 { 0.49 } else { 0.32 },
                5,
                rgb(fruit),
            );
        }
    }
    for x in [-2.1, 2.1] {
        let cask = p + vec3(x, -0.08, -1.5);
        b.tower(cask, 0.59, 0.59, 1.45, 8, rgb(0x995b32));
        for y in [0.26, 1.16] {
            b.tower(cask + Vec3::Y * y, 0.62, 0.62, 0.12, 8, rgb(0x494344));
        }
    }
}
