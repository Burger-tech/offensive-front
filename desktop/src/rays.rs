//! Local orthographic height field for secondary rays. RGB stores the diffuse
//! color of the highest surface. Alpha stores its height in quarter tiles.
use super::*;
const SIZE: usize = 768;
const DENSITY: f32 = 2.;
pub(super) struct Scene {
    pixels: Vec<u8>,
    // Restore only texels overwritten by moving geometry in the previous frame.
    base: Vec<u8>,
    touched: Vec<usize>,
    origin: Option<Vec2>,
    texture: Texture2D,
}
impl Scene {
    pub fn new() -> Self {
        let pixels = vec![0; SIZE * SIZE * 4];
        let texture = Texture2D::from_rgba8(SIZE as u16, SIZE as u16, &pixels);
        texture.set_filter(FilterMode::Linear);
        Self {
            base: pixels.clone(),
            touched: vec![],
            pixels,
            origin: None,
            texture,
        }
    }
    pub fn bind(&self, material: &Material) {
        material.set_texture("Scene", self.texture.clone());
    }
    pub fn invalidate(&mut self) {
        self.origin = None;
    }
    pub fn refresh(
        &mut self,
        focus: Vec3,
        land: &[(Vec3, Batch)],
        models: &[(Vec3, Batch)],
        districts: &Batch,
        dynamic: [&Batch; 2],
    ) -> Vec2 {
        let middle = vec2(focus.x, focus.z);
        let half = Vec2::splat(SIZE as f32 / (2. * DENSITY));
        let rebuild = self
            .origin
            .is_none_or(|o| (middle - o - half).abs().max_element() >= 48.);
        if rebuild {
            let origin = middle.round() - half;
            self.origin = Some(origin);
            self.pixels.fill(0);
            let inside =
                |p: Vec3, rad: f32| (vec2(p.x, p.z) - middle).abs().max_element() < half.x + rad;
            for (at, b) in land {
                if inside(*at, 151.) {
                    self.paint(origin, b, false)
                }
            }
            for (at, b) in models {
                if inside(*at, 330.) {
                    self.paint(origin, b, false)
                }
            }
            self.paint(origin, districts, false);
            self.base.copy_from_slice(&self.pixels);
            self.touched.clear();
        }
        let origin = self.origin.unwrap();
        let mut dirty = Dirty::new(SIZE, SIZE);
        for i in self.touched.drain(..) {
            self.pixels[i * 4..i * 4 + 4].copy_from_slice(&self.base[i * 4..i * 4 + 4]);
            dirty.mark(i);
        }
        for batch in dynamic {
            self.paint(origin, batch, true);
        }
        if rebuild {
            self.texture
                .update_from_bytes(SIZE as u32, SIZE as u32, &self.pixels);
        } else {
            for &i in &self.touched {
                dirty.mark(i);
            }
            dirty.upload(&self.texture, &self.pixels);
        }
        origin
    }
    fn paint(&mut self, origin: Vec2, batch: &Batch, dynamic: bool) {
        for mesh in &batch.0 {
            for tri in mesh.indices.as_chunks::<3>().0 {
                let [a, b, c] = [0, 1, 2].map(|i| &mesh.vertices[tri[i] as usize]);
                if a.normal.w > 4.5 {
                    continue;
                }
                let project = |v: &Vertex| (vec2(v.position.x, v.position.z) - origin) * DENSITY;
                let (p, q, r) = (project(a), project(b), project(c));
                let lo = p.min(q).min(r).floor().max(Vec2::ZERO);
                let hi = p.max(q).max(r).ceil().min(Vec2::splat(SIZE as f32));
                if lo.x >= hi.x || lo.y >= hi.y {
                    continue;
                }
                let (u, v) = (q - p, r - p);
                let det = u.perp_dot(v);
                if det.abs() < 0.001 {
                    continue;
                }
                for y in lo.y as usize..hi.y as usize {
                    for x in lo.x as usize..hi.x as usize {
                        let d = vec2(x as f32 + 0.5, y as f32 + 0.5) - p;
                        let (s, t) = (d.perp_dot(v) / det, u.perp_dot(d) / det);
                        if s.min(t) < -0.0001 || s + t > 1.0001 {
                            continue;
                        }
                        if a.normal.w > 3.5 {
                            let uv = a.uv * (1. - s - t) + b.uv * s + c.uv * t;
                            let radius = if a.normal.w > 4.2 {
                                (0.21 - (uv.y - 0.59).powi(2)).max(0.).sqrt()
                            } else {
                                0.45 * (1. - uv.y)
                            };
                            if (uv.x - 0.5).abs() > radius || uv.y < 0.16 {
                                continue;
                            }
                        }
                        let h = a.position.y * (1. - s - t) + b.position.y * s + c.position.y * t;
                        let h = (h * 4.).round().max(1.) as u8;
                        let px = &mut self.pixels[(y * SIZE + x) * 4..][..4];
                        if h > px[3] {
                            if dynamic && px[3] == self.base[(y * SIZE + x) * 4 + 3] {
                                self.touched.push(y * SIZE + x);
                            }
                            if a.normal.w > 3.5 {
                                px[..3].copy_from_slice(&[49, 76, 42]);
                            } else {
                                px[..3].copy_from_slice(&a.color[..3]);
                            }
                            px[3] = h;
                        }
                    }
                }
            }
        }
    }
}
