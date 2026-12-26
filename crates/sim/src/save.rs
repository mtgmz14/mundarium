//! Saved worlds. Layout: magic, format version, length and content of a small header, then the compressed world with
//! a checksum. The header can be read alone, so a list of saves does not have to unpack whole worlds.
use crate::util::Fnv;
use crate::world::World;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

const MAGIC: [u8; 4] = *b"MUND";
/// Raised whenever the stored data changes shape; [`read`] knows how to open every version up to this one.
pub const VERSION: u32 = 4;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Header {
    pub name: String,
    pub year: u32,
    pub people: u32,
    pub towns: u32,
    pub states: u32,
    pub seed: u64,
    pub epoch: u8,
    pub size: u16,
    /// Seconds since 1970, given by the caller because the simulation knows no wall clock.
    pub saved_at: u64,
    pub auto: bool,
    /// Small picture, RGB.
    pub thumb: (u16, u16, Vec<u8>),
}

#[derive(Debug)]
pub enum SaveError { Io(io::Error), NotASave, TooNew(u32), Broken }
impl From<io::Error> for SaveError { fn from(e: io::Error) -> Self { SaveError::Io(e) } }
impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self { SaveError::Io(e) => write!(f, "{e}"), SaveError::NotASave => write!(f, "not a Mundarium save"), SaveError::TooNew(v) => write!(f, "saved by a newer version of the game (format {v})"), SaveError::Broken => write!(f, "the file is damaged") }
    }
}

fn sum(b: &[u8]) -> u64 { let mut f = Fnv::default(); f.bytes(b); f.0 }

pub fn header_of(w: &World) -> Header {
    Header { name: w.cfg.name.clone(), year: w.year(), people: w.people.len() as u32, towns: w.towns.len() as u32, states: w.states.len() as u32, seed: w.cfg.map.seed, epoch: w.best_epoch, size: w.map.w as u16, ..Default::default() }
}
pub fn write(w: &World, header: &Header, out: &mut impl Write) -> Result<(), SaveError> {
    let head = postcard::to_stdvec(header).map_err(|_| SaveError::Broken)?;
    let body = lz4_flex::compress_prepend_size(&postcard::to_stdvec(w).map_err(|_| SaveError::Broken)?);
    out.write_all(&MAGIC)?;
    out.write_all(&VERSION.to_le_bytes())?;
    out.write_all(&(head.len() as u32).to_le_bytes())?;
    out.write_all(&head)?;
    out.write_all(&(body.len() as u64).to_le_bytes())?;
    out.write_all(&sum(&body).to_le_bytes())?;
    out.write_all(&body)?;
    Ok(())
}
pub fn read_header(r: &mut impl Read) -> Result<Header, SaveError> { Ok(head(r)?.1) }
fn head(r: &mut impl Read) -> Result<(u32, Header), SaveError> {
    let mut b = [0u8; 4];
    r.read_exact(&mut b).map_err(|_| SaveError::NotASave)?;
    if b != MAGIC { return Err(SaveError::NotASave); }
    r.read_exact(&mut b)?;
    let version = u32::from_le_bytes(b);
    if version > VERSION { return Err(SaveError::TooNew(version)); }
    r.read_exact(&mut b)?;
    let n = u32::from_le_bytes(b) as usize;
    if n > 8 << 20 { return Err(SaveError::Broken); }
    let mut h = vec![0; n];
    r.read_exact(&mut h).map_err(|_| SaveError::Broken)?;
    Ok((version, postcard::from_bytes(&h).map_err(|_| SaveError::Broken)?))
}
pub fn read(r: &mut impl Read) -> Result<(Header, World), SaveError> {
    let (version, header) = head(r)?;
    let mut b = [0u8; 8];
    r.read_exact(&mut b).map_err(|_| SaveError::Broken)?;
    let n = u64::from_le_bytes(b) as usize;
    if n > 1 << 30 { return Err(SaveError::Broken); }
    r.read_exact(&mut b).map_err(|_| SaveError::Broken)?;
    let want = u64::from_le_bytes(b);
    let mut body = Vec::new();
    r.take(n as u64).read_to_end(&mut body)?;
    if body.len() != n || sum(&body) != want { return Err(SaveError::Broken); }
    let mut raw = lz4_flex::decompress_size_prepended(&body).map_err(|_| SaveError::Broken)?;
    // Older worlds are converted here before they are used. The first format ended before the memory of the world, the second
    // one before the railways, the third before the airships.
    if version < 2 { raw.extend(postcard::to_stdvec(&crate::lore::Lore::default()).map_err(|_| SaveError::Broken)?); }
    if version < 3 { raw.extend(postcard::to_stdvec(&crate::rail::Rails::default()).map_err(|_| SaveError::Broken)?); }
    if version < 4 { raw.extend(postcard::to_stdvec(&crate::air::Fleet::default()).map_err(|_| SaveError::Broken)?); }
    let mut w: World = postcard::from_bytes(&raw).map_err(|_| SaveError::Broken)?;
    w.after_load();
    if version < 2 { w.recall(); }
    Ok((header, w))
}
