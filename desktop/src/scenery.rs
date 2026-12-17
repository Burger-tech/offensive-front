//! Original, repeatable material maps shared by WebGL and native GL.
use super::*;

// A tileable field: low-frequency moisture, soil breakup, grain and a ridge mask.
pub(super) fn ground_texture() -> Texture2D {
    let mut pixels = Vec::with_capacity(256 * 256 * 4);
    for z in 0..256 {
        for x in 0..256 {
            let octave = |period: i32| {
                let u = x as f32 / period as f32;
                let v = z as f32 / period as f32;
                let sample = |i, j| {
                    hash(
                        (x / period + i) % (256 / period),
                        (z / period + j) % (256 / period),
                    )
                };
                let mix = |a: f32, b: f32, t: f32| a + (b - a) * t * t * (3. - 2. * t);
                mix(
                    mix(sample(0, 0), sample(1, 0), u.fract()),
                    mix(sample(0, 1), sample(1, 1), u.fract()),
                    v.fract(),
                )
            };
            let a = octave(64) * 0.55 + octave(32) * 0.28 + octave(16) * 0.17;
            let b = octave(8) * 0.5 + octave(4) * 0.3 + octave(2) * 0.2;
            let c = hash(x, z);
            pixels.extend([a, b, c, 1. - (b * 2. - 1.).abs()].map(|v| (v * 255.) as u8));
        }
    }
    let t = Texture2D::from_rgba8(256, 256, &pixels);
    t.set_filter(FilterMode::Linear);
    t
}

// Paint layers of needle sprays rather than scaling up a solid cone.
pub(super) fn evergreen() -> Texture2D {
    let mut pixels = vec![0; 256 * 256 * 4];
    let mut dab = |x: f32, y: f32, r: i32, k: f32| {
        for j in -r..=r {
            for i in -r..=r {
                let (u, v) = (x as i32 + i, y as i32 + j);
                if !(1..255).contains(&u) || !(1..255).contains(&v) || i * i + j * j > r * r {
                    continue;
                }
                let p = (v as usize * 256 + u as usize) * 4;
                let light = k * (0.74 + 0.46 * hash(u, v));
                pixels[p..p + 4].copy_from_slice(&[
                    (88. * light) as u8,
                    (123. * light) as u8,
                    (65. * light) as u8,
                    255,
                ]);
            }
        }
    };
    for y in 0..250 {
        dab(128., y as f32, if y < 120 { 3 } else { 1 }, 0.38)
    }
    for i in 0..240 {
        let h = 0.18 + 0.81 * (i as f32 / 240.);
        let length = (1. - h).powf(0.72) * 130. * (0.48 + hash(i, 12) * 0.52);
        let dx = length * (i as f32 * 2.4).cos();
        let fall = length * (hash(i, 3) * 0.24 + 0.12);
        let k = (0.48 + 0.54 * hash(i, 4)) * (0.7 + 0.48 * h);
        for j in 0..50 {
            let t = j as f32 / 50.;
            let x = 128. + dx * t;
            let y = h * 250. - fall * t + 10. * t * t * t;
            let n = (length * 0.14 + 2.) * (1. - 0.55 * t) * hash(j, i);
            for v in 0..n as i32 + 1 {
                let f = v as f32;
                dab(
                    x + f * (hash(j, i + 21) - 0.5) * 1.7,
                    y + f - 2.,
                    2,
                    k * (1. + f * 0.045),
                );
            }
        }
    }
    let t = Texture2D::from_rgba8(256, 256, &pixels);
    t.set_filter(FilterMode::Linear);
    t
}

