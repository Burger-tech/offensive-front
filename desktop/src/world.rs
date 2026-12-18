use crate::game::{
    along, atlas, cell, center, hash, noise, rivers, upland, Game, CELLS, CH, CW, H, SAIL, SCALE,
    TILES, W, WARSHIP_HP, WARSHIP_SPEED,
};
use macroquad::prelude::*;
#[path = "ambience.rs"]
mod ambience;
#[path = "coast_art.rs"]
mod coast_art;
#[path = "hamlet.rs"]
mod hamlet;
#[path = "infantry.rs"]
mod infantry;
#[path = "merchant_art.rs"]
mod merchant_art;
#[cfg(not(target_arch = "wasm32"))]
#[path = "rays.rs"]
mod rays;
#[path = "scenery.rs"]
mod scenery;
#[path = "village_art.rs"]
mod village_art;
#[path = "warship_art.rs"]
mod warship_art;
pub const NAMES: [&str; 15] = [
    "Wilds", "Aurelia", "Veyra", "Eldwyn", "Solara", "Dravik", "Kaelor", "Rimehold", "Orinth",
    "Sable", "Briar", "Thorne", "Caelum", "Ember", "Aster",
];
pub fn rgb(c: u32) -> Color {
    Color::from_rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}
pub fn team(i: usize) -> Color {
    // Fixed realm identity; optimize separation under red/green or blue/yellow loss.
    let palette = match crate::access::current().palette {
        1 => [
            0x9da787, 0x5d58fb, 0xff6334, 0x05b0c4, 0xde0107, 0x728efe, 0xaf506e, 0x4f94d0,
            0x5d771a, 0xc701b9, 0x13ae70, 0x0571c9, 0xd27ea3, 0x779e33, 0xd24a9c,
        ],
        2 => [
            0x9da787, 0x335ff7, 0xff6334, 0x903afc, 0xc68106, 0x06a9f3, 0xc6420b, 0xec2ffd,
            0x8d6814, 0xc309d2, 0x4b7c0d, 0xa368b9, 0x779e33, 0xc275f4, 0x1a9f95,
        ],
        _ => [
            0x9da787, 0x3299ed, 0xee5145, 0x1fce85, 0xffbc2c, 0xb45aff, 0xff8744, 0x19cede,
            0xef6098, 0x7378ff, 0x95dc2a, 0xd69558, 0x00add6, 0xd74320, 0xb77cca,
        ],
    };
    rgb(palette[i])
}
// Opaque model batches use the alpha byte to mark light-emitting surfaces.
fn luminous(hex: u32) -> Color {
    Color { a: 0., ..rgb(hex) }
}
fn shade(c: Color, k: f32) -> Color {
    Color::new((c.r * k).min(1.), (c.g * k).min(1.), (c.b * k).min(1.), c.a)
}
pub fn coord(i: usize) -> Vec3 {
    vec3((i % W) as f32, 0., (i / W) as f32)
}
pub fn tile(p: Vec3) -> usize {
    p.x.clamp(0., (W - 1) as f32) as usize + W * p.z.clamp(0., (H - 1) as f32) as usize
}
fn coast() -> Vec<f32> {
    let terrain = atlas();
    let mut d = vec![60f32; CELLS];
    for i in CW..CELLS - CW {
        if [i - CW, i + CW, i - 1, i + 1]
            .iter()
            .any(|&n| (terrain.base[i] == 255) != (terrain.base[n] == 255))
        {
            d[i] = 0.
        }
    }
    for i in (CW + 1)..d.len() {
        d[i] = d[i]
            .min(d[i - 1] + 1.)
            .min(d[i - CW] + 1.)
            .min(d[i - (CW + 1)] + 1.41)
    }
    for i in (0..d.len() - (CW + 1)).rev() {
        d[i] = d[i]
            .min(d[i + 1] + 1.)
            .min(d[i + CW] + 1.)
            .min(d[i + (CW + 1)] + 1.41);
    }
    for i in 0..d.len() {
        if terrain.base[i] == 255 {
            d[i] = -d[i]
        }
    }
    d
}
/// Tiles from the nearest river channel, up to 30.
fn channel_distance(strength: &[u8]) -> Vec<f32> {
    let mut d: Vec<f32> = strength
        .iter()
        .map(|&s| if s >= 110 { 0. } else { 30. })
        .collect();
    for i in (CW + 1)..d.len() {
        d[i] = d[i]
            .min(d[i - 1] + 1.)
            .min(d[i - CW] + 1.)
            .min(d[i - (CW + 1)] + 1.41)
            .min(d[i - (CW - 1)] + 1.41)
    }
    for i in (0..d.len() - (CW + 1)).rev() {
        d[i] = d[i]
            .min(d[i + 1] + 1.)
            .min(d[i + CW] + 1.)
            .min(d[i + (CW + 1)] + 1.41)
            .min(d[i + (CW - 1)] + 1.41)
    }
    d
}
fn elevation(x: f32, z: f32, d: f32) -> f32 {
    if d < 0. {
        return 0.;
    }
    let m = upland(x / 10., z / 10.);
    // A ridged spine rather than a single smooth mound at every summit.
    let spine = 1. - (noise(x + noise(x, z, 55.) * 25., z, 39.) * 2. - 1.).abs();
    let peak = (m * m * 305.) * (0.4 + spine * spine * 0.83 + noise(x, z, 13.) * 0.36);
    let flat = atlas()
        .capitals
        .iter()
        .map(|&i| coord(i).distance_squared(vec3(x, 0., z)))
        .fold(9999., f32::min);
    0.35 + (d / 14.).min(1.)
        * (2.8
            + (noise(x, z, 32.) * 5. + noise(x, z, 10.) * 2. + peak)
                * ((flat.sqrt() - 38.) / 17.).clamp(0., 1.))
}
// Sample the same long swells as map.frag. A rigid tilt keeps sails, yards
// and cannons on their mountings; the foam remains level at the waterline.
fn ship_pose(x: f32, z: f32, time: f32) -> (Vec3, Quat) {
    let p = vec2(x, z);
    let a = vec2(0.084, 0.063);
    let b = vec2(-0.1178, 0.1482);
    let (ha, da) = (p.dot(a) + time * 1.25).sin_cos();
    let (hb, db) = (p.dot(b) + time * 1.7).sin_cos();
    let height = 0.45 + 0.19 * ha + 0.12 * hb;
    let slope = a * (0.38 * da) + b * (0.23 * db);
    let normal = vec3(-slope.x, 1., -slope.y).normalize();
    (vec3(x, height, z), Quat::from_rotation_arc(Vec3::Y, normal))
}

