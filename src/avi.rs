
use anyhow::Result;
use std::io::Write;

pub fn create_avi_header_mjpg(width: u32, height: u32, fps: u32, frame_count: u32) -> Result<Vec<u8>> {
    let mut header = Vec::new();
    header.write_all(b"RIFF")?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(b"AVI ")?;
    header.write_all(b"LIST")?;
    header.write_all(&192u32.to_le_bytes())?;
    header.write_all(b"hdrl")?;
    header.write_all(b"avih")?;
    header.write_all(&56u32.to_le_bytes())?;
    header.write_all(&(1000000 / fps).to_le_bytes())?;
    header.write_all(&(width * height * 3 * fps).to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0x10u32.to_le_bytes())?;
    header.write_all(&frame_count.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&1u32.to_le_bytes())?;
    header.write_all(&(width * height * 3).to_le_bytes())?;
    header.write_all(&width.to_le_bytes())?;
    header.write_all(&height.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(b"LIST")?;
    header.write_all(&116u32.to_le_bytes())?;
    header.write_all(b"strl")?;
    header.write_all(b"strh")?;
    header.write_all(&56u32.to_le_bytes())?;
    header.write_all(b"vids")?;
    header.write_all(b"MJPG")?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0u16.to_le_bytes())?;
    header.write_all(&0u16.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&1u32.to_le_bytes())?;
    header.write_all(&fps.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&frame_count.to_le_bytes())?;
    header.write_all(&(width * height * 3).to_le_bytes())?;
    header.write_all(&10000u32.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0u16.to_le_bytes())?;
    header.write_all(&0u16.to_le_bytes())?;
    header.write_all(&(width as u16).to_le_bytes())?;
    header.write_all(&(height as u16).to_le_bytes())?;
    header.write_all(b"strf")?;
    header.write_all(&40u32.to_le_bytes())?;
    header.write_all(&40u32.to_le_bytes())?;
    header.write_all(&width.to_le_bytes())?;
    header.write_all(&height.to_le_bytes())?;
    header.write_all(&1u16.to_le_bytes())?;
    header.write_all(&24u16.to_le_bytes())?;
    header.write_all(b"MJPG")?;
    header.write_all(&[0u8; 4])?;
    header.write_all(&(width * height * 3).to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(b"LIST")?;
    header.write_all(&0u32.to_le_bytes())?;
    header.write_all(b"movi")?;
    Ok(header)
}

pub fn create_avi_index_mjpg(frame_index: &[(u32, u32)]) -> Result<Vec<u8>> {
    let mut index = Vec::new();
    index.write_all(b"idx1")?;
    let index_size = frame_index.len() * 16;
    index.write_all(&(index_size as u32).to_le_bytes())?;
    for &(offset, size) in frame_index {
        index.write_all(b"00dc")?;
        index.write_all(&0x10u32.to_le_bytes())?;
        index.write_all(&offset.to_le_bytes())?;
        index.write_all(&size.to_le_bytes())?;
    }
    Ok(index)
}
