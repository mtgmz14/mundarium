//! Everything that turns the world into a picture.
mod afar;
pub mod airships;
pub mod bridges;
pub mod cabinet;
pub mod cam;
pub mod env;
pub mod fx;
pub mod gpu;
pub mod ground;
mod homes;
pub mod lamps;
pub mod mesh;
pub mod models;
pub mod noise;
pub mod scene;
pub mod streets;
pub mod shells;
pub mod trains;
pub mod walls;
pub mod whales;
pub mod wonders;
pub mod soft;

/// A map laid over the land, one colour for every cell. The fourth value tells how much of the land it hides. With `lines` it
/// tells how far inside a country a cell lies: borders run where it is a half, and the painter draws a line along them.
#[derive(Clone, Default, PartialEq)]
pub struct Overlay { pub px: Vec<[u8; 4]>, pub lines: bool }
/// How much of the land the colour of its country hides, how much dusk lies on nobody's land, and how much a border hides. The
/// shader has the same numbers.
pub const REALM: [f32; 3] = [0.86, 0.46, 1.30];
