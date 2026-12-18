//! Close-range civilian scenery. All placements are deterministic and do not
//! allocate game tiles, change production or count as strategic buildings.
use super::*;
const OAK: u32 = 0x6b492c;
const IRON: u32 = 0x424144;

pub(super) fn beam(b: &mut Batch, a: Vec3, end: Vec3, r: f32, wood: Color) {
    let dir = (end - a).normalize();
    let across = dir.cross(Vec3::Y).normalize_or(Vec3::X) * r;
    let up = dir.cross(across);
    let corners = [across + up, up - across, -across - up, across - up];
    for i in 0..4 {
        let (c, d) = (corners[i], corners[(i + 1) % 4]);
        b.quad(a + c, end + c, end + d, a + d, wood);
    }
    b.quad(
        end + corners[0],
        end + corners[1],
        end + corners[2],
        end + corners[3],
        wood,
    );
}
pub(super) fn barrel(b: &mut Batch, p: Vec3) {
    let wood = rgb(0x986337);
    b.tower(p, 0.34, 0.42, 0.54, 12, wood);
    b.tower(p + Vec3::Y * 0.54, 0.42, 0.34, 0.54, 12, wood);
    for h in [0.12, 0.47, 0.91] {
        let r = 0.43 - (h - 0.51f32).abs() * 0.145;
        b.tower(p + Vec3::Y * h, r, r, 0.055, 12, rgb(IRON));
    }
}
pub(super) fn lantern(b: &mut Batch, p: Vec3) {
    let metal = rgb(IRON);
    let arm = Vec3::X * 0.57;
    let top = p + Vec3::Y * 3.25;
    beam(b, p - Vec3::Y * 0.2, top, 0.085, rgb(OAK));
    beam(b, top - arm * 0.3, top + arm * 1.18, 0.065, rgb(OAK));
    beam(b, top - Vec3::Y * 0.56, top + arm * 0.76, 0.047, rgb(OAK));
    let lamp = top + arm - Vec3::Y * 0.92;
    b.tower(lamp, 0.18, 0.24, 0.5, 8, luminous(0xf1b45d));
    b.tower(lamp, 0.24, 0.19, 0.08, 8, metal);
    b.tower(lamp + Vec3::Y * 0.5, 0.31, 0.045, 0.24, 8, metal);
    beam(b, lamp + Vec3::Y * 0.74, top + arm, 0.025, metal);
    for side in [-1., 1.] {
        beam(
            b,
            lamp + Vec3::X * side * 0.18,
            lamp + vec3(side * 0.24, 0.5, 0.),
            0.025,
            metal,
        );
    }
}

fn tuft(b: &mut Batch, p: Vec3, k: i32, size: f32, meadow: bool) {
    let mark = b.mark();
    let h = (0.22 + hash(k, 53) * 0.59) * size;
    let c = shade(
        rgb(if hash(k, 4) > 0.74 {
            0xb6a054
        } else {
            0x768337
        }),
        0.57 + hash(k, 9) * 0.69,
    );
    for j in 0..6 {
        let angle = hash(k, j + 11) * std::f32::consts::TAU;
        let dir = vec3(angle.cos(), 0., angle.sin());
        let root = p + dir * hash(k, j) * 0.38;
        let side = dir.cross(Vec3::Y) * 0.065;
        b.tri(
            root - side,
            root + side,
            root + dir * h * 0.41 + Vec3::Y * h * (0.6 + hash(j, k) * 0.6),
            c,
        );
    }
    let mut i = 0;
    for (j, m) in b.0.iter_mut().enumerate().skip(mark.0) {
        for v in &mut m.vertices[if j == mark.0 { mark.1 } else { 0 }..] {
            v.normal.w = if meadow { 6. } else { 5. };
            v.uv.x = v.position.y - p.y;
            v.uv.y = if i % 3 == 2 { 1. } else { 0. };
            i += 1;
        }
    }
}