impl Batch {
    pub(super) fn pine(&mut self, p: Vec3, h: f32, seed: f32) {
        let p = p - Vec3::Y * 0.8;
        let oak = seed > 0.67;
        let color = if oak {
            Color::new(0.79 + 0.48 * seed, 0.88 + 0.12 * seed, 0.79, 1.)
        } else {
            Color::new(
                0.74 + seed * 0.24,
                0.85 + seed * 0.13,
                0.76 + 0.19 * seed,
                1.,
            )
        };
        for i in 0..3 {
            let angle = i as f32 * std::f32::consts::PI / 3. + seed * 4.;
            let right = vec3(angle.cos(), 0., angle.sin()) * h * if oak { 0.51 } else { 0.38 };
            // Tilt each card to keep the crown visible from directly above.
            let foot = p + right.cross(Vec3::Y) * 0.52;
            let tip = p + Vec3::Y * h;
            let mark = self.mark();
            self.quad(foot - right, foot + right, tip + right, tip - right, color);
            let mut index = 0;
            for (m, mesh) in self.0.iter_mut().enumerate().skip(mark.0) {
                let start = if m == mark.0 { mark.1 } else { 0 };
                for v in &mut mesh.vertices[start..] {
                    v.uv = [
                        Vec2::ZERO,
                        Vec2::X,
                        Vec2::ONE,
                        Vec2::ZERO,
                        Vec2::ONE,
                        Vec2::Y,
                    ][index];
                    v.normal.w = if oak { 4.35 } else { 4. };
                    index += 1;
                }
            }
        }
    }

