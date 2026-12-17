//! One depth-tested transparent batch for soft chimney plumes and lantern halos.
use super::*;

#[derive(Default)]
pub(super) struct Sources {
    pub chimneys: Vec<Vec3>,
    pub lamps: Vec<Vec3>,
    pub shade: Vec<(Vec3, f32)>,
}

pub(super) struct Ambience {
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
            material,
            mesh: Mesh {
                vertices: vec![],
                indices: vec![],
                texture: None,
            },
        }
    }
    fn sprite(&mut self, p: Vec3, r: Vec3, u: Vec3, c: Color, smoke: bool) {
        if self.mesh.indices.len() + 6 > 31998 {
            return;
        }
        let i = self.mesh.vertices.len() as u16;
        for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let mut v = Vertex::new2(p + r * x + u * y, vec2(x, y), c);
            v.normal.x = if smoke { 1. } else { 0. };
            v.normal.y = c.a;
            self.mesh.vertices.push(v);
        }
        self.mesh.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    pub fn draw(&mut self, src: &Sources, camera: &Camera3D, t: f32, glow: f32, fast: bool) {
        let eye = camera.position;
        if eye.distance_squared(camera.target) > 340. * 340. {
            return;
        }
        self.mesh.vertices.clear();
        self.mesh.indices.clear();
        let forward = (camera.target - eye).normalize();
        let right = forward.cross(Vec3::Y).normalize();
        let up = right.cross(forward);
        // Soft grounding for the strategic camera, including the WebGL path
        // where the ray-traced contact pass isn't available.
        let opacity = ((-forward.y - 0.19) * 2.).clamp(0., 0.82);
        for &(p, r) in &src.shade {
            if opacity == 0. || (p - eye).dot(forward) < 0. {
                continue;
            }
            self.sprite(
                p + vec3(r * 0.22, 0.12, r * 0.09),
                Vec3::X * (r * 1.32),
                Vec3::Z * r,
                Color::new(0.032, 0.069, 0.104, opacity),
                false,
            );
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
                        true,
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
                    false,
                );
                self.sprite(
                    p - forward * 0.24,
                    right * 2.55,
                    up * 2.55,
                    Color::new(1., 0.53, 0.11, strength * 0.72),
                    false,
                );
                self.sprite(
                    p - forward * 0.3,
                    right * 0.53,
                    up * 0.66,
                    Color::new(1., 0.94, 0.63, strength),
                    false,
                );
            }
        }
        if !self.mesh.indices.is_empty() {
            self.material.set_uniform("clock", t);
            gl_use_material(&self.material);
            draw_mesh(&self.mesh);
            gl_use_default_material();
        }
    }
}