struct Batch(Vec<Mesh>);
impl Batch {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: Color) {
        if self.0.last().is_none_or(|m| m.vertices.len() > 29990) {
            self.0.push(Mesh {
                vertices: vec![],
                indices: vec![],
                texture: None,
            })
        }
        let m = self.0.last_mut().unwrap();
        let mut normal = (c - a).cross(b - a).normalize_or(Vec3::Y);
        if normal.y < 0. {
            normal = -normal
        }
        for p in [a, b, c] {
            m.indices.push(m.vertices.len() as u16);
            let mut v = Vertex::new2(p, vec2(p.x / W as f32, p.z / H as f32), col);
            v.normal = normal.extend(if col.a == 0. { -1. } else { 0. });
            m.vertices.push(v);
        }
    }
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: Color) {
        self.tri(a, b, c, col);
        self.tri(a, c, d, col)
    }
    // Keep canvas seams anchored to the moving ship, not world coordinates.
    fn canvas_since(&mut self, mark: (usize, usize), mast: Vec3, axis: Vec3) {
        for (k, mesh) in self.0.iter_mut().enumerate().skip(mark.0) {
            let from = if k == mark.0 { mark.1 } else { 0 };
            for v in &mut mesh.vertices[from..] {
                let d = v.position - mast;
                v.uv = vec2(d.dot(axis), d.y);
                v.normal.w = -4.;
            }
        }
    }
    // A waterline decal in hull coordinates. Keep foam out of the ray atlas:
    // it should neither cast a shadow nor occlude a reflection.
    fn wake(&mut self, center: Vec3, forward: Vec3, scale: f32) {
        let side = vec3(-forward.z, 0., forward.x);
        let at = |x: f32, z: f32| vec3(center.x, 0.08, center.z) + (side * x + forward * z) * scale;
        let mark = self.mark();
        self.quad(
            at(-2., 8.),
            at(2., 8.),
            at(15., -28.),
            at(-15., -28.),
            WHITE,
        );
        for (k, mesh) in self.0.iter_mut().enumerate().skip(mark.0) {
            let start = if k == mark.0 { mark.1 } else { 0 };
            for v in &mut mesh.vertices[start..] {
                let delta = (v.position - center) / scale;
                v.uv = vec2(delta.dot(side), 8. - delta.dot(forward));
                v.normal.w = -3.;
            }
        }
    }
    /// Where the next triangle will go, so a model built after it can be rescaled.
    fn mark(&self) -> (usize, usize) {
        (
            self.0.len().saturating_sub(1),
            self.0.last().map_or(0, |m| m.vertices.len()),
        )
    }
    fn rotate_since(&mut self, start: (usize, usize), p: Vec3, rotation: Quat) {
        for (k, m) in self.0.iter_mut().enumerate().skip(start.0) {
            for v in &mut m.vertices[if k == start.0 { start.1 } else { 0 }..] {
                v.position = p + rotation * (v.position - p);
                v.normal = (rotation * v.normal.truncate()).extend(v.normal.w);
            }
        }
    }
    fn scale_since(&mut self, mark: (usize, usize), pivot: Vec3, s: f32) {
        for (k, m) in self.0.iter_mut().enumerate().skip(mark.0) {
            let from = if k == mark.0 { mark.1 } else { 0 };
            for v in &mut m.vertices[from..] {
                v.position = pivot + (v.position - pivot) * s
            }
        }
    }
    fn tower(&mut self, p: Vec3, r: f32, top: f32, h: f32, n: usize, col: Color) {
        let point = |i: usize| {
            let t = std::f32::consts::TAU * (i as f32 + 0.5) / n as f32;
            vec3(t.cos(), 0., t.sin())
        };
        for i in 0..n {
            let a = point(i);
            let b = point(i + 1);
            let k = 0.67
                + 0.41 * ((a + b) * 0.5).dot(vec3(-0.84, 0., 0.54)).max(0.)
                + if top == 0. { 0.09 } else { 0. };
            self.quad(
                p + a * r,
                p + b * r,
                p + b * top + Vec3::Y * h,
                p + a * top + Vec3::Y * h,
                shade(col, k),
            );
            if top > 0. {
                self.tri(
                    p + Vec3::Y * h,
                    p + b * top + Vec3::Y * h,
                    p + a * top + Vec3::Y * h,
                    col,
                )
            }
        }
    }
}
pub const HW: usize = CW / 2;
pub const HH: usize = CH / 2;
/// Where a realm's name sits and how large its territory is.
#[derive(Clone, Copy, Default)]
pub struct Label {
    pub at: Vec3,
    pub radius: f32,
}
#[derive(Clone, Default)]
pub struct Heights(pub Vec<f32>);
impl std::ops::Index<usize> for Heights {
    type Output = f32;
    fn index(&self, i: usize) -> &f32 {
        &self.0[cell(i)]
    }
}
const DETAIL: usize = 768;
// Upload only the 64x64 blocks touched by a frontier, never one GL call per tile.
struct Dirty {
    width: usize,
    blocks: Vec<bool>,
}
impl Dirty {
    fn new(w: usize, h: usize) -> Self {
        Self {
            width: w,
            blocks: vec![false; w.div_ceil(64) * h.div_ceil(64)],
        }
    }
    fn mark(&mut self, i: usize) {
        self.blocks[(i / self.width / 64) * self.width.div_ceil(64) + (i % self.width) / 64] = true;
    }
    fn upload(&self, tex: &Texture2D, bytes: &[u8]) {
        let columns = self.width.div_ceil(64);
        let height = bytes.len() / 4 / self.width;
        let mut patch = Image {
            bytes: vec![],
            width: 0,
            height: 0,
        };
        for (i, &changed) in self.blocks.iter().enumerate() {
            if !changed {
                continue;
            }
            let (x, y) = (i % columns * 64, i / columns * 64);
            let (w, h) = ((self.width - x).min(64), (height - y).min(64));
            patch.bytes.clear();
            patch.width = w as u16;
            patch.height = h as u16;
            for row in y..y + h {
                let off = (row * self.width + x) * 4;
                patch.bytes.extend_from_slice(&bytes[off..off + w * 4]);
            }
            tex.update_part(&patch, x as i32, y as i32, w as i32, h as i32);
        }
    }
}
pub struct World {
    pub fast: bool,
    pub trace: bool,
    pub photo: bool,
    pub grid: bool,
    _shore: Texture2D,
    #[cfg(not(target_arch = "wasm32"))]
    scene: rays::Scene,
    _grain: Texture2D,
    _scans: Texture2D,
    sky: Material,
    panorama: Texture2D,
    pub lighting: usize,
    _pine: Texture2D,
    _oak: Texture2D,
    ambience: ambience::Ambience,
    sources: ambience::Sources,
    origin: Option<(usize, usize)>,
    roads: Vec<Vec<usize>>,
    hot: Vec<usize>,
    label_time: f64,
    label_dirty: bool,
    detail: Texture2D,
    local: Vec<u8>,
    patches: Vec<(Vec3, Batch)>,
    pub labels: Vec<Option<Label>>,
    heat: Vec<f32>,
    heat_bytes: Vec<u8>,
    heat_tex: Texture2D,
    _shadow_tex: Texture2D,
    props: Material,
    districts: Batch,
    meadow: Option<(IVec2, Batch)>,
    close_districts: u16,
    low_detail: bool,
    counts: Vec<[i64; 4]>,
    land: Batch,
    models: Vec<(Vec3, Batch)>,
    palette: Option<usize>,
    pub(super) outcrops: Vec<(Vec3, Vec3, i32)>,
    pub heights: Heights,
    tex: Texture2D,
    pixels: Vec<u8>,
    material: Material,
}
impl World {
    pub fn new() -> Self {
        let terrain = atlas();
        let d = coast();
        let river = rivers();
        let valley = channel_distance(&river.strength);
        let heights: Vec<_> = d
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let p = coord(center(i));
                let h = elevation(p.x, p.z, v);
                // Rivers settle into valleys that open out from the channel.
                let k = (valley[i] / 15.).clamp(0., 1.);
                if h > 0.55 {
                    0.55 + (h - 0.55) * k * k * (3. - 2. * k)
                } else {
                    h
                }
            })
            .collect();
        let heights = Heights(heights.into_iter().map(|v| v.min(52.)).collect());
        let mut shadows = vec![0f32; CELLS];
        let mut shadow = |p: Vec3, r: f32, h: f32| {
            for j in 0..=4 {
                let c = p + vec3(0.78, 0., -0.33) * h * j as f32 * 0.25;
                let radius = (r * (1. - 0.11 * j as f32)).max(1.);
                let n = radius.ceil() as i32 + 1;
                for y in -n..=n {
                    for x in -n..=n {
                        let dark =
                            (1.15 - ((x * x + y * y) as f32).sqrt() / radius).clamp(0., 0.76);
                        let i = cell(tile(c + vec3(x as f32, 0., y as f32)));
                        shadows[i] = shadows[i].max(dark)
                    }
                }
            }
        };
        let mut land = Batch(vec![]);
        let mut models: Vec<_> = (0..(W / 600) * (H / 600))
            .map(|i| {
                (
                    vec3(
                        (i % (W / 600) * 600 + 300) as f32,
                        0.,
                        (i / (W / 600) * 600 + 300) as f32,
                    ),
                    Batch(vec![]),
                )
            })
            .collect();
        let sector = |i: usize| i / W / 600 * (W / 600) + i % W / 600;
        // Keep terrain in independently culled 300-tile patches. Shared
        // corner heights avoid cracks between adjacent patches.
        let point = |x: usize, z: usize| {
            let c = x.clamp(1, CW - 1) + z.clamp(1, CH - 1) * CW;
            let h = [c, c - 1, c - CW, c - CW - 1]
                .iter()
                .map(|&j| heights.0[j])
                .sum::<f32>()
                * 0.25;
            vec3((x * SCALE) as f32, h.max(0.16), (z * SCALE) as f32)
        };
        // Each patch shares vertices. Sample the same central differences on
        // both sides of a boundary to avoid lighting seams between sectors.
        let mut patches = Vec::new();
        let mut outcrops = Vec::new();
        for oz in (0..CH).step_by(30) {
            for ox in (0..CW).step_by(30) {
                let mut mesh = Mesh {
                    vertices: vec![],
                    indices: vec![],
                    texture: None,
                };
                let mut corners = [u16::MAX; 31 * 31];
                for z in oz..oz + 30 {
                    for x in ox..ox + 30 {
                        if terrain.base[x + z * CW] == 255 {
                            continue;
                        }
                        let c = x + z * CW;
                        if river.strength[c] < 32 && d[c] < 1. {
                            for (neighbor, u, v, inward) in [
                                (c - CW, (x, z), (x + 1, z), Vec3::Z),
                                (c + CW, (x, z + 1), (x + 1, z + 1), -Vec3::Z),
                                (c - 1, (x, z), (x, z + 1), Vec3::X),
                                (c + 1, (x + 1, z), (x + 1, z + 1), -Vec3::X),
                            ] {
                                if terrain.base[neighbor] != 255
                                    || hash(c as i32, neighbor as i32) > 0.17
                                {
                                    continue;
                                }
                                let (a, b) = (point(u.0, u.1), point(v.0, v.1));
                                if a.y.max(b.y) < 2. && (a.y - b.y).abs() < 0.75 {
                                    outcrops.push(((a + b) * 0.5, inward, c as i32));
                                }
                            }
                        }
                        for (u, v) in [
                            (x, z),
                            (x + 1, z),
                            (x + 1, z + 1),
                            (x, z),
                            (x + 1, z + 1),
                            (x, z + 1),
                        ] {
                            let index = &mut corners[(v - oz) * 31 + u - ox];
                            if *index == u16::MAX {
                                let p = point(u, v);
                                let dx = point(u + 1, v).y - point(u - 1, v).y;
                                let dz = point(u, v + 1).y - point(u, v - 1).y;
                                let coast = [
                                    u + v * CW,
                                    u - 1 + v * CW,
                                    u + (v - 1) * CW,
                                    u - 1 + (v - 1) * CW,
                                ]
                                .iter()
                                .any(|&c| terrain.base[c] == 255);
                                let mut vertex = Vertex::new2(
                                    p,
                                    Vec2::ZERO,
                                    if coast { rgb(0xf1da9c) } else { rgb(0x577c3a) },
                                );
                                vertex.normal =
                                    vec3(-dx, 2. * SCALE as f32, -dz).normalize().extend(0.);
                                *index = mesh.vertices.len() as u16;
                                mesh.vertices.push(vertex);
                            }
                            mesh.indices.push(*index);
                        }
                    }
                }
                if !mesh.indices.is_empty() {
                    patches.push((coord(center(ox + 15 + (oz + 15) * CW)), Batch(vec![mesh])));
                }
            }
        }
        for z in 0..(H / 32) as i32 {
            for x in 0..(W / 32) as i32 {
                let mut p = vec3(
                    (x as f32 + hash(x, z)) * 32.,
                    0.,
                    (z as f32 + hash(z, x)) * 32.,
                );
                let i = tile(p);
                p.y = heights[i];
                if d[cell(i)] < 1.
                    || valley[cell(i)] < 1.
                    || p.y > 13.
                    || noise(p.x, p.z, 100.) < 0.59
                    || hash(x + 12, z) < 0.28
                    || atlas()
                        .capitals
                        .iter()
                        .any(|&c| coord(c).distance_squared(p) < 1550.)
                {
                    continue;
                }
                for k in 0..4 {
                    let angle = hash(x + k, z) * std::f32::consts::TAU;
                    let mut q = p + vec3(angle.cos(), 0., angle.sin()) * k as f32 * 4.5;
                    let idx = tile(q);
                    if terrain.base[cell(idx)] == 255 || valley[cell(idx)] < 1. {
                        continue;
                    }
                    q.y = heights[idx];
                    let h = 7. + hash(x + 12, z + k) * 8.;
                    shadow(q, h * 0.32, h);
                    models[sector(idx)].1.pine(q, h, hash(x + k * 19, z));
                }
            }
        }
        for &i in atlas().capitals.iter() {
            shadow(coord(i), 16., 17.);
        }
        let pixels: Vec<u8> = d
            .iter()
            .enumerate()
            .flat_map(|(i, &v)| {
                [
                    0,
                    0,
                    0,
                    if terrain.base[i] == 255 {
                        (127. + v * 2.) as u8
                    } else {
                        (128. + heights.0[i] * 3.) as u8
                    },
                ]
            })
            .collect();
        let tex = Texture2D::from_rgba8(CW as u16, CH as u16, &pixels);
        tex.set_filter(FilterMode::Nearest);
        land.quad(
            vec3(-24000., -0.04, -24000.),
            vec3(-24000., -0.04, 30000.),
            vec3(35000., -0.04, 30000.),
            vec3(35000., -0.04, -24000.),
            WHITE,
        );
        for m in land
            .0
            .iter_mut()
            .chain(patches.iter_mut().flat_map(|(_, b)| &mut b.0))
        {
            m.texture = Some(tex.clone())
        }
        let shade_data: Vec<_> = shadows
            .iter()
            .enumerate()
            .flat_map(|(i, v)| {
                let [fx, fz] = river.flow[i];
                [
                    (255. * v) as u8,
                    river.strength[i],
                    (fx as i32 + 128) as u8,
                    (fz as i32 + 128) as u8,
                ]
            })
            .collect();
        let shadow_map = Texture2D::from_rgba8(CW as u16, CH as u16, &shade_data);
        // Signed distance is interpolated separately from the nearest-filtered
        // ownership texture so waves need not follow the tactical grid.
        let shoreline: Vec<u8> = d
            .iter()
            .enumerate()
            .flat_map(|(i, &dist)| {
                let sign = if terrain.base[i] == 255 { -1. } else { 1. };
                let meters = dist * 10. + sign * 5.;
                // Pack relief and woodland into spare channels, keeping the
                // far atlas legible without submitting distant model meshes.
                let mut hill = 0.5;
                let mut woods = 0.;
                if terrain.base[i] != 255 && i > CW && i + CW < CELLS {
                    let slope = vec2(
                        heights.0[i - 1] - heights.0[i + 1],
                        heights.0[i - CW] - heights.0[i + CW],
                    );
                    hill = (0.5 + (-slope.x + slope.y * 0.4) * 0.043).clamp(0., 1.);
                    let p = coord(center(i));
                    if dist >= 1. && heights.0[i] < 14. && valley[i] >= 1. {
                        woods = ((noise(p.x, p.z, 100.) - 0.545) * 6.5).clamp(0., 1.);
                    }
                }
                [
                    (128. + meters * 2.) as u8,
                    (128. + meters * 0.2) as u8,
                    (hill * 255.) as u8,
                    (woods * 255.) as u8,
                ]
            })
            .collect();
        let shore = Texture2D::from_rgba8(CW as u16, CH as u16, &shoreline);
        shore.set_filter(FilterMode::Linear);
        let grain = scenery::ground_texture();
        let photo_texture = |data: &[u8]| {
            let tex = Texture2D::from_file_with_format(data, Some(ImageFormat::Jpeg));
            tex.set_filter(FilterMode::Linear);
            tex
        };
        let scans = photo_texture(include_bytes!("../assets/materials.jpg"));
        let panorama = photo_texture(include_bytes!("../assets/sky.jpg"));
        let atmosphere = include_str!("atmosphere.glsl");
        let sky_fragment = include_str!("sky.frag").replace("// ATMOSPHERE", atmosphere);
        let sky = load_material(
            ShaderSource::Glsl {
                vertex: include_str!("map.vert"),
                fragment: &sky_fragment,
            },
            MaterialParams {
                uniforms: vec![
                    UniformDesc::new("eye", UniformType::Float3),
                    UniformDesc::new("twilight", UniformType::Float1),
                    UniformDesc::new("sun", UniformType::Float3),
                    UniformDesc::new("clock", UniformType::Float1),
                ],
                ..Default::default()
            },
        )
        .unwrap();
        let pine = scenery::evergreen();
        let oak = Texture2D::from_file_with_format(
            include_bytes!("../assets/oak.png"),
            Some(ImageFormat::Png),
        );
        oak.set_filter(FilterMode::Linear);
        #[cfg(not(target_arch = "wasm32"))]
        let scene = rays::Scene::new();
        #[cfg(not(target_arch = "wasm32"))]
        let tracing = include_str!("rays.glsl");
        #[cfg(target_arch="wasm32")]
        let tracing="vec3 indirect(vec3 p,vec3 n){return vec3(1.);} float sunlight(vec3 p,vec3 s){return 1.;}";
        let shader = |source: &str| {
            source
                .replace("// ATMOSPHERE", atmosphere)
                .replace("// RAY_FUNCTIONS", tracing)
                .replace("// LIGHTING", include_str!("lighting.glsl"))
        };
        let fragment = shader(include_str!("map.frag")).replace(
            "// NATIVE_SKY",
            if cfg!(target_arch = "wasm32") {
                ""
            } else {
                "#define NATIVE_SKY"
            },
        );
        let model_fragment = shader(include_str!("model.frag"));
        let material = load_material(
            ShaderSource::Glsl {
                vertex: include_str!("map.vert"),
                fragment: &fragment,
            },
            MaterialParams {
                pipeline_params: miniquad::PipelineParams {
                    depth_test: miniquad::Comparison::LessOrEqual,
                    depth_write: true,
                    ..Default::default()
                },
                textures: vec![
                    "Scans".into(),
                    "Shore".into(),
                    "Grain".into(),
                    #[cfg(not(target_arch = "wasm32"))]
                    "Scene".into(),
                    #[cfg(not(target_arch = "wasm32"))]
                    "Horizon".into(),
                    #[cfg(not(target_arch = "wasm32"))]
                    "Environment".into(),
                    "Shadows".to_string(),
                    "Heat".to_string(),
                    "Detail".to_string(),
                ],
                uniforms: vec![
                    UniformDesc::new("twilight", UniformType::Float1),
                    UniformDesc::new("sun", UniformType::Float3),
                    UniformDesc::new("clock", UniformType::Float1),
                    #[cfg(not(target_arch = "wasm32"))]
                    UniformDesc::new("rayOrigin", UniformType::Float2),
                    UniformDesc::new("origin", UniformType::Float2),
                    UniformDesc::new("keep", UniformType::Float2),
                    UniformDesc::new("beacon", UniformType::Float4),
                    UniformDesc::new("photo", UniformType::Float1),
                    UniformDesc::new("grid", UniformType::Float1),
                    UniformDesc::new("strongBorders", UniformType::Float1),
                    UniformDesc::new("fast", UniformType::Float1),
                    UniformDesc::new("eye", UniformType::Float3),
                ],
            },
        )
        .unwrap();
        // The material keeps only the raw id, so the world must own the texture to keep it alive.
        material.set_texture("Shadows", shadow_map.clone());
        let heat_tex = Texture2D::from_rgba8(HW as u16, HH as u16, &vec![0; HW * HH * 4]);
        heat_tex.set_filter(FilterMode::Linear);
        material.set_texture("Heat", heat_tex.clone());
        let props = load_material(
            ShaderSource::Glsl {
                vertex: include_str!("map.vert"),
                fragment: &model_fragment,
            },
            MaterialParams {
                pipeline_params: miniquad::PipelineParams {
                    depth_test: miniquad::Comparison::LessOrEqual,
                    depth_write: true,
                    ..Default::default()
                },
                textures: vec![
                    "Oak".into(),
                    "Pine".into(),
                    "Scans".into(),
                    #[cfg(not(target_arch = "wasm32"))]
                    "Scene".into(),
                    #[cfg(not(target_arch = "wasm32"))]
                    "Horizon".into(),
                ],
                uniforms: vec![
                    #[cfg(not(target_arch = "wasm32"))]
                    UniformDesc::new("rayOrigin", UniformType::Float2),
                    UniformDesc::new("fast", UniformType::Float1),
                    UniformDesc::new("grassFocus", UniformType::Float3),
                    UniformDesc::new("eye", UniformType::Float3),
                    UniformDesc::new("twilight", UniformType::Float1),
                    UniformDesc::new("sun", UniformType::Float3),
                    UniformDesc::new("clock", UniformType::Float1),
                ],
            },
        )
        .unwrap();
        props.set_texture("Scans", scans.clone());
        material.set_texture("Scans", scans.clone());
        #[cfg(not(target_arch = "wasm32"))]
        scene.bind(&props);
        props.set_texture("Oak", oak.clone());
        props.set_texture("Pine", pine.clone());
        material.set_texture("Shore", shore.clone());
        material.set_texture("Grain", grain.clone());
        #[cfg(not(target_arch = "wasm32"))]
        scene.bind(&material);
        #[cfg(not(target_arch = "wasm32"))]
        material.set_texture("Environment", panorama.clone());
        let local = vec![0; DETAIL * DETAIL * 4];
        let detail = Texture2D::from_rgba8(DETAIL as u16, DETAIL as u16, &local);
        // Snap owner lookups to texel centers; use linear taps only for the
        // painted border and road verges, never for the simulation.
        detail.set_filter(FilterMode::Linear);
        material.set_texture("Detail", detail.clone());
        Self {
            patches,
            detail,
            local,
            labels: vec![None; 15],
            heat: vec![0.; HW * HH],
            heat_bytes: vec![0; HW * HH * 4],
            heat_tex,
            _shadow_tex: shadow_map,
            props,
            districts: Batch(vec![]),
            meadow: None,
            close_districts: 0,
            low_detail: false,
            counts: vec![],
            land,
            models,
            palette: None,
            outcrops,
            fast: false,
            photo: false,
            grid: false,
            _shore: shore,
            trace: !cfg!(target_arch = "wasm32"),
            _grain: grain,
            _scans: scans,
            sky,
            panorama,
            lighting: 0,
            _pine: pine,
            _oak: oak,
            ambience: ambience::Ambience::new(),
            sources: ambience::Sources::default(),
            #[cfg(not(target_arch = "wasm32"))]
            scene,
            origin: None,
            roads: Vec::new(),
            hot: Vec::new(),
            label_time: 0.,
            label_dirty: true,
            heights,
            tex,
            pixels,
            material,
        }
    }
    pub fn update(&mut self, g: &Game, focus: Vec3, distance: f32) {
        // Keep capital meshes separate from static vegetation for live recoloring.
        let palette = crate::access::current().palette;
        let changed = self.palette != Some(palette);
        if changed {
            if self.palette.is_some() {
                self.models
                    .truncate(self.models.len() - atlas().capitals.len());
            }
            self.palette = Some(palette);
            for (j, &i) in atlas().capitals.iter().enumerate() {
                let mut batch = Batch(vec![]);
                batch.keep(coord(i) + Vec3::Y * self.heights[i], team(j + 1));
                self.models.push((coord(i), batch));
            }
        }
        // Cache nearby districts at one of two detail levels. Hysteresis keeps
        // small camera motions from rebuilding the meshes and shadow atlas.
        let mut close = 0u16;
        let counts: Vec<_> = g
            .realms
            .iter()
            .enumerate()
            .map(|(id, r)| {
                if id == 0 || r.area == 0 {
                    return [0; 4];
                }
                let delta = coord(atlas().capitals[id - 1]).distance(focus);
                if delta > distance * 1.9 + 500. {
                    return [0; 4];
                }
                let threshold = if self.fast { 355. } else { 560. };
                let margin = if self.close_districts & (1 << id) != 0 {
                    45.
                } else {
                    0.
                };
                if distance.max(delta) < threshold + margin {
                    close |= 1 << id;
                }
                r.build
            })
            .collect();
        if changed
            || counts != self.counts
            || close != self.close_districts
            || self.low_detail != self.fast
        {
            self.low_detail = self.fast;
            self.close_districts = close;
            #[cfg(not(target_arch = "wasm32"))]
            self.scene.invalidate();
            self.sources = ambience::Sources::default();
            self.districts = Batch(vec![]);
            for (id, build) in counts.iter().enumerate().skip(1) {
                if close & (1 << id) != 0 {
                    hamlet::populate(
                        &mut self.districts,
                        id,
                        &self.heights,
                        build,
                        !self.fast,
                        &mut self.sources,
                    );
                }
                for (kind, &count) in build.iter().enumerate() {
                    for n in 0..count.clamp(0, 128) as usize {
                        let mut pos = building_pos(id, kind, n);
                        pos.y = self.heights[tile(pos)];
                        let detailed = close & (1 << id) != 0;
                        self.districts
                            .building(pos, kind, team(id), detailed, &mut self.sources);
                    }
                }
            }
            self.counts = counts
        }
        let palette: Vec<_> = (0..g.realms.len())
            .map(|id| {
                let c = team(id);
                if id == 0 {
                    [0; 3]
                } else {
                    [(c.r * 255.) as u8, (c.g * 255.) as u8, (c.b * 255.) as u8]
                }
            })
            .collect();
        let reset = self.origin.is_none() || g.resync;
        if changed || reset {
            for (i, p) in self.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let id = g.tiles[center(i)] as usize;
                if id != 255 {
                    p[..3].copy_from_slice(&palette[id]);
                }
            }
            self.tex
                .update_from_bytes(CW as u32, CH as u32, &self.pixels);
        } else if !g.delta.is_empty() {
            let mut dirty = Dirty::new(CW, CH);
            for &code in &g.delta {
                let tile = code / 16;
                let i = cell(tile);
                if center(i) != tile {
                    continue;
                }
                self.pixels[4 * i..4 * i + 3].copy_from_slice(&palette[g.tiles[tile] as usize]);
                dirty.mark(i);
            }
            dirty.upload(&self.tex, &self.pixels);
        }
        let start = |x: f32, max: usize| {
            ((x as usize + 32) / 64 * 64)
                .saturating_sub(DETAIL / 2)
                .min(max - DETAIL)
        };
        let (x, z) = (start(focus.x, W), start(focus.z, H));
        let roads = || {
            g.realms
                .iter()
                .flat_map(|r| &r.routes)
                .filter(|r| r.road)
                .map(|r| &r.path)
        };
        if changed || reset || self.origin != Some((x, z)) || !roads().eq(self.roads.iter()) {
            self.origin = Some((x, z));
            self.meadow = None;
            self.roads = roads().cloned().collect();
            for (row, buf) in self
                .local
                .as_chunks_mut::<{ DETAIL * 4 }>()
                .0
                .iter_mut()
                .enumerate()
            {
                let offset = (row + z) * W + x;
                for (p, &id) in buf
                    .as_chunks_mut::<4>()
                    .0
                    .iter_mut()
                    .zip(&g.tiles[offset..offset + DETAIL])
                {
                    p[..3].copy_from_slice(&palette[if id == 255 { 0 } else { id as usize }]);
                    p[3] = 0;
                }
            }
            // The spare local alpha channel holds the road bed and its two verges.
            for road in g.realms.iter().flat_map(|r| &r.routes).filter(|r| r.road) {
                for pair in road.path.windows(2) {
                    let (a, b) = (coord(pair[0]), coord(pair[1]));
                    let n = a.distance(b).ceil().max(1.) as usize;
                    for step in 0..=n {
                        let p = a.lerp(b, step as f32 / n as f32);
                        let (u, v) = (p.x.round() as i32 - x as i32, p.z.round() as i32 - z as i32);
                        if u < 2 || v < 2 || u >= DETAIL as i32 - 2 || v >= DETAIL as i32 - 2 {
                            continue;
                        }
                        for dz in -2..=2 {
                            for dx in -2..=2 {
                                let at = ((v + dz) as usize * DETAIL + (u + dx) as usize) * 4 + 3;
                                self.local[at] = self.local[at].max(if dx * dx + dz * dz <= 2 {
                                    255
                                } else {
                                    95
                                });
                            }
                        }
                    }
                }
            }
            self.detail
                .update_from_bytes(DETAIL as u32, DETAIL as u32, &self.local);
            self.material
                .set_uniform("origin", vec2(x as f32, z as f32));
        } else if !g.delta.is_empty() {
            let mut dirty = Dirty::new(DETAIL, DETAIL);
            for &code in &g.delta {
                let tile = code / 16;
                let (u, v) = ((tile % W).wrapping_sub(x), (tile / W).wrapping_sub(z));
                if u < DETAIL && v < DETAIL {
                    let i = v * DETAIL + u;
                    self.local[4 * i..4 * i + 3].copy_from_slice(&palette[g.tiles[tile] as usize]);
                    dirty.mark(i);
                }
            }
            dirty.upload(&self.detail, &self.local);
        }
        if !self.fast && distance < 155. {
            let center = (focus.xz() / 32.).round().as_ivec2() * 32;
            if self.meadow.as_ref().is_none_or(|(at, _)| *at != center) {
                self.meadow = Some((center, hamlet::meadow(self, center)));
            }
        }
        // Only cells still glowing need to cool. Upload their final zero too.
        let mut dirty = Dirty::new(HW, HH);
        self.hot.retain(|&j| {
            self.heat[j] = if reset {
                0.
            } else {
                (self.heat[j] - 0.028).max(0.)
            };
            self.heat_bytes[j * 4] = (self.heat[j] * 255.) as u8;
            dirty.mark(j);
            self.heat[j] > 0.
        });
        for &code in &g.delta {
            let i = cell(code / 16);
            let (x, z) = (i % CW / 2, i / CW / 2);
            for (dx, dz, k) in [(0, 0, 1.), (1, 0, 0.6), (0, 1, 0.6)] {
                let j = (z + dz).min(HH - 1) * HW + (x + dx).min(HW - 1);
                if self.heat[j] == 0. {
                    self.hot.push(j);
                }
                dirty.mark(j);
                self.heat[j] = (self.heat[j] + 0.35 * k).min(1.);
                self.heat_bytes[j * 4] = (self.heat[j] * 255.) as u8
            }
        }
        dirty.upload(&self.heat_tex, &self.heat_bytes);
        self.label_dirty |= !g.delta.is_empty();
        if reset || (self.label_dirty && get_time() >= self.label_time) {
            self.place_labels(g);
            self.label_time = get_time() + 0.4;
            self.label_dirty = false;
        }
    }
    fn place_labels(&mut self, g: &Game) {
        let n = g.realms.len();
        let mut sum = vec![(0f64, 0f64, 0f64); n];
        const STEP: usize = 24;
        for z in (0..H).step_by(STEP) {
            for x in (0..W).step_by(STEP) {
                let id = g.tiles[z * W + x] as usize;
                if id == 0 || id >= n {
                    continue;
                }
                let s = &mut sum[id];
                *s = (s.0 + x as f64, s.1 + z as f64, s.2 + 1.);
            }
        }
        let mut stray = vec![];
        for id in 1..n {
            let (sx, sz, c) = sum[id];
            if c < 1. || g.realms[id].area == 0 {
                self.labels[id] = None;
                continue;
            }
            let at = vec3((sx / c) as f32, 0., (sz / c) as f32);
            if g.tiles[tile(at)] as usize != id {
                stray.push((id, at));
            }
            self.labels[id] = Some(Label {
                at,
                radius: (g.realms[id].area as f32).sqrt() * 0.5,
            })
        }
        // A crescent-shaped realm can have its centroid outside itself: snap to the closest owned tile.
        for (id, at) in stray {
            let mut best = (f32::MAX, at);
            for z in (0..H).step_by(STEP) {
                for x in (0..W).step_by(STEP) {
                    if g.tiles[z * W + x] as usize == id {
                        let p = vec3(x as f32, 0., z as f32);
                        let d = p.distance_squared(at);
                        if d < best.0 {
                            best = (d, p)
                        }
                    }
                }
            }
            if let Some(l) = &mut self.labels[id] {
                l.at = best.1
            }
        }
        for l in self.labels.iter_mut().flatten() {
            l.at.y = self.heights[tile(l.at)];
        }
    }
    fn sun(&self, t: f32) -> Vec3 {
        let (a, elevation) = match self.lighting {
            1 => (-1.12, 0.24),
            2 => (0.85, 1.82),
            3 => (2.76, 0.12),
            // At blue hour the moon drives both the shadows and the sky disc.
            4 => return vec3(-0.39, 0.175, -1.).normalize(),
            _ => {
                let a = t * 0.012 - 1.35;
                (a, 0.63 + 0.39 * a.cos())
            }
        };
        vec3(a.sin(), elevation, a.cos()).normalize()
    }
    pub fn draw_sky(&self, camera: &Camera3D, mesh: &mut Mesh, t: f32) {
        let forward = (camera.target - camera.position).normalize();
        // In the normal overhead view the terrain completely covers the sky.
        if forward.y < -(camera.fovy * 0.5).sin() - camera.position.y / 23000. {
            return;
        }
        let right = forward.cross(camera.up).normalize();
        let up = right.cross(forward);
        let half = (camera.fovy * 0.5).tan();
        let aspect = screen_width() / screen_height();
        mesh.texture = Some(self.panorama.clone());
        for vertex in &mut mesh.vertices {
            let x = vertex.position.x / screen_width() * 2. - 1.;
            let y = 1. - vertex.position.y / screen_height() * 2.;
            vertex.normal = (forward + half * (up * y + right * (x * aspect))).extend(0.);
        }
        self.sky
            .set_uniform("twilight", (self.lighting == 4) as u8 as f32);
        self.sky.set_uniform("eye", camera.position);
        self.sky.set_uniform("sun", self.sun(t));
        self.sky.set_uniform("clock", t);
        gl_use_material(&self.sky);
        draw_mesh(mesh);
        gl_use_default_material();
    }
    pub fn draw(&mut self, t: f32, g: &Game, camera: &Camera3D, lerp: f32, armies: &[Army]) {
        let (eye, focus) = (camera.position, camera.target);
        // Reject whole terrain and forest sectors outside the camera frustum.
        let matrix = camera.matrix().transpose();
        let w = matrix.w_axis;
        let planes = [
            w + matrix.x_axis,
            w - matrix.x_axis,
            w + matrix.y_axis,
            w - matrix.y_axis,
        ];
        let visible = |at: Vec3, r: f32| {
            planes
                .iter()
                .all(|p| p.dot(at.extend(1.)) + r * p.truncate().length() >= 0.)
        };
        let extra = lerp * SAIL;
        let mut ships = Batch(vec![]);
        self.ambience.begin();
        for &hub in &self.sources.mills {
            if visible(hub, 5.) {
                let offset = hash(hub.x as i32, hub.z as i32) * std::f32::consts::TAU;
                let phase = offset + t * 0.84 + 0.15 * (t * 0.83 + offset).sin();
                village_art::rotor(&mut ships, hub, phase, !self.fast);
            }
        }
        // Use the live port list so newly built piers always have clear approaches.
        let shore_range = if self.fast { 230. } else { 550. };
        if eye.distance(focus) < shore_range {
            for &(p, inland, seed) in &self.outcrops {
                if p.distance_squared(eye) < shore_range * shore_range
                    && visible(p, 6.)
                    && !g
                        .realms
                        .iter()
                        .flat_map(|r| &r.ports)
                        .any(|&i| coord(i).distance_squared(p) < 400.)
                {
                    coast_art::outcrop(&mut ships, p, inland, seed);
                }
            }
        }
        for (x, z) in [
            (162., 184.),
            (140., 389.),
            (330., 548.),
            (650., 539.),
            (816., 411.),
            (832., 218.),
            (530., 106.),
            (376., 41.),
            (124., 307.),
            (250., 468.),
            (703., 62.),
            (890., 251.),
            (95., 328.),
        ] {
            let (x, z) = (x * 15., z * 15.);
            let q = vec3(
                x + 9. * (t * 0.12 + z).sin(),
                0.48 + 0.22 * (t * 1.8 + x).cos(),
                z + 3. * (t * 0.14 + x).cos(),
            );
            if atlas().map[tile(q)] != 255 {
                continue;
            }
            let a = q - Vec3::X * 5.;
            let b = q + Vec3::X * 5.;
            let c = q - Vec3::Z * 2.;
            let d = q + Vec3::Z * 2.;
            for (u, v) in [(a, c), (b, c), (a, d), (b, d)] {
                ships.quad(u, v, v + Vec3::Y * 1.5, u + Vec3::Y * 2., rgb(0x6e4134));
                ships.tri(
                    u + Vec3::Y * 2.,
                    v + Vec3::Y * 1.5,
                    q + Vec3::Y * 1.5,
                    rgb(0xedab5a),
                )
            }
            ships.tower(q, 0.22, 0.18, 12., 5, rgb(0x492d25));
            ships.tri(
                q + vec3(0., 11., 0.),
                q + vec3(-4.5, 3., 0.),
                q + vec3(-0.35, 3., 1.),
                rgb(0xfff8d9),
            );
            ships.tri(
                q + vec3(0., 10., 0.),
                q + vec3(4., 3., 0.),
                q + vec3(0.35, 3., 1.),
                rgb(0xffe8ae),
            );
            ships.tri(
                q + vec3(0., 12., 0.),
                q + vec3(3., 11., 0.),
                q + vec3(0., 10., 0.),
                rgb(0xff6435),
            );
        }
        // Star forts: five bastions of pale stone around a keep flying the owner's colors.
        let mut forts = Batch(vec![]);
        for (id, r) in g.realms.iter().enumerate().skip(1) {
            for &f in &r.forts {
                let c = coord(f);
                if !visible(c, 80.) {
                    continue;
                }
                let ground = |p: Vec3| vec3(p.x, self.heights[tile(p)].max(0.2), p.z);
                let star: Vec<Vec3> = (0..10)
                    .map(|k| {
                        let ang = k as f32 / 10. * std::f32::consts::TAU + 0.3;
                        let rad = if k % 2 == 0 { 11. } else { 6.6 };
                        ground(c + vec3(ang.cos(), 0., ang.sin()) * rad)
                    })
                    .collect();
                let stone = rgb(0xb9ae9b);
                let top = rgb(0xdcd3c2);
                for k in 0..10 {
                    let (p, q) = (star[k], star[(k + 1) % 10]);
                    let (pi, qi) = (c + (p - c) * 0.8, c + (q - c) * 0.8);
                    let (pi, qi) = (vec3(pi.x, p.y, pi.z), vec3(qi.x, q.y, qi.z));
                    let up = Vec3::Y * 3.2;
                    forts.quad(
                        p - Vec3::Y,
                        q - Vec3::Y,
                        q + up,
                        p + up,
                        shade(stone, 0.85 + 0.05 * (k % 3) as f32),
                    );
                    forts.quad(
                        pi + up,
                        qi + up,
                        qi - Vec3::Y,
                        pi - Vec3::Y,
                        shade(stone, 0.7),
                    );
                    forts.quad(p + up, q + up, qi + up, pi + up, top);
                    if k % 2 == 0 {
                        forts.tower(p, 1.5, 1.2, 5.2, 6, stone);
                        forts.tower(p + Vec3::Y * 5.2, 1.6, 0., 2.2, 6, shade(team(id), 0.85));
                    }
                }
                let keep = ground(c);
                let yard = keep.y + 0.35;
                for k in 0..10 {
                    let (p, q) = (star[k], star[(k + 1) % 10]);
                    let (p, q) = (c + (p - c) * 0.8, c + (q - c) * 0.8);
                    forts.tri(
                        vec3(c.x, yard, c.z),
                        vec3(q.x, yard.max(q.y + 0.35), q.z),
                        vec3(p.x, yard.max(p.y + 0.35), p.z),
                        rgb(0xc9b994),
                    );
                }
                forts.tower(keep - Vec3::Y, 3., 2.6, 9.5, 4, stone);
                forts.tower(keep + Vec3::Y * 8.5, 3.5, 0., 4.2, 4, team(id));
                forts.tower(keep + Vec3::Y * 11., 0.15, 0.12, 7., 4, rgb(0x3b241b));
                let p = keep + Vec3::Y * 17.5;
                for j in 0..3 {
                    let a = |k: f32| p + vec3(k * 1.3, -k * 0.08, (t * 4. - k).sin() * k * 0.3);
                    let (b, e) = (a(j as f32), a(j as f32 + 1.));
                    forts.quad(
                        b,
                        e,
                        e - Vec3::Y * 2.6,
                        b - Vec3::Y * 2.6,
                        shade(team(id), 1. + 0.2 * (t * 4. - j as f32).cos()),
                    );
                }
            }
        }

        let mut wakes = Batch(vec![]);
        let tracing = self.trace && !self.fast && eye.distance(focus) < 680.;
        let sun = self.sun(t);
        let fallback_shadow = |q: Vec3| !tracing && eye.distance_squared(q) < 550. * 550.;
        // Troop transports: a dark hull, a sail in the realm's colors and a white wake.
        for (id, r) in g.realms.iter().enumerate().skip(1) {
            for f in &r.fleets {
                let (x, z, dx, dz) = f.locate(extra);
                if !visible(vec3(x, 0., z), 60.) {
                    continue;
                }
                let fwd = vec3(dx, 0., dz).normalize_or(Vec3::X);
                let side = vec3(-fwd.z, 0., fwd.x);
                let s = 0.85 + (f.troops.max(1) as f32).log10() * 0.13;
                let (q, tilt) = ship_pose(x, z, t);
                let hull = ships.mark();
                let bow = q + fwd * 7.5 * s + Vec3::Y * 0.6 * s;
                let (sl, sr) = (
                    q - fwd * 5. * s - side * 2.6 * s,
                    q - fwd * 5. * s + side * 2.6 * s,
                );
                let (ml, mr) = (q + fwd * s - side * 2.9 * s, q + fwd * s + side * 2.9 * s);
                let up = Vec3::Y * 1.7 * s;
                let keel = q - Vec3::Y * 0.4;
                let wood = rgb(0x5a3426);
                for (a, b) in [(sl, ml), (ml, bow), (bow, mr), (mr, sr), (sr, sl)] {
                    ships.quad(a, b, b + up, a + up, wood);
                    ships.tri(a, b, keel, rgb(0x3c2219));
                }
                let deck = rgb(0xb07c4f);
                ships.tri(sl + up, ml + up, mr + up, deck);
                ships.tri(sl + up, mr + up, sr + up, deck);
                ships.tri(ml + up, bow + up, mr + up, deck);
                let mast = q + up;
                ships.tower(mast, 0.3 * s, 0.22 * s, 14. * s, 5, rgb(0x3b241b));
                let colors = team(id);
                let belly = fwd * 1.4 * s;
                for (lo, hi, w) in [(3.5, 12.5, 4.4), (12.5, 14.5, 2.2)] {
                    let (a, b) = (
                        mast + Vec3::Y * lo * s - side * w * s,
                        mast + Vec3::Y * lo * s + side * w * s,
                    );
                    let (c, d) = (
                        mast + Vec3::Y * hi * s + side * w * 0.8 * s,
                        mast + Vec3::Y * hi * s - side * w * 0.8 * s,
                    );
                    let mid = (a + b + c + d) * 0.25 + belly;
                    ships.tri(a, b, mid, shade(colors, 0.85));
                    ships.tri(b, c, mid, shade(colors, 1.1));
                    ships.tri(c, d, mid, shade(colors, 1.15));
                    ships.tri(d, a, mid, shade(colors, 0.9));
                }
                let top = mast + Vec3::Y * 14.5 * s;
                let wave = (t * 6. + x).sin() * 0.8;
                ships.tri(
                    top,
                    top - fwd * 5. * s + side * wave + Vec3::Y * 0.4,
                    top - Vec3::Y * 1.4 * s,
                    colors,
                );
                ships.rotate_since(hull, q, tilt);
                if fallback_shadow(q) {
                    self.ambience.hull_shadow(q, fwd, s, sun);
                }
                if eye.distance(q) < 750. {
                    wakes.wake(q, fwd, s);
                }
            }
        }
        let near = |x: f32, z: f32| {
            vec2(x - eye.x, z - eye.z).length() < 1900. && visible(vec3(x, 0., z), 90.)
        };
        let mut beacon = Vec4::ZERO;
        let mut nearest = 240. * 240.;
        // Ports: a pier into the sea, a warehouse, a crane and a lighthouse in the owner's colors.
        for (id, r) in g.realms.iter().enumerate().skip(1) {
            for &p in &r.ports {
                let c = coord(p);
                if !near(c.x, c.z) {
                    continue;
                }
                let mut out = Vec3::ZERO;
                for dz in -4i32..=4 {
                    for dx in -4i32..=4 {
                        let i = (p as i64 + dx as i64 + dz as i64 * W as i64) as usize;
                        if i < TILES && atlas().map[i] == 255 {
                            out += vec3(dx as f32, 0., dz as f32)
                        }
                    }
                }
                let fwd = out.normalize_or(Vec3::X);
                let side = vec3(-fwd.z, 0., fwd.x);
                let h = self.heights[p].max(0.6);
                let mark = ships.mark();
                let base = vec3(c.x, h, c.z);
                let deck = |k: f32| vec3(c.x + fwd.x * k, 0.9, c.z + fwd.z * k);
                let plank = rgb(0x8d6544);
                let (a, b) = (deck(-1.) - side * 1.6, deck(14.) - side * 1.6);
                let (d, e) = (deck(-1.) + side * 1.6, deck(14.) + side * 1.6);
                ships.quad(a, b, e, d, plank);
                ships.quad(
                    a - Vec3::Y * 1.4,
                    b - Vec3::Y * 1.4,
                    b,
                    a,
                    shade(plank, 0.7),
                );
                ships.quad(
                    e - Vec3::Y * 1.4,
                    d - Vec3::Y * 1.4,
                    d,
                    e,
                    shade(plank, 0.7),
                );
                for k in [3., 8., 13.] {
                    for sd in [-1.4, 1.4] {
                        ships.tower(
                            deck(k) + side * sd - Vec3::Y * 2.,
                            0.3,
                            0.3,
                            2.2,
                            4,
                            rgb(0x5a3a26),
                        );
                    }
                }
                let close = !self.fast && eye.distance_squared(base) < 320. * 320.;
                let cottages = ships.mark();
                village_art::cottage(
                    &mut ships,
                    base + vec3(3., -0.35, -4.),
                    1.95,
                    2.24,
                    3.2,
                    team(id),
                    close,
                );
                village_art::cottage(
                    &mut ships,
                    base + vec3(-2.5, -0.35, -4.),
                    1.7,
                    1.94,
                    2.95,
                    rgb(0xb25538),
                    close,
                );
                ships.rotate_since(cottages, base, Quat::from_rotation_y(fwd.x.atan2(fwd.z)));
                if close {
                    hamlet::lantern(&mut ships, deck(6.) - side * 1.28);
                    hamlet::barrel(&mut ships, deck(8.) + side * 0.73);
                    hamlet::barrel(&mut ships, deck(9.) + side * 0.67);
                    for i in 0..23 {
                        let p = deck(i as f32 * 0.62) + Vec3::Y * 0.025;
                        hamlet::beam(
                            &mut ships,
                            p - side * 1.6,
                            p + side * 1.6,
                            0.023,
                            rgb(0x472718),
                        );
                    }
                }
                // Crane at the pier head.
                let foot = deck(11.) + side * 1.2;
                ships.tower(foot, 0.35, 0.3, 7., 4, rgb(0x5a3a26));
                let tip = foot + Vec3::Y * 7. + fwd * 4.;
                hamlet::beam(&mut ships, foot + Vec3::Y * 7., tip, 0.21, rgb(0x654329));
                if close {
                    hamlet::beam(
                        &mut ships,
                        foot + Vec3::Y * 4.2,
                        tip - fwd * 1.25,
                        0.13,
                        rgb(0x592e17),
                    );
                    let hook = tip - Vec3::Y * (3.1 + 0.84 * (t * 0.87).sin())
                        + side * 0.31 * (t * 1.73).sin();
                    hamlet::beam(&mut ships, tip, hook, 0.041, rgb(0x292222));
                    ships.tower(hook - Vec3::Y * 0.45, 0.17, 0.13, 0.45, 6, rgb(0x343536));
                }
                // Lighthouse with a beacon that turns.
                let lh = base + fwd * 1.5 - side * 5.5;
                ships.tower(lh, 1.5, 1.1, 10., 8, rgb(0xf2ece0));
                ships.tower(lh + Vec3::Y * 3.5, 1.38, 1.32, 1.6, 8, team(id));
                ships.tower(lh + Vec3::Y * 10., 1.25, 1.25, 1.6, 6, luminous(0xffe6a0));
                ships.tower(lh + Vec3::Y * 11.6, 1.5, 0., 1.6, 6, shade(team(id), 0.8));
                if close {
                    coast_art::gallery(&mut ships, lh);
                }
                let pivot = vec3(c.x, 0.9, c.z);
                ships.scale_since(mark, pivot, 1.4);
                let lamp = pivot + (lh + Vec3::Y * 10.8 - pivot) * 1.4;
                if eye.distance_squared(lamp) < 640. * 640. {
                    let angle = t * 1.08 + hash(p as i32, 73) * std::f32::consts::TAU;
                    let beam = angle.sin() * fwd + angle.cos() * side;
                    self.ambience.beacon(lamp, beam);
                    let distance = lamp.distance_squared(focus);
                    if distance < nearest {
                        nearest = distance;
                        beacon = lamp.extend(beam.x.atan2(beam.z));
                    }
                }
            }
        }
        self.material.set_uniform("beacon", beacon);
        // Merchants: small cogs with cream sails striped in the owner's colors; wagons overland.
        for (id, r) in g.realms.iter().enumerate().skip(1) {
            let colors = team(id);
            for rt in &r.routes {
                for &d in &rt.ships {
                    let (x, z, dx, dz) = along(
                        &rt.path,
                        (d + lerp * g.merchant_speed(rt.sea)).min(rt.length),
                    );
                    if !near(x, z) {
                        continue;
                    }
                    let fwd = vec3(dx, 0., dz).normalize_or(Vec3::X);
                    let side = vec3(-fwd.z, 0., fwd.x);
                    let mark = ships.mark();
                    let pivot = if rt.sea {
                        vec3(x, 0.4, z)
                    } else {
                        vec3(x, self.heights[tile(vec3(x, 0., z))].max(0.3), z)
                    };
                    if rt.sea {
                        let (q, tilt) = ship_pose(x, z, t);
                        let close = eye.distance_squared(q)
                            < if self.fast { 150. * 150. } else { 360. * 360. };
                        if eye.distance(q) < 750. {
                            wakes.wake(q, fwd, 0.91);
                        }
                        merchant_art::cog(&mut ships, q, fwd, side, colors, t, close);
                        ships.rotate_since(mark, q, tilt);
                        if fallback_shadow(q) {
                            self.ambience.hull_shadow(q, fwd, 0.91, sun);
                        }
                    } else {
                        let q = vec3(x, self.heights[tile(vec3(x, 0., z))].max(0.3), z);
                        let bob = (t * 7. + x).sin().abs() * 0.15;
                        let q = q + Vec3::Y * bob;
                        // Wagon bed, canopy and a horse ahead.
                        let (a, b) = (q - fwd * 2.2 - side * 1.2, q + fwd * 2.2 - side * 1.2);
                        let (c, e) = (q + fwd * 2.2 + side * 1.2, q - fwd * 2.2 + side * 1.2);
                        let lift = Vec3::Y * 1.2;
                        ships.quad(a + lift, b + lift, c + lift, e + lift, rgb(0x8a5a3a));
                        for (u, v) in [(a, b), (b, c), (c, e), (e, a)] {
                            ships.quad(
                                u + lift * 0.5,
                                v + lift * 0.5,
                                v + lift * 1.6,
                                u + lift * 1.6,
                                rgb(0x6e4630),
                            );
                        }
                        for k in 0..4 {
                            let ang = std::f32::consts::PI * k as f32 / 4.;
                            let ang2 = std::f32::consts::PI * (k + 1) as f32 / 4.;
                            let arc =
                                |g: f32| side * (-g.cos() * 1.3) + Vec3::Y * (1.9 + g.sin() * 1.6);
                            ships.quad(
                                q - fwd * 2. + arc(ang),
                                q + fwd * 2. + arc(ang),
                                q + fwd * 2. + arc(ang2),
                                q - fwd * 2. + arc(ang2),
                                if k % 2 == 0 {
                                    rgb(0xf1e8d2)
                                } else {
                                    shade(colors, 1.1)
                                },
                            );
                        }
                        let horse = q + fwd * 4.5;
                        ships.tower(horse + Vec3::Y * 1.1, 0.7, 0.6, 1.3, 4, rgb(0x6b4a33));
                        ships.tower(
                            horse + fwd * 1.2 + Vec3::Y * 2.,
                            0.4,
                            0.3,
                            1.2,
                            4,
                            rgb(0x5a3e2a),
                        );
                    }
                    ships.scale_since(mark, pivot, if rt.sea { 1.35 } else { 1.8 });
                }
            }
        }
        // Warships: two masts of square sails, gunports, and broadsides when an enemy is in range.
        for (id, r) in g.realms.iter().enumerate().skip(1) {
            let colors = team(id);
            for w in &r.warships {
                let (x, z, dx, dz) = w.locate(lerp * WARSHIP_SPEED);
                if !near(x, z) {
                    continue;
                }
                let fwd = vec3(dx, 0., dz).normalize_or(Vec3::X);
                let side = vec3(-fwd.z, 0., fwd.x);
                let s = warship_art::SCALE;
                let (q, tilt) = ship_pose(x, z, t);
                if w.at < w.length && eye.distance(q) < 750. {
                    wakes.wake(q, fwd, s);
                }
                let hull = ships.mark();
                warship_art::draw(
                    &mut ships,
                    q,
                    fwd,
                    colors,
                    t,
                    !self.fast && eye.distance_squared(q) < 330. * 330.,
                );
                ships.rotate_since(hull, q, tilt);
                if fallback_shadow(q) {
                    self.ambience.hull_shadow(q, fwd, s, sun);
                }
                if (w.aim.is_some() || w.hp < WARSHIP_HP / 2) && eye.distance(q) < 1200. {
                    self.ambience.battle(ambience::Broadside {
                        deck: q + tilt * Vec3::Y * (1.15 * s),
                        forward: tilt * fwd * s,
                        side: tilt * side * s,
                        target: w.aim.map(coord),
                        damaged: w.hp < WARSHIP_HP / 2,
                        seed: w.built as i32,
                    });
                }
            }
        }
        // Armies: a formation per front with a standard-bearer, met by the defender's line.
        for army in armies {
            if !near(army.pos.x, army.pos.z) {
                continue;
            }
            let detailed = !self.fast && eye.distance_squared(army.pos) < 165. * 165.;
            let fwd = (army.target - army.pos).with_y(0.).normalize_or(Vec3::X);
            let side = vec3(-fwd.z, 0., fwd.x);
            let n = ((army.troops.max(1) as f32).sqrt() / 3.4).clamp(4., 30.) as usize;
            let cols = ((n as f32 * 1.6).sqrt().ceil() as usize).max(2);
            let ground = |p: Vec3| vec3(p.x, self.heights[tile(p)].max(0.25), p.z);
            for k in 0..n {
                let (row, col) = (k / cols, k % cols);
                let off =
                    side * ((col as f32 - (cols - 1) as f32 * 0.5) * 4.6) - fwd * (row as f32 * 5.);
                let p = ground(army.pos + off);
                soldier(
                    &mut ships,
                    p,
                    fwd,
                    side,
                    team(army.owner),
                    infantry::Pose::at(t, k as f32 * 1.7, army.enemy > 0 && row == 0),
                    detailed,
                );
            }
            let flag = ground(army.pos + fwd * 4.5 + side * 2.3);
            ships.tower(flag, 0.25, 0.2, 15., 4, rgb(0x3b241b));
            let top = flag + Vec3::Y * 14.6;
            for j in 0..3 {
                let a = |k: f32| {
                    top + side * (k * 2.2) + fwd * ((t * 4. - k).sin() * k * 0.4)
                        - Vec3::Y * k * 0.1
                };
                let (b, e) = (a(j as f32), a(j as f32 + 1.));
                ships.quad(
                    b,
                    e,
                    e - Vec3::Y * 4.,
                    b - Vec3::Y * 4.,
                    shade(team(army.owner), 1. + 0.2 * (t * 4. - j as f32).cos()),
                );
            }
            if army.enemy > 0 {
                let line = (n * 2 / 5).max(3);
                let front = army.pos + fwd * 15.;
                for k in 0..line {
                    let off = side * ((k as f32 - (line - 1) as f32 * 0.5) * 4.6);
                    soldier(
                        &mut ships,
                        ground(front + off),
                        -fwd,
                        -side,
                        team(army.enemy),
                        infantry::Pose::at(t, k as f32 * 2.3 + 1., true),
                        detailed,
                    );
                }
                // Start the sparks at full spear extension and let them fall
                // away from the contact point instead of blinking triangles.
                for k in 0..cols.min(line) {
                    let phase = (t * 4.6 + k as f32 * 1.7).rem_euclid(std::f32::consts::TAU);
                    if phase < 0.85 {
                        let lateral = (k as f32 - (cols - 1) as f32 * 0.5) * 4.6 + 1.2;
                        let point = ground(army.pos + fwd * 7.9 + side * lateral);
                        self.ambience.clash(point + Vec3::Y * 4.1, phase / 0.85);
                    }
                }
            }
        }
        // Assemble visible moving geometry before tracing this frame.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let origin = if tracing {
                self.scene.refresh(
                    focus,
                    sun,
                    &self.patches,
                    &self.models,
                    &self.districts,
                    [&ships, &forts],
                )
            } else {
                Vec2::splat(-100000.)
            };
            self.material.set_uniform("rayOrigin", origin);
            self.props.set_uniform("rayOrigin", origin);
        }
        let keep = atlas()
            .capitals
            .iter()
            .map(|&i| coord(i))
            .min_by_key(|p| p.distance_squared(focus) as u32)
            .unwrap();
        self.material.set_uniform("keep", vec2(keep.x, keep.z));
        let twilight = (self.lighting == 4) as u8 as f32;
        self.material.set_uniform("twilight", twilight);
        self.props.set_uniform("twilight", twilight);
        self.material.set_uniform("sun", sun);
        self.props.set_uniform("sun", sun);
        self.material.set_uniform("clock", t);
        self.material.set_uniform(
            "strongBorders",
            crate::access::current().borders as u8 as f32,
        );
        self.material.set_uniform(
            "grid",
            if self.grid && !self.photo {
                1.0f32
            } else {
                0.0
            },
        );
        self.material
            .set_uniform("photo", if self.photo { 1.0f32 } else { 0.0 });
        self.material
            .set_uniform("fast", if self.fast { 1.0f32 } else { 0.0 });
        self.material.set_uniform("eye", eye);
        self.props
            .set_uniform("fast", if self.fast { 1.0f32 } else { 0.0 });
        self.props.set_uniform("eye", eye);
        self.props
            .set_uniform("grassFocus", vec3(focus.x, eye.distance(focus), focus.z));
        self.props.set_uniform("clock", t);
        gl_use_material(&self.material);

        let range = eye.distance(focus) * 1.9 + 500.;
        for (at, b) in &self.patches {
            if range < (if self.fast { 3600. } else { 6200. })
                && at.distance(focus) < range
                && visible(*at, 225.)
            {
                for m in &b.0 {
                    draw_mesh(m)
                }
            }
        }
        // Draw the ocean/overview last: land depth rejects hidden fragments.
        for m in &self.land.0 {
            draw_mesh(m)
        }
        gl_use_material(&self.props);
        if range < 6200. {
            for (at, batch) in &self.models {
                if at.distance(focus) < range && visible(*at, 460.) {
                    for m in &batch.0 {
                        draw_mesh(m)
                    }
                }
            }
            for m in &self.districts.0 {
                draw_mesh(m)
            }
        }
        if !self.fast && eye.distance_squared(focus) < 155. * 155. {
            if let Some((_, grass)) = &self.meadow {
                for mesh in &grass.0 {
                    draw_mesh(mesh);
                }
            }
        }
        for m in &forts.0 {
            draw_mesh(m)
        }
        for m in wakes.0.iter().chain(&ships.0) {
            draw_mesh(m)
        }
        for &i in &atlas().capitals {
            let p = coord(i) + vec3(0., self.heights[i] + 29., -1.);
            if !visible(p, 20.) {
                continue;
            }
            let mut flag = Batch(vec![]);
            let cloth = |u: f32, v: f32| {
                let wave = t * 3.9 - u * 7.8 + v * 0.45;
                p + vec3(
                    u * 8.4,
                    -v * 4. - u * 0.55 + u * wave.cos() * 0.34,
                    u * (1.43 * wave.sin() + 0.42 * (wave * 2.3).sin()),
                )
            };

            let color = team(g.tiles[i] as usize);
            let strips = if eye.distance_squared(p) < 300. * 300. {
                18
            } else {
                6
            };
            for j in 0..strips {
                let u = j as f32 / strips as f32;
                let next = (j + 1) as f32 / strips as f32;
                // Paint the insignia in cloth coordinates so it cannot clip
                // through the waving fabric or disappear from the reverse side.
                flag.quad(
                    cloth(u, 0.),
                    cloth(next, 0.),
                    cloth(next, 1.),
                    cloth(u, 1.),
                    color,
                );
                let cloth_uv = [
                    (u, 0.),
                    (next, 0.),
                    (next, 1.),
                    (u, 0.),
                    (next, 1.),
                    (u, 1.),
                ];
                for (v, (x, y)) in flag.0[0].vertices[j * 6..].iter_mut().zip(cloth_uv) {
                    v.normal.w = -2.;
                    v.uv = vec2(x, y);
                }
            }
            draw_mesh(&flag.0[0])
        }
        gl_use_default_material();
        let glow = if self.lighting == 4 {
            1.
        } else {
            ((0.38 - sun.y) * 2.).clamp(0., 0.62)
        };
        self.ambience
            .draw(&self.sources, camera, t, glow, sun, self.fast);
    }
}

