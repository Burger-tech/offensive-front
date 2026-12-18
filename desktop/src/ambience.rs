//! One depth-tested transparent batch for smoke, lights and naval effects.
use super::*;

#[derive(Default)]
pub(super) struct Sources {
    pub chimneys: Vec<Vec3>,
    pub lamps: Vec<Vec3>,
    pub mills: Vec<Vec3>,
    pub orchard: Vec<Vec3>,
    pub shade: Vec<(Vec3, f32)>,
}

// Must match the selectors in ambience.frag.
#[derive(Clone, Copy)]
enum Sprite {
    Halo,
    Smoke,
    Ripple,
    Shot,
    Beam,
    Glint,
}

struct View {
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    sun: Vec3,
    fast: bool,
}

pub(super) struct Broadside {
    pub deck: Vec3,
    pub forward: Vec3,
    pub side: Vec3,
    pub target: Option<Vec3>,
    pub damaged: bool,
    pub seed: i32,
}

pub(super) struct Ambience {
    battles: Vec<Broadside>,
    sparks: Vec<(Vec3, f32)>,
    beacons: Vec<(Vec3, Vec3)>,
    material: Material,
    mesh: Mesh,
}
impl Ambience {
    pub fn new() -> Self {
        use miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams};
        let material = load_material(
            ShaderSource::Glsl {
                vertex: include_str!("map.vert"),
                fragment: include_str!("ambience.frag"),
            },
            MaterialParams {
                pipeline_params: PipelineParams {
                    depth_test: Comparison::LessOrEqual,
                    depth_write: false,
                    color_blend: Some(BlendState::new(
                        Equation::Add,
                        BlendFactor::Value(BlendValue::SourceAlpha),
                        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                    )),
                    ..Default::default()
                },
                uniforms: vec![UniformDesc::new("clock", UniformType::Float1)],
                ..Default::default()
            },
        )
        .unwrap();
        Self {
            battles: Vec::new(),
            sparks: Vec::new(),
            beacons: Vec::new(),
            material,
            mesh: Mesh {
                vertices: vec![],
                indices: vec![],
                texture: None,
            },
        }
    }
    fn sprite(&mut self, p: Vec3, r: Vec3, u: Vec3, c: Color, sprite: Sprite) {
        if self.mesh.indices.len() + 6 > 31998 {
            return;
        }
        let i = self.mesh.vertices.len() as u16;
        for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let mut v = Vertex::new2(p + r * x + u * y, vec2(x, y), c);
            v.normal.x = sprite as u8 as f32;
            v.normal.y = c.a;
            self.mesh.vertices.push(v);
        }
        self.mesh.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    // Project a short soft hull footprint when the ray atlas isn't available.
    // Depth testing clips it to the water and keeps it below the foam.
    pub fn hull_shadow(&mut self, p: Vec3, fwd: Vec3, size: f32, sun: Vec3) {
        let away = -sun.with_y(0.) / sun.y.max(0.35);
        let side = vec3(-fwd.z, 0., fwd.x);
        let center = p.with_y(0.025);
        self.sprite(
            center,
            fwd * size * 9.,
            side * size * 4.9,
            Color::new(0.012, 0.033, 0.058, 0.92),
            Sprite::Halo,
        );
        self.sprite(
            center + away * size * 2.,
            fwd * size * 8.,
            side * size * 5.8,
            Color::new(0.024, 0.053, 0.089, 0.58),
            Sprite::Halo,
        );
    }
    pub fn begin(&mut self) {
        self.mesh.vertices.clear();
        self.mesh.indices.clear();
        self.battles.clear();
        self.sparks.clear();
        self.beacons.clear();
    }
    pub fn beacon(&mut self, lamp: Vec3, direction: Vec3) {
        self.beacons.push((lamp, direction));
    }
    fn beacon_fx(&mut self, view: &View, glow: f32) {
        for i in 0..self.beacons.len() {
            let (lamp, dir) = self.beacons[i];
            let toward = (view.eye - lamp).normalize_or(Vec3::X);
            let flare = dir.dot(toward).max(0.).powi(22);
            let reach = dir * 48. - Vec3::Y * 9.;
            let across = reach.cross(toward).normalize_or(view.right);
            let amount = (0.09 + 0.91 * glow) * (1. - view.eye.distance(lamp) / 640.).max(0.);
            // The fragment shader tapers this ribbon to the lens at its root.
            self.sprite(
                lamp + reach * 0.5,
                reach * 0.5,
                across * 5.8,
                Color::new(1., 0.84, 0.49, amount * 0.46),
                Sprite::Beam,
            );
            let center = lamp + toward * 1.83;
            let r = 5.5 + flare * 6.;
            self.sprite(
                center,
                view.right * r,
                view.up * r,
                Color::new(1., 0.72, 0.28, amount * (0.6 + 0.4 * flare)),
                Sprite::Halo,
            );
            self.sprite(
                center,
                view.right * 1.96,
                view.up * 1.96,
                Color::new(1., 0.97, 0.8, amount),
                Sprite::Shot,
            );
        }
    }
    pub fn battle(&mut self, ship: Broadside) {
        self.battles.push(ship);
    }

    pub fn clash(&mut self, at: Vec3, age: f32) {
        self.sparks.push((at, age));
    }
    fn steel_fx(&mut self, view: &View) {
        for i in 0..self.sparks.len() {
            let (p, u) = self.sparks[i];
            let intensity = (1. - u).powi(2);
            self.sprite(
                p,
                view.right * 3.2,
                view.up * 3.2,
                Color::new(1., 0.64, 0.21, intensity),
                Sprite::Halo,
            );
            self.sprite(
                p,
                view.right * 1.9,
                view.up * 0.31,
                Color::new(1., 0.98, 0.76, intensity),
                Sprite::Shot,
            );
            if view.fast {
                continue;
            }
            for j in 0..5 {
                let angle = j as f32 * 2.4;
                let dir = view.right * angle.cos() + view.up * angle.sin();
                let spark = p + dir * (u * 2.7) + Vec3::Y * (u * (1. - 2. * u));
                self.sprite(
                    spark,
                    dir * 0.54,
                    (view.right * angle.sin() - view.up * angle.cos()) * 0.105,
                    Color::new(1., 0.91 - 0.49 * u, 0.36, 1. - u),
                    Sprite::Shot,
                );
            }
        }
    }

    // The line from the viewer to the virtual source below the water
    // determines the glint center. Shallow angles stretch it toward the eye.
    fn water_glint(&mut self, eye: Vec3, light: Vec3, intensity: f32) {
        if light.y <= 0. || eye.y <= 0. {
            return;
        }
        let center = light.lerp(eye, light.y / (eye.y + light.y)).with_y(0.04);
        let toward = (eye - light).with_y(0.);
        let stretch = (toward.length() / (eye.y + light.y)).min(5.);
        let along = toward.normalize_or(Vec3::X);
        self.sprite(
            center,
            along.cross(Vec3::Y) * 2.8,
            along * (2.8 + 2.1 * stretch),
            Color::new(1., 0.55, 0.13, intensity),
            Sprite::Glint,
        );
    }

    fn naval_fx(&mut self, view: &View, t: f32) {
        let View {
            right,
            up,
            eye,
            fast,
            ..
        } = *view;
        // Stagger the guns along the deck. The same phase drives the flash,
        // projectile and spray, without advancing the simulation or its RNG.
        for i in 0..self.battles.len() {
            let Broadside {
                deck,
                forward,
                side,
                target,
                damaged,
                seed,
            } = self.battles[i];
            let detailed = !fast && eye.distance_squared(deck) < 330. * 330.;
            let time = t * 0.94 + hash(seed, 43);
            if damaged {
                let count = if detailed { 10 } else { 4 };
                for j in 0..count {
                    let age = (time * 0.54 + j as f32 / count as f32).fract();
                    let p = deck
                        + vec3(6. * age * age, 1.6 + 14. * age, -2. * age)
                        + forward * (1.4 * (age * 8. + t).sin());
                    let size = 1.4 + 3.5 * age;
                    self.sprite(
                        p,
                        right * size,
                        up * size * 1.3,
                        Color::new(0.15, 0.13, 0.12, 0.83 * (1. - age)),
                        Sprite::Smoke,
                    );
                }
            }
            let Some(target) = target else { continue };
            let out = if side.dot(target - deck) >= 0. {
                side
            } else {
                -side
            };
            for j in 0..4 {
                let age = (time - j as f32 * 0.056).rem_euclid(1.);
                let muzzle = deck + forward * (j as f32 * 2.6 - 4.) + out * 2.95;
                if age < 0.75 {
                    let smoke = muzzle + out * (age * 6.) + Vec3::Y * age * 4.;
                    let size = 1.25 + age * 4.;
                    self.sprite(
                        smoke,
                        right * size,
                        up * size,
                        Color::new(0.82, 0.81, 0.76, 0.79 * (1. - age / 0.75)),
                        Sprite::Smoke,
                    );
                }
                if age < 0.145 {
                    let intensity = 1. - age / 0.145;
                    let p = muzzle + out * (0.4 + age * 9.);
                    let size = 2. + 4. * intensity;
                    if detailed {
                        self.water_glint(eye, p, intensity * 0.85);
                        self.sprite(
                            p.with_y(0.04),
                            Vec3::X * size,
                            Vec3::Z * size,
                            Color::new(1., 0.36, 0.045, intensity * 0.49),
                            Sprite::Halo,
                        );
                    }
                    self.sprite(
                        p,
                        right * size,
                        up * size,
                        Color::new(1., 0.39, 0.045, intensity),
                        Sprite::Halo,
                    );
                    self.sprite(
                        p,
                        right * size * 0.47,
                        up * size * 0.47,
                        Color::new(1., 0.95, 0.69, intensity),
                        Sprite::Halo,
                    );
                }
                let hit =
                    target + vec3(hash(seed, j) * 10. - 5., 0.2, hash(seed, j + 7) * 10. - 5.);
                if age < 0.36 {
                    if detailed {
                        let u = age / 0.36;
                        let ball = muzzle.lerp(hit, u) + Vec3::Y * (18. * u * (1. - u));
                        let speed = hit - muzzle + Vec3::Y * (18. * (1. - 2. * u));
                        let dir = speed.normalize_or(right);
                        self.sprite(
                            ball - dir * 0.57,
                            dir * 0.95,
                            up * 0.23,
                            Color::new(0.26, 0.21, 0.17, 0.35),
                            Sprite::Halo,
                        );
                        self.sprite(ball, right * 0.42, up * 0.42, rgb(0x211815), Sprite::Shot);
                    }
                } else if age < 0.86 {
                    let u = (age - 0.36) * 2.;
                    let radius = 0.65 + 5. * u;
                    self.ring(hit, radius, 0.8 * (1. - u));
                    for k in 0..if detailed { 7 } else { 1 } {
                        let angle = k as f32 * 2.4;
                        let height = 7. - 0.63 * k as f32;
                        let drift = vec3(angle.cos(), 0., angle.sin()) * u * k as f32;
                        let p = hit + drift + Vec3::Y * (height * 4. * u * (1. - u));
                        let width = if k == 0 { 1.6 } else { 0.54 };
                        self.sprite(
                            p,
                            right * width,
                            up * width * 1.9,
                            Color::new(0.87, 0.96, 1., 1. - u),
                            Sprite::Smoke,
                        );
                    }
                }
            }
        }
    }

    fn ring(&mut self, p: Vec3, radius: f32, opacity: f32) {
        self.sprite(
            p,
            Vec3::X * radius,
            Vec3::Z * radius,
            Color::new(0.76, 0.94, 1., opacity),
            Sprite::Ripple,
        );
    }

    pub fn draw(
        &mut self,
        src: &Sources,
        camera: &Camera3D,
        t: f32,
        glow: f32,
        sun: Vec3,
        fast: bool,
    ) {
        let eye = camera.position;
        let local = eye.distance_squared(camera.target) <= 340. * 340.;
        if !local
            && self.mesh.indices.is_empty()
            && self.battles.is_empty()
            && self.sparks.is_empty()
            && self.beacons.is_empty()
        {
            return;
        }
        let forward = (camera.target - eye).normalize();
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
        let up = right.cross(forward);
        let view = View {
            eye,
            forward,
            right,
            up,
            sun,
            fast,
        };
        if local {
            self.village(src, &view, t, glow);
        }
        self.naval_fx(&view, t);
        self.steel_fx(&view);
        self.beacon_fx(&view, glow);
        if !self.mesh.indices.is_empty() {
            self.material.set_uniform("clock", t);
            gl_use_material(&self.material);
            draw_mesh(&self.mesh);
            gl_use_default_material();
        }
    }
    fn village(&mut self, src: &Sources, view: &View, t: f32, glow: f32) {
        let View {
            eye,
            forward,
            right,
            up,
            sun,
            fast,
        } = *view;
        // Approximate canopy shadows with stretched soft footprints. Their
        // roots stay planted as the sun swings around the settlement.
        let opacity = ((-forward.y - 0.19) * 2.).clamp(0., 0.78);
        let away = vec3(-sun.x, 0., -sun.z).normalize_or(Vec3::X);
        let across = away.cross(Vec3::Y);
        let stretch = (0.52 * sun.xz().length() / sun.y.max(0.15)).min(2.1);
        for &(p, r) in &src.shade {
            if (p - eye).dot(forward) < 0. {
                continue;
            }
            if opacity > 0. {
                self.sprite(
                    p + away * r * stretch * 0.72 + Vec3::Y * 0.12,
                    across * r,
                    away * r * (1. + stretch),
                    Color::new(0.032, 0.069, 0.104, opacity),
                    Sprite::Halo,
                );
            }
        }
        // Fireflies hover among the smaller orchard trees at dusk.
        if !fast && glow > 0. {
            for &p in &src.orchard {
                let fade = (1. - eye.distance(p) / 115.).max(0.);
                if fade == 0. {
                    continue;
                }
                let phase = hash(p.x as i32, p.z as i32) * 31.;
                let pulse = (t * 1.83 + phase).sin().max(0.).powi(3) * glow * fade;
                if pulse < 0.035 {
                    continue;
                }
                let a = phase + t * 0.68;
                let insect = p + vec3(a.cos() * 3.6, 1.7 + (a * 2.4).sin(), (a * 1.24).sin() * 3.9);
                self.sprite(
                    insect,
                    right * 0.87,
                    up * 0.87,
                    Color::new(0.78, 1., 0.26, pulse),
                    Sprite::Halo,
                );
                self.sprite(
                    insect,
                    right * 0.16,
                    up * 0.16,
                    Color::new(1., 1., 0.65, pulse.sqrt()),
                    Sprite::Shot,
                );
            }
        }
        if !fast {
            for (j, &p) in src.chimneys.iter().enumerate() {
                let fade = (1. - eye.distance(p) / 265.).clamp(0., 1.);
                if fade == 0. {
                    continue;
                }
                for i in 0..8 {
                    let age = (i as f32 / 8. + t * 0.137 + hash(j as i32, 13)).fract();
                    let wind = (t * 0.81 + age * 5. + p.x).sin();
                    let q = p + vec3(5.3 * age * age + wind * age * 0.69, age * 9., -age * 1.76);
                    let size = 0.41 + age * 2.54;
                    let opacity = 0.32 * (1. - age) * fade;
                    self.sprite(
                        q,
                        right * size,
                        up * size * 1.43,
                        Color::new(0.74, 0.72, 0.69, opacity),
                        Sprite::Smoke,
                    );
                }
            }
        }
        if glow > 0. {
            for &p in &src.lamps {
                let strength =
                    glow * (0.9 + 0.065 * (t * 7. + p.x).sin() + 0.035 * (t * 12. + p.z).cos());
                self.sprite(
                    p - Vec3::Y * 2.51,
                    Vec3::X * 4.2,
                    Vec3::Z * 4.2,
                    Color::new(1., 0.55, 0.12, strength * 0.64),
                    Sprite::Halo,
                );
                self.sprite(
                    p - forward * 0.24,
                    right * 2.55,
                    up * 2.55,
                    Color::new(1., 0.53, 0.11, strength * 0.72),
                    Sprite::Halo,
                );
                self.sprite(
                    p - forward * 0.3,
                    right * 0.53,
                    up * 0.66,
                    Color::new(1., 0.94, 0.63, strength),
                    Sprite::Halo,
                );
            }
        }
    }
}