// Match the terrain's two triangle planes, not the coarser simulation height.
fn surface(heights: &Heights, p: Vec3) -> Vec3 {
    let i = cell(tile(p));
    if i < CW + 1 || i + CW + 1 >= heights.0.len() {
        return p.with_y(heights.0[i]);
    }
    let corner = |c: usize| {
        ((heights.0[c] + heights.0[c - 1] + heights.0[c - CW] + heights.0[c - CW - 1]) * 0.25)
            .max(0.16)
    };
    let (x, z) = ((p.x / SCALE as f32).fract(), (p.z / SCALE as f32).fract());
    let middle = if x > z { i + 1 } else { i + CW };
    p.with_y(
        corner(i) * (1. - x.max(z))
            + corner(middle) * (x - z).abs()
            + corner(i + CW + 1) * x.min(z),
    )
}

pub(super) fn populate(
    b: &mut Batch,
    id: usize,
    heights: &Heights,
    build: &[i64; 4],
    full: bool,
    sources: &mut ambience::Sources,
) {
    let center = coord(atlas().capitals[id - 1]);
    let ground = |x, z| surface(heights, center + vec3(x, 0., z));
    let occupied: Vec<_> = build
        .iter()
        .enumerate()
        .flat_map(|(kind, &n)| {
            (0..n.clamp(0, 128) as usize).map(move |i| building_pos(id, kind, i))
        })
        .collect();
    let clear = |p: Vec3, r: f32| {
        atlas().base[cell(tile(p))] != 255
            && occupied
                .iter()
                .all(|q| q.distance_squared(p.with_y(0.)) > r * r)
    };
    for side in [-1., 1.] {
        for j in 0..9 {
            let z = 17. + j as f32 * 2.3;
            let post = |t: f32| ground(side * (4.3 + 0.38 * (t * 0.38).sin()), t);
            let p = post(z);
            if !clear(p, 5.5) {
                continue;
            }
            beam(b, p - Vec3::Y * 0.12, p + Vec3::Y * 1.14, 0.075, rgb(OAK));
            if j == 8 || j == 3 || !clear(post(z + 2.3), 5.5) {
                continue;
            }
            for h in [0.43, 0.89] {
                let y = Vec3::Y * h;
                beam(b, p + y, post(z + 2.3) + y, 0.056, rgb(0x886244));
            }
        }
        for (x, z) in [(2.64, 12.6), (3.72, 23.), (3.91, 34.)] {
            let p = ground(side * x, z);
            if clear(p, 4.8) {
                lantern(b, p);
                sources.lamps.push(p + vec3(0.57, 2.58, 0.));
            }
        }
        for i in 0..4 {
            barrel(
                b,
                ground(side * (4.4 + (i % 2) as f32), 12. + (i / 2) as f32),
            );
        }
    }
    let mut lots: Vec<Vec3> = vec![];
    for j in 0..54 {
        let angle = j as f32 * 2.399963 + (hash(j as i32, id as i32) - 0.5) * 0.14;
        let (x, z) = angle.sin_cos();
        // Place houses in the space between the citadel and the original
        // boundary; strategic districts take priority as they are built.
        let radius = 16.8 + hash(j as i32, 51) * 6.8;
        let p = ground(x * radius, z * radius);
        if !clear(p, 7.4)
            || (p.z > center.z && x.abs() < 0.34)
            || lots.iter().any(|q| q.distance_squared(p) < 27.)
        {
            continue;
        }
        if atlas().map[tile(p)] != id as u8 {
            continue;
        }
        lots.push(p);
        sources.shade.push((p, 5.1));
        let roof = rgb([0xb44a26, 0x984329, 0xd96633, 0x6f5244, 0x375678][j % 5]);
        let h = 2.7 + hash(j as i32, id as i32) * 2.1;
        let start = b.mark();
        let yaw =
            Quat::from_rotation_y(angle + std::f32::consts::PI + (hash(7, j as i32) - 0.5) * 0.56);
        let width = 1.43 + hash(1, j as i32) * 0.59;
        if full && hash(17, j as i32) < 0.45 {
            sources
                .chimneys
                .push(p + yaw * vec3(-0.56, h + width * 1.12 + 0.46, -0.55));
        }
        village_art::cottage(
            b,
            p - Vec3::Y * 0.26,
            width,
            1.86 + hash(2, j as i32) * 0.64,
            h,
            roof,
            full,
        );
        b.rotate_since(start, p, yaw);
        if full && j % 2 == 0 {
            barrel(b, p + vec3(1.97, 0., 0.6));
        }
    }
    // Broken bands of shelter trees and understory frame the fields. Leave
    // the approach and all existing districts unobstructed.
    for j in 0..168 {
        let k = j + id as i32 * 97;
        let a = hash(k, 14) * std::f32::consts::TAU;
        let r = 41. + hash(k, 15) * 49.;
        let p = ground(a.sin() * r, a.cos() * r);
        if (p.z > center.z && a.sin().abs() < 0.44)
            || !clear(p, 7.)
            || hash((p.x / 17.) as i32, (p.z / 17.) as i32) < 0.27
        {
            continue;
        }
        if lots.iter().any(|q| q.distance_squared(p) < 28.) {
            continue;
        }
        let h = 6. + hash(k, 16) * 10.;
        sources.shade.push((p, h * 0.52));
        b.pine(p, h, hash(k, 17));
    }
    // Smaller orchard trees break up the roofs and soften the edge of the street.
    for j in 0..44 {
        let a = j as f32 * 2.399963;
        let r = 24. + hash(j, 53) * 16.;
        let p = ground(r * a.sin(), r * a.cos());
        if !clear(p, 6.)
            || (p.z > center.z && a.sin().abs() < 0.42)
            || lots.iter().any(|q| q.distance_squared(p) < 21.)
        {
            continue;
        }
        sources.shade.push((p, 3.5));
        sources.orchard.push(p);
        b.pine(p, 4. + hash(j, 21) * 4., 0.76 + hash(j, 18) * 0.23);
    }
    if !full {
        return;
    }
    for j in 0..3600 {
        let k = j + id as i32 * 7919;
        let (x, z) = (hash(k, 1) * 100. - 50., hash(k, 2) * 100. - 50.);
        let r = x.hypot(z);
        if r < 15.7
            || (z > 0. && (x - ((z - 10.) * 0.35).sin()).abs() < 2.1)
            || noise(x, z, 4.) < 0.45
        {
            continue;
        }
        let p = ground(x, z);
        if clear(p, 4.85) {
            tuft(b, p - Vec3::Y * 0.052, k, 1., false)
        }
    }
}