/// A marching soldier: legs, tunic in the realm's color, head, helmet and spear.
#[allow(
    clippy::too_many_arguments,
    reason = "Draw calls pass pose and animation state directly"
)]
fn soldier(
    b: &mut Batch,
    p: Vec3,
    fwd: Vec3,
    side: Vec3,
    col: Color,
    pose: infantry::Pose,
    detailed: bool,
) {
    let mark = b.mark();
    if detailed {
        infantry::guard(b, p, fwd, side, col, pose);
        b.scale_since(mark, p, 2.);
        return;
    }
    let base = p + Vec3::Y * (pose.lift.abs() * 0.21) + fwd * pose.strike * 0.38;
    b.tower(base, 0.42, 0.36, 1.2, 4, rgb(0x3a3028));
    b.tower(base + Vec3::Y * 1.2, 0.62, 0.5, 1.4, 4, col);
    b.tower(base + Vec3::Y * 2.6, 0.34, 0.34, 0.55, 4, rgb(0xe8c39e));
    b.tower(base + Vec3::Y * 3.1, 0.44, 0., 0.55, 4, rgb(0x9aa0a8));
    let lean = pose.spear(fwd);
    let grip = base + side * 0.68 + Vec3::Y * 2.1 + fwd * (0.3 + pose.strike * 0.5);
    let s0 = grip - lean * 1.76;
    let s1 = grip + lean * 2.7;
    b.quad(s0, s0 + side * 0.14, s1 + side * 0.14, s1, rgb(0x5a3a26));
    b.tri(s1, s1 + side * 0.14, s1 + lean * 0.6, rgb(0xd6dbe0));
    // Shield on the off-hand side.
    let sh = base - side * 0.7 + Vec3::Y * 1.3 + fwd * 0.2;
    b.quad(
        sh - fwd * 0.5,
        sh + fwd * 0.5,
        sh + fwd * 0.5 + Vec3::Y * 1.3,
        sh - fwd * 0.5 + Vec3::Y * 1.3,
        shade(col, 0.7),
    );
    b.scale_since(mark, p, 2.);
}
#[derive(Clone)]
pub struct Army {
    pub owner: usize,
    pub enemy: usize,
    pub island: usize,
    pub pos: Vec3,
    pub goal: Vec3,
    pub target: Vec3,
    pub troops: i64,
    pub seen: bool,
}