    // Rolled stone drums and slate spires use continuous radial normals and
    // unwrapped surface coordinates so masonry courses meet at the seam.
    pub(super) fn drum(&mut self, p: Vec3, r: f32, top: f32, h: f32, color: Color, kind: f32) {
        let sides = if r > 3. { 32 } else { 20 };
        let circumference = (r * std::f32::consts::TAU).round();
        let radial = |i: usize| {
            let a = i as f32 * std::f32::consts::TAU / sides as f32;
            vec3(a.cos(), 0., a.sin())
        };
        for i in 0..sides {
            let (a, b) = (radial(i), radial(i + 1));
            let up = Vec3::Y * h;
            let mark = self.mark();
            self.quad(
                p + a * r,
                p + b * r,
                p + b * top + up,
                p + a * top + up,
                color,
            );
            let mut k = 0;
            for (m, mesh) in self.0.iter_mut().enumerate().skip(mark.0) {
                let start = if m == mark.0 { mark.1 } else { 0 };
                for v in &mut mesh.vertices[start..] {
                    let end = matches!(k, 1 | 2 | 4);
                    let n = if end { b } else { a };
                    v.normal = (n * h + Vec3::Y * (r - top)).normalize().extend(kind);
                    v.uv = vec2(
                        (i + end as usize) as f32 * circumference / sides as f32,
                        v.position.y - p.y,
                    );
                    k += 1;
                }
            }
            if top > 0. {
                self.tri(p + up, p + b * top + up, p + a * top + up, color)
            }
        }
    }
    pub(super) fn keep(&mut self, p: Vec3, col: Color) {
        let stone = rgb(0xc5b69c);
        let trim = rgb(0xe4d3ad);
        self.drum(p - Vec3::Y * 2., 13., 11.6, 3., rgb(0x807668), 1.);
        self.drum(p, 10.4, 10., 5., stone, 1.);
        self.drum(p + Vec3::Y * 4.6, 10., 10.35, 0.6, trim, 1.);
        for i in 0..36 {
            let angle = i as f32 * std::f32::consts::TAU / 36.;
            let at = p + vec3(angle.cos() * 9.86, 5.15, angle.sin() * 9.86);
            self.tower(at, 0.68, 0.64, 0.95, 4, stone);
        }
        for (x, z, h, r) in [
            (-7., -5., 9., 2.7),
            (7., -5., 9., 2.7),
            (-7., 5., 8., 2.7),
            (7., 5., 8., 2.7),
            (0., -1., 15., 4.6),
            (-3., 3., 11., 2.4),
            (4., 2., 12., 2.),
        ] {
            let q = p + vec3(x, 0., z);
            self.drum(q, r + 0.18, r, h, stone, 1.);
            self.drum(q + Vec3::Y * (h - 0.96), r, r + 0.4, 0.54, trim, 1.);
            self.drum(q + Vec3::Y * (h - 0.42), r + 0.4, r + 0.4, 0.48, stone, 1.);
            self.drum(q + Vec3::Y * h, r + 0.72, r * 0.82, 0.85, rgb(0x35404f), 2.);
            let slate = Color::new(
                0.15 + 0.24 * col.r,
                0.17 + 0.24 * col.g,
                0.2 + 0.24 * col.b,
                1.,
            );
            self.drum(
                q + Vec3::Y * (h + 0.82),
                r * 0.83,
                0.09,
                r * 1.48,
                slate,
                2.,
            );
            self.tower(
                q + Vec3::Y * (h + 0.82 + r * 1.48),
                0.17,
                0.,
                0.94,
                8,
                rgb(0xefba5d),
            );
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.;
                let n = vec3(a.cos(), 0., a.sin());
                let right = n.cross(Vec3::Y);
                let sill = q + n * (r + 0.12) + Vec3::Y * (h - 3.42);
                for (w, offset, c) in [(0.39, 0., trim), (0.27, 0.035, rgb(0x262626))] {
                    let s = sill + n * offset;
                    self.quad(
                        s - right * w,
                        s + right * w,
                        s + right * w + Vec3::Y * 1.44,
                        s - right * w + Vec3::Y * 1.44,
                        c,
                    );
                    self.tri(
                        s - right * w + Vec3::Y * 1.44,
                        s + right * w + Vec3::Y * 1.44,
                        s + Vec3::Y * (1.44 + w),
                        c,
                    );
                }
                let s = sill + n * 0.06;
                self.quad(
                    s - right * 0.11,
                    s + right * 0.11,
                    s + right * 0.11 + Vec3::Y * 1.27,
                    s - right * 0.11 + Vec3::Y * 1.27,
                    luminous(0xf1b45d),
                );
            }
        }
        let gate = p + Vec3::Z * 10.45;
        for (r, c, z) in [(2.05, trim, 0.), (1.64, rgb(0x362722), 0.08)] {
            let s = gate + Vec3::Z * z;
            self.quad(
                s - Vec3::X * r,
                s + Vec3::X * r,
                s + Vec3::X * r + Vec3::Y * 2.5,
                s - Vec3::X * r + Vec3::Y * 2.5,
                c,
            );
            for i in 0..16 {
                let edge = |j: i32| {
                    let t = j as f32 * std::f32::consts::PI / 16.;
                    s + vec3(r * t.cos(), 2.5 + r * t.sin(), 0.)
                };
                self.tri(s + Vec3::Y * 2.5, edge(i), edge(i + 1), c);
            }
        }
        // Iron portcullis, paired hanging standards and gatehouse steps.
        for j in -4..=4 {
            let x = j as f32 * 0.34;
            let height = 2.5 + (1.62f32.powi(2) - x * x).sqrt();
            let start = gate + vec3(x, height, 0.12);
            self.quad(
                start - Vec3::X * 0.05,
                start + Vec3::X * 0.05,
                start + Vec3::X * 0.05 - Vec3::Y * 1.05,
                start - Vec3::X * 0.05 - Vec3::Y * 1.05,
                rgb(0x171d23),
            );
        }
        for side in [-1., 1.] {
            let q = p + vec3(side * 3.1, 4.85, 9.99);
            let edge = Vec3::X * 0.53;
            self.quad(
                q - edge,
                q + edge,
                q + edge - Vec3::Y * 2.4,
                q - edge - Vec3::Y * 2.4,
                col,
            );
            self.tri(
                q - edge - Vec3::Y * 2.4,
                q + edge - Vec3::Y * 2.4,
                q - Vec3::Y * 3.,
                col,
            );
            self.tri(
                q + vec3(-0.32, -0.5, 0.02),
                q + vec3(0.32, -0.5, 0.02),
                q + vec3(0., -1.7, 0.02),
                rgb(0xecc471),
            );
        }
        for i in 0..6 {
            let base = gate + vec3(0., 1.04 - i as f32 * 0.17, i as f32 * 0.59);
            let edge = Vec3::X * (1.92 + i as f32 * 0.1);
            let front = base + Vec3::Z * 0.6;
            self.quad(base - edge, base + edge, front + edge, front - edge, stone);
            self.quad(
                front - edge,
                front + edge,
                front + edge - Vec3::Y * 0.19,
                front - edge - Vec3::Y * 0.19,
                rgb(0x786957),
            );
        }
        self.tower(
            p + Vec3::Y * 21. - Vec3::Z,
            0.14,
            0.12,
            8.,
            8,
            rgb(0xffcf68),
        );
    }
}
