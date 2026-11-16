//! Zero-copy J2VI v1 pack reader.
//!
//! Format (all integers little-endian):
//! - header 44 bytes: magic `J2VI`, version u16, flags u16, set_count u16,
//!   variant_count u16, icon_count u32, alias_count u32, viewbox_count u32,
//!   strings_off u32, index_off u32, alias_off u32, body_off u32, total_len u32
//! - viewBox table at 44: `viewbox_count × (u8 len + bytes)`
//! - strings at strings_off..index_off (concatenated UTF-8)
//! - icon index at index_off..alias_off: `icon_count × 24 bytes`
//!   (`<BBBBIHIHII`: set u8, variant u8, style u8, viewbox u8, name_off u32,
//!   name_len u16, body_off u32 (relative to bodies start), body_len u16,
//!   brand_rgb u32, flags u32)
//! - alias index at alias_off..body_off: `alias_count × 12 bytes`
//!   (`<IHIBB`: alias_off u32 (relative to strings start), alias_len u16,
//!   icon_index u32, weight u8, reserved u8)
//! - bodies at body_off..total_len (concatenated inner SVG markup)

use crate::error::IconError;

pub const PACK_BYTES: &[u8] = include_bytes!("../data/icons.pack");

pub const SETS: &[&str] = &["lucide", "tabler", "simple", "material"];
pub const VARIANTS: &[&str] = &["outline", "filled", "brand", "outlined", "rounded", "sharp"];

