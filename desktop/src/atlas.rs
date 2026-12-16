// Navigation and terrain share an immutable atlas. Ownership is independent
// for every tile inside each atlas cell; only that layer needs a full grid.
pub const SCALE: usize = 10;
pub const W: usize = CW * SCALE;
pub const H: usize = CH * SCALE;
pub const BASE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/world.bin"));
pub static MAP: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
    let mut map = vec![0; W * H];
    for (i, &v) in BASE.iter().enumerate() {
        if v != 255 {
            continue;
        }
        let start = i % CW * SCALE + i / CW * SCALE * W;
        for z in 0..SCALE {
            let row = start + z * W;
            map[row..row + SCALE].fill(255);
        }
    }
    for (id, &c) in CAPITALS.iter().enumerate() {
        for z in c / W - 31..=c / W + 31 {
            for x in c % W - 31..=c % W + 31 {
                let a = x as f32 - (c % W) as f32;
                let b = z as f32 - (c / W) as f32;
                let angle = a.atan2(b);
                if a.hypot(b * 1.08)
                    < 27. + 2. * (angle * 5. + id as f32).sin() + 1.6 * (angle * 3.).cos()
                {
                    assert_ne!(map[z * W + x], 255);
                    map[z * W + x] = id as u8 + 1;
                }
            }
        }
    }
    map
});