// The field is snapped to a world grid, not the view. Rebuilding it never
// reseeds a patch which is still visible. Avoid roads, plots and steep slopes.
pub(super) fn meadow(world: &World, center: IVec2) -> Batch {
    let mut batch = Batch(vec![]);
    let terrain = atlas();
    let streams = rivers();
    let Some((ox, oz)) = world.origin else {
        return batch;
    };
    let capitals: Vec<_> = terrain
        .capitals
        .iter()
        .map(|&i| coord(i))
        .filter(|c| (c.xz() - center.as_vec2()).length_squared() < 260. * 260.)
        .collect();
    for dz in -38..38 {
        for dx in -38..38 {
            let (x, z) = (center.x + dx * 2, center.y + dz * 2);
            if x < 12 || z < 12 || x >= W as i32 - 12 || z >= H as i32 - 12 {
                continue;
            }
            let seed = x + z * W as i32;
            let p = vec3(
                x as f32 + hash(seed, 57) * 2.,
                0.,
                z as f32 + hash(seed, 61) * 2.,
            );
            let i = tile(p);
            let at = cell(i);
            if terrain.base[at] == 255 || streams.strength[at] > 75 || world.heights.0[at] > 13. {
                continue;
            }
            let u = (i % W).wrapping_sub(ox);
            let v = (i / W).wrapping_sub(oz);
            if u >= DETAIL || v >= DETAIL || world.local[(v * DETAIL + u) * 4 + 3] != 0 {
                continue;
            }
            if capitals.iter().any(|&c| c.distance_squared(p) < 54. * 54.) {
                continue;
            }
            let bank = streams.strength[at] > 12;
            let patch = noise(p.x, p.z, 8.);
            if !bank && patch < 0.48 + hash(seed, 82) * 0.3 {
                continue;
            }
            let p = surface(&world.heights, p);
            if p.y < 0.3 {
                continue;
            }
            let size = if bank { 1.9 } else { 0.8 + 0.55 * patch };
            tuft(&mut batch, p - Vec3::Y * 0.06, seed, size, true);
        }
    }
    batch
}
