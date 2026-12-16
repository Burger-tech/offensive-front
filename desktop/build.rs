use std::{env, fs, path::PathBuf};
const W: usize = 1440;
const H: usize = 900;
fn main() {
    println!("cargo:rerun-if-changed=../src/map.bin");
    println!("cargo:rerun-if-changed=../src/capitals.in");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = include_bytes!("../src/map.bin");
    let old: [usize; 14] = include!("../src/capitals.in");
    let capitals = old.map(|i| i % 960 * 3 / 2 + (i / 960 * 3 / 2) * W);
    let mut map = vec![255u8; W * H];
    for z in 12..H - 12 {
        for x in 12..W - 12 {
            let i = z * W + x;
            let a = x as f32;
            let b = z as f32;
            let dx = (b * 0.045).sin() * 6. + ((a + b) * 0.097).cos() * 3.;
            let dz = (a * 0.038).cos() * 7. + ((b - a) * 0.113).sin() * 3.;
            let sx = ((a + dx) / 1.5) as usize;
            let sz = ((b + dz) / 1.5) as usize;
            if source[sx + sz * 960] != 255 {
                map[i] = 0
            }
        }
    }
    // Outlying islands open distinct northern and southern expedition routes.
    for (x, z, rx, rz) in [
        (139, 410, 54, 65),
        (167, 472, 52, 32),
        (182, 159, 51, 42),
        (240, 133, 36, 28),
        (820, 86, 44, 34),
        (866, 63, 25, 18),
        (966, 814, 63, 40),
        (1040, 786, 39, 30),
        (1310, 655, 46, 52),
        (1332, 590, 24, 24),
        (623, 790, 52, 48),
    ] {
        for y in z - rz - 10..z + rz + 10 {
            for u in x - rx - 10..x + rx + 10 {
                let a = (u as f32 - x as f32) / rx as f32;
                let b = (y as f32 - z as f32) / rz as f32;
                if a * a + b * b
                    < 0.93 + 0.14 * (a * 7. + b * 8.).cos() + 0.1 * (a * 14. - b * 4.).sin()
                {
                    map[y * W + u] = 0
                }
            }
        }
    }
    let capitals = capitals.map(|i| i % W * 10 + 5 + (i / W * 10 + 5) * W * 10);
    fs::write(out.join("world.bin"), &map).unwrap();
    fs::write(out.join("geography.rs"),format!("pub const CW:usize={W};pub const CH:usize={H};pub const CAPITALS:[usize;14]={capitals:?};")).unwrap();
}