// Four radial districts keep a building in the same place as the other districts grow.
pub fn building_pos(id: usize, kind: usize, n: usize) -> Vec3 {
    let mut n = n;
    let mut ring = 0;
    while n >= 3 + ring * 2 {
        n -= 3 + ring * 2;
        ring += 1
    }
    let angle = std::f32::consts::FRAC_PI_2
        * (kind as f32
            + 0.5
            + (n as f32 + 1.5).rem_euclid((3 + ring * 2) as f32) / (3 + ring * 2) as f32);
    coord(atlas().capitals[id - 1]) + vec3(angle.sin(), 0., angle.cos()) * (19. + ring as f32 * 11.)
}
impl Batch {
    fn house(&mut self, p: Vec3, r: f32, h: f32, c: Color) {
        self.tower(p - Vec3::Y, r, r, h + 1., 4, rgb(0xffe4b6));
        self.tower(p + Vec3::Y * h, r * 1.2, 0., r * 0.94, 4, c);
        let a = p + vec3(-0.5, 0., r * 0.716);
        self.quad(
            a,
            a + Vec3::X,
            a + vec3(1., 1.75, 0.),
            a + Vec3::Y * 1.75,
            rgb(0x573b38),
        );
    }
    fn building(
        &mut self,
        p: Vec3,
        kind: usize,
        col: Color,
        close: bool,
        sources: &mut ambience::Sources,
    ) {
        self.tower(p - Vec3::Y * 1.8, 5.1, 4.85, 2.2, 8, rgb(0xc3a779));
        let p = p + Vec3::Y * 0.46;
        if kind == 0 && close {
            sources.mills.push(village_art::mill_hub(p));
        }
        match kind {
            0..=2 => village_art::building(self, p, kind, close),
            _ => {
                self.house(p, 4.3, 3.7, rgb(0x414969));
                for x in [-3., 3.] {
                    let q = p + vec3(x, 0., 2.8);
                    self.tower(q, 1.4, 1.4, 5., 6, rgb(0xbdb9ac));
                    self.tower(q + Vec3::Y * 5., 1.6, 0., 2., 6, col)
                }
                self.tower(p, 0.18, 0.18, 10., 4, rgb(0x493121));
                let a = p + Vec3::Y * 10.;
                self.quad(
                    a,
                    a + Vec3::X * 3.,
                    a + vec3(3., -2., 0.),
                    a - Vec3::Y * 2.,
                    col,
                )
            }
        }
    }
}

