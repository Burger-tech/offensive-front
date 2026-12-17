// The legacy 2D server has a single baked map.
pub const W: usize = 960;
pub const SCALE: usize = 1;
pub const CW: usize = W;
pub const TILES: usize = include_bytes!("map.bin").len();
pub const CELLS: usize = TILES;
pub struct Atlas {
    pub base: &'static [u8],
    pub map: &'static [u8],
    pub capitals: [usize; 14],
    pub rivers: std::sync::OnceLock<std::sync::Arc<crate::game::Rivers>>,
}
pub fn atlas() -> &'static Atlas {
    static BAKED: Atlas = Atlas {
        base: include_bytes!("map.bin"),
        map: include_bytes!("map.bin"),
        capitals: include!("capitals.in"),
        rivers: std::sync::OnceLock::new(),
    };
    &BAKED
}
impl Atlas {
    pub fn small_islands(&self) -> bool {
        false
    }
}