#[derive(Debug, Clone, Copy)]
pub struct IconRecord {
    pub set_id: u8,
    pub variant_id: u8,
    pub style: u8,
    pub viewbox_id: u8,
    pub name: &'static str,
    pub body: &'static str,
    pub brand_rgb: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct AliasRecord {
    pub alias: &'static str,
    pub icon_index: usize,
    pub weight: u8,
}

pub struct Pack {
    pub viewboxes: Vec<&'static str>,
    pub icons: Vec<IconRecord>,
    pub aliases: Vec<AliasRecord>,
}

fn le_u16(b: &[u8], off: usize) -> Result<u16, IconError> {
    b.get(off..off + 2)
        .and_then(|s| <[u8; 2]>::try_from(s).ok())
        .map(u16::from_le_bytes)
        .ok_or(IconError::CorruptPack("truncated u16"))
}

fn le_u32(b: &[u8], off: usize) -> Result<u32, IconError> {
    b.get(off..off + 4)
        .and_then(|s| <[u8; 4]>::try_from(s).ok())
        .map(u32::from_le_bytes)
        .ok_or(IconError::CorruptPack("truncated u32"))
}

fn static_str(bytes: &'static [u8], off: usize, len: usize) -> Result<&'static str, IconError> {
    let slice = bytes
        .get(off..off + len)
        .ok_or(IconError::CorruptPack("string out of bounds"))?;
    std::str::from_utf8(slice).map_err(|_| IconError::CorruptPack("invalid utf-8 in pack"))
}

pub fn parse(bytes: &'static [u8]) -> Result<Pack, IconError> {
    if bytes.len() < 44 {
        return Err(IconError::CorruptPack("pack smaller than header"));
    }
    if &bytes[0..4] != b"J2VI" {
        return Err(IconError::CorruptPack("bad magic"));
    }
    let version = le_u16(bytes, 4)?;
    if version != 1 {
        return Err(IconError::CorruptPack("unsupported version"));
    }
    let icon_count = le_u32(bytes, 12)? as usize;
    let alias_count = le_u32(bytes, 16)? as usize;
    let viewbox_count = le_u32(bytes, 20)? as usize;
    let strings_off = le_u32(bytes, 24)? as usize;
    let index_off = le_u32(bytes, 28)? as usize;
    let alias_off = le_u32(bytes, 32)? as usize;
    let body_off = le_u32(bytes, 36)? as usize;
    let total_len = le_u32(bytes, 40)? as usize;

    if total_len != bytes.len() {
        return Err(IconError::CorruptPack("total_len mismatch"));
    }
    if !(44 <= strings_off && strings_off <= index_off && index_off <= alias_off && alias_off <= body_off && body_off <= total_len) {
        return Err(IconError::CorruptPack("bad section offsets"));
    }
    if viewbox_count > 16 {
        return Err(IconError::CorruptPack("too many viewboxes"));
    }

    // ViewBox table immediately after header.
    let mut viewboxes: Vec<&'static str> = Vec::with_capacity(viewbox_count);
    let mut cursor = 44usize;
    for _ in 0..viewbox_count {
        let len = *bytes.get(cursor).ok_or(IconError::CorruptPack("truncated viewbox"))? as usize;
        cursor += 1;
        let s = static_str(bytes, cursor, len)?;
        viewboxes.push(s);
        cursor += len;
    }
    if cursor != strings_off {
        return Err(IconError::CorruptPack("viewbox table length mismatch"));
    }

    let strings_len = index_off - strings_off;
    let index_len = alias_off - index_off;
    let alias_len = body_off - alias_off;
    if index_len != icon_count * 24 {
        return Err(IconError::CorruptPack("index length mismatch"));
    }
    if alias_len != alias_count * 12 {
        return Err(IconError::CorruptPack("alias length mismatch"));
    }
    let _ = strings_len;

    let mut icons = Vec::with_capacity(icon_count);
    for i in 0..icon_count {
        let base = index_off + i * 24;
        let rec = bytes
            .get(base..base + 24)
            .ok_or(IconError::CorruptPack("truncated icon record"))?;
        let set_id = rec[0];
        let variant_id = rec[1];
        let style = rec[2];
        let viewbox_id = rec[3];
        let name_off = u32::from_le_bytes([rec[4], rec[5], rec[6], rec[7]]) as usize;
        let name_len = u16::from_le_bytes([rec[8], rec[9]]) as usize;
        let body_rel = u32::from_le_bytes([rec[10], rec[11], rec[12], rec[13]]) as usize;
        let body_len = u16::from_le_bytes([rec[14], rec[15]]) as usize;
        let brand_rgb = u32::from_le_bytes([rec[16], rec[17], rec[18], rec[19]]);
        if (set_id as usize) >= SETS.len() || (variant_id as usize) >= VARIANTS.len() {
            return Err(IconError::CorruptPack("bad set/variant id"));
        }
        if (viewbox_id as usize) >= viewboxes.len() {
            return Err(IconError::CorruptPack("bad viewbox id"));
        }
        let name = static_str(bytes, strings_off + name_off, name_len)?;
        let body = static_str(bytes, body_off + body_rel, body_len)?;
        icons.push(IconRecord {
            set_id,
            variant_id,
            style,
            viewbox_id,
            name,
            body,
            brand_rgb,
        });
    }

    let mut aliases = Vec::with_capacity(alias_count);
    for i in 0..alias_count {
        let base = alias_off + i * 12;
        let rec = bytes
            .get(base..base + 12)
            .ok_or(IconError::CorruptPack("truncated alias record"))?;
        let alias_off_rel = u32::from_le_bytes([rec[0], rec[1], rec[2], rec[3]]) as usize;
        let alias_len = u16::from_le_bytes([rec[4], rec[5]]) as usize;
        let icon_index = u32::from_le_bytes([rec[6], rec[7], rec[8], rec[9]]) as usize;
        let weight = rec[10];
        if icon_index >= icon_count {
            return Err(IconError::CorruptPack("alias icon index out of range"));
        }
        let alias = static_str(bytes, strings_off + alias_off_rel, alias_len)?;
        aliases.push(AliasRecord {
            alias,
            icon_index,
            weight,
        });
    }

    Ok(Pack { viewboxes, icons, aliases })
}