#[cfg(test)]
mod art_tests {
    use super::*;
    #[test]
    fn ship_pose_remains_rigid_and_follows_the_swell() {
        for i in 0..120 {
            let t = i as f32 / 15.;
            let (p, tilt) = ship_pose(214., 143., t);
            assert!((0.13..0.77).contains(&p.y));
            let up = tilt * Vec3::Y;
            assert!(up.y > 0.99);
            let (near, _) = ship_pose(213.9, 143., t);
            let (far, _) = ship_pose(214.1, 143., t);
            let gradient = (far.y - near.y) / 0.2;
            assert!((gradient + 0.5 * up.x / up.y).abs() < 0.001);
        }
    }
    #[test]
    fn detailed_assets_fit_renderer_batches() {
        let heights = Heights(vec![2.; CW * CH]);
        let mut batch = Batch(vec![]);
        let p = coord(atlas().capitals[0]);
        batch.keep(p, team(1));
        let mut sources = ambience::Sources::default();
        hamlet::populate(&mut batch, 1, &heights, &[1, 1, 1, 0], true, &mut sources);
        assert!(!sources.chimneys.is_empty() && !sources.lamps.is_empty());
        assert!(sources
            .chimneys
            .iter()
            .chain(&sources.lamps)
            .all(|p| p.is_finite()));
        for k in 0..30 {
            infantry::guard(
                &mut batch,
                p,
                Vec3::Z,
                Vec3::X,
                team(1),
                infantry::Pose::at(0., k as f32, k % 2 == 0),
            );
        }
        for close in [true, false] {
            warship_art::draw(&mut batch, p, Vec3::Z, team(1), 0.4, close);
            merchant_art::cog(&mut batch, p, Vec3::Z, -Vec3::X, team(2), 0.7, close);
            batch.wake(p, Vec3::Z, 1.5);
        }
        assert!(batch.0.len() > 1);
        for mesh in batch.0 {
            assert!(mesh.vertices.len() < 32000 && mesh.indices.len() < 32000);
            assert!(mesh
                .indices
                .iter()
                .all(|&i| (i as usize) < mesh.vertices.len()));
            assert!(mesh
                .vertices
                .iter()
                .all(|v| v.position.is_finite() && v.normal.is_finite() && v.uv.is_finite()));
        }
    }
}
