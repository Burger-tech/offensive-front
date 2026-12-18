//! Local orthographic height field for secondary rays. RGB stores the diffuse
//! color of the highest surface. Alpha stores its height in quarter tiles.
use super::*;
const SIZE: usize = 768;
const DENSITY: f32 = 2.;
// One long-range shadow texel per tile. Sweep from the sun-facing edge,
// carrying the tallest projected blocker along each parallel ray. Each tile
// is visited once, regardless of the length of a sunset shadow.
const SIDE: usize = SIZE / 2;
fn sweep(scene: &[u8], result: &mut [u8], sun: Vec3) {
    let horizontal = sun.x.abs() > sun.z.abs();
    let (major, minor) = if horizontal {
        (sun.x, sun.z)
    } else {
        (sun.z, sun.x)
    };
    let slope = -minor / major.abs().max(0.001);
    let drop = 4. * sun.y / major.abs().max(0.001);
    let mut heights = [0.0_f32; SIDE];
    let mut distances = [0_u8; SIDE];
    let mut offset = 0;
    for step in 0..SIDE {
        let line = if major > 0. { SIDE - 1 - step } else { step };
        let shift = ((step as f32 - SIDE as f32 * 0.5) * slope).round() as i32;
        // Move the frontier sideways without wrapping at the edge of the atlas.
        if step > 0 && shift != offset {
            if shift > offset {
                heights.copy_within(..SIDE - 1, 1);
                distances.copy_within(..SIDE - 1, 1);
                heights[0] = 0.;
            } else {
                heights.copy_within(1.., 0);
                distances.copy_within(1.., 0);
                heights[SIDE - 1] = 0.;
            }
        }
        offset = shift;
        for lane in 0..SIDE {
            let (x, z) = if horizontal {
                (line, lane)
            } else {
                (lane, line)
            };
            let i = (2 * z * SIZE + 2 * x) * 4 + 3;
            let top = scene[i]
                .max(scene[i + 4])
                .max(scene[i + SIZE * 4])
                .max(scene[i + SIZE * 4 + 4]);
            if top as f32 >= heights[lane] {
                heights[lane] = top as f32;
                distances[lane] = 0;
            }
            let j = (z * SIDE + x) * 4;
            result[j] = heights[lane].round() as u8;
            result[j + 1] = distances[lane];
            heights[lane] -= drop;
            distances[lane] = distances[lane].saturating_add(1);
        }
    }
}

pub(super) struct Scene {
    pixels: Vec<u8>,
    // Restore only texels overwritten by moving geometry in the previous frame.
    base: Vec<u8>,
    touched: Vec<usize>,
    previous: Vec<(usize, [u8; 4])>,
    origin: Option<Vec2>,
    texture: Texture2D,
    horizon: Texture2D,
    shadow: Vec<u8>,
    last_sun: Vec3,
}
impl Scene {
    pub fn new() -> Self {
        let pixels = vec![0; SIZE * SIZE * 4];
        let texture = Texture2D::from_rgba8(SIZE as u16, SIZE as u16, &pixels);
        texture.set_filter(FilterMode::Linear);
        let shadow = vec![0; SIDE * SIDE * 4];
        let horizon = Texture2D::from_rgba8(SIDE as u16, SIDE as u16, &shadow);
        horizon.set_filter(FilterMode::Linear);
        Self {
            shadow,
            horizon,
            last_sun: Vec3::ZERO,
            base: pixels.clone(),
            touched: vec![],
            previous: vec![],
            pixels,
            origin: None,
            texture,
        }
    }
    pub fn bind(&self, material: &Material) {
        material.set_texture("Scene", self.texture.clone());
        material.set_texture("Horizon", self.horizon.clone());
    }
    pub fn invalidate(&mut self) {
        self.origin = None;
    }
    pub fn refresh(
        &mut self,
        focus: Vec3,
        sun: Vec3,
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
        self.previous.clear();
        for i in self.touched.drain(..) {
            let px = &mut self.pixels[i * 4..i * 4 + 4];
            self.previous.push((i, px[..].try_into().unwrap()));
            px.copy_from_slice(&self.base[i * 4..i * 4 + 4]);
        }
        for batch in dynamic {
            self.paint(origin, batch, true);
        }
        // Static piers, forts and slow rotors often rasterize identically for
        // several frames. A touched texel is always higher than the base,
        // so equal counts plus unchanged old pixels also rules out new ones.
        let changed = self.previous.len() != self.touched.len()
            || self
                .previous
                .iter()
                .any(|&(i, old)| self.pixels[i * 4..i * 4 + 4] != old);
        if rebuild {
            self.texture
                .update_from_bytes(SIZE as u32, SIZE as u32, &self.pixels);
        } else if changed {
            let mut dirty = Dirty::new(SIZE, SIZE);
            for &(i, _) in &self.previous {
                dirty.mark(i);
            }
            for &i in &self.touched {
                dirty.mark(i);
            }
            dirty.upload(&self.texture, &self.pixels);
        }
        // Hold sub-texel sun motion in the coarse map. Contact rays still
        // follow the exact direction every frame, even in a static scene.
        let sun_moved = self.last_sun.distance_squared(sun) > 0.0005 * 0.0005;
        if rebuild || changed || sun_moved {
            sweep(&self.pixels, &mut self.shadow, sun);
            self.horizon
                .update_from_bytes(SIDE as u32, SIDE as u32, &self.shadow);
            self.last_sun = sun;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_tile_mast_casts_an_unbroken_shadow_away_from_the_sun() {
        let mut scene = vec![0; SIZE * SIZE * 4];
        let mut result = vec![0; SIDE * SIDE * 4];
        let center = SIDE / 2;
        scene[((2 * center + 1) * SIZE + 2 * center + 1) * 4 + 3] = 80;
        for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1)] {
            sweep(&scene, &mut result, vec3(x as f32, 0.25, z as f32));
            for step in -1..=80 {
                let col = (center as i32 - x * step) as usize;
                let row = (center as i32 - z * step) as usize;
                let j = (row * SIDE + col) * 4;
                let expected = if step < 0 { 0 } else { 80 - step };
                assert_eq!(result[j], expected as u8, "{x} {z} at {step}");
            }
        }
        scene.fill(0);
        sweep(&scene, &mut result, vec3(1., 0.25, 0.));
        assert!(result.chunks_exact(4).all(|px| px[0] == 0));
    }
}
