use anyhow::{anyhow, Result};
use std::io::Write;
use log::{debug, info};
use rusb::{Context, DeviceHandle};
use std::time::Duration;

pub const VENDOR_ID: u16 = 0x2770;
pub const PRODUCT_ID: u16 = 0x9120;

pub const ID: u8 = 0xf0;
pub const CONFIG: u8 = 0x20;
pub const DATA: u8 = 0x30;
pub const CLEAR: u8 = 0xa0;
pub const CAPTURE: u8 = 0x61;

pub struct CameraPrivateLibrary {
    pub catalog: Vec<u8>,
    pub nb_entries: usize,
    pub last_fetched_entry: i32,
    pub last_fetched_data: Option<Vec<u8>>,
}

impl CameraPrivateLibrary {
    pub fn new() -> Self {
        Self {
            catalog: Vec::new(),
            nb_entries: 0,
            last_fetched_entry: -1,
            last_fetched_data: None,
        }
    }
}

pub struct MiniCamera {
    pub handle: DeviceHandle<Context>,
    pub private_lib: CameraPrivateLibrary,
}

impl MiniCamera {
    pub fn init(&mut self) -> Result<()> {
        debug!("Starting camera initialization");
        self.reset()?;
        debug!("Camera reset completed");
        debug!("Accessing ID register");
        self.access_reg(ID)?;
        debug!("Reading chip ID data");
        let mut id_data = [0u8; 4];
        self.read_data(&mut id_data, 4)?;
        debug!("Chip ID: {:02x} {:02x} {:02x} {:02x}", id_data[0], id_data[1], id_data[2], id_data[3]);
        self.reset()?;
        debug!("Reading camera catalog");
        self.access_reg(CONFIG)?;
        let mut catalog = vec![0u8; 0x4000];
        self.read_data(&mut catalog, 0x4000)?;
        debug!("Catalog read completed, resetting camera");
        self.reset()?;
        let mut entries = 0;
        for i in (0..0x4000).step_by(16) {
            if catalog[i] == 0 {
                break;
            }
            entries += 1;
        }
        debug!("Found {} entries in catalog", entries);
        self.private_lib.nb_entries = entries;
        if entries > 0 {
            catalog.resize(entries * 16, 0);
        }
        self.private_lib.catalog = catalog;
        self.private_lib.last_fetched_entry = -1;
        self.private_lib.last_fetched_data = None;
        debug!("Camera initialization completed successfully");
        Ok(())
    }

    pub fn new(handle: DeviceHandle<Context>) -> Self {
        Self {
            handle,
            private_lib: CameraPrivateLibrary::new(),
        }
    }

    pub fn write(&mut self, request: u8, value: u16, index: u16, data: &[u8]) -> Result<()> {
        let timeout = Duration::from_secs(5);
        self.handle.write_control(0x40, request, value, index, data, timeout)?;
        Ok(())
    }

    pub fn read(&mut self, request: u8, value: u16, index: u16, data: &mut [u8]) -> Result<usize> {
        let timeout = Duration::from_secs(5);
        let bytes_read = self.handle.read_control(0xc0, request, value, index, data, timeout)?;
        Ok(bytes_read)
    }

    pub fn read_data(&mut self, data: &mut [u8], size: usize) -> Result<()> {
        debug!("Sending read command for {} bytes", size);
        self.write(0x0c, 0x03, size as u16, &[0x00])?;
        debug!("Read command sent, starting bulk transfer");
        let timeout = Duration::from_secs(5);
        let bytes_read = self.handle.read_bulk(0x81, data, timeout)?;
        debug!("Bulk transfer completed: {} bytes read", bytes_read);
        if bytes_read != size {
            debug!("Warning: Expected {} bytes, got {} bytes", size, bytes_read);
        }
        Ok(())
    }

    pub fn access_reg(&mut self, reg: u8) -> Result<()> {
        self.write(0x0c, 0x06, reg as u16, &[0x00])?;
        let mut c = [0u8; 1];
        self.read(0x0c, 0x07, 0x00, &mut c)?;
        Ok(())
    }

    pub fn read_picture_data(&mut self, data: &mut [u8], size: usize) -> Result<()> {
        let remainder = size % 0x8000;
        let mut offset = 0;
        while offset + 0x8000 < size {
            self.read_data(&mut data[offset..offset + 0x8000], 0x8000)?;
            offset += 0x8000;
        }
        if remainder > 0 {
            self.read_data(&mut data[offset..offset + remainder], remainder)?;
        }
        self.write(0x0c, 0xc0, 0x00, &[0x00])?;
        Ok(())
    }

    pub fn reset(&mut self) -> Result<()> {
        self.access_reg(CLEAR)?;
        Ok(())
    }

    pub fn rewind(&mut self) -> Result<()> {
        debug!("Rewinding camera's data pointer");
        let mut dummy_buf = vec![0u8; 0x4000];
        self.access_reg(CONFIG)?;
        self.read_data(&mut dummy_buf, 0x4000)?;
        self.reset()?;
        self.access_reg(DATA)?;
        self.private_lib.last_fetched_entry = -1;
        self.private_lib.last_fetched_data = None;
        Ok(())
    }

    pub fn delete_all(&mut self) -> Result<()> {
        if self.private_lib.catalog.len() > 2 && self.private_lib.catalog[2] == 0xd0 {
            info!("Deleting all photos on camera");
            self.access_reg(CAPTURE)?;
            self.reset()?;
            Ok(())
        } else {
            Err(anyhow!("Delete all not supported on this camera"))
        }
    }

    pub fn get_picture_width(&self, entry: usize) -> usize {
        if entry >= self.private_lib.nb_entries {
            return 352;
        }
        let entry_data = &self.private_lib.catalog[entry * 16..];
        match entry_data[0] {
            0x41 | 0x52 | 0x61 => 352,
            0x42 | 0x62 | 0x72 => 176,
            _ => {
                debug!("Unknown width setting: 0x{:02x}, defaulting to 352", entry_data[0]);
                352
            }
        }
    }

    pub fn is_clip(&self, entry: usize) -> bool {
        if entry >= self.private_lib.nb_entries {
            return false;
        }
        let entry_data = &self.private_lib.catalog[entry * 16..];
        match entry_data[0] {
            0x52 | 0x53 | 0x72 => true,
            _ => false,
        }
    }

    pub fn get_num_frames(&self, entry: usize) -> usize {
        if self.is_clip(entry) && entry < self.private_lib.nb_entries {
            self.private_lib.catalog[entry * 16 + 7] as usize
        } else {
            1
        }
    }

    pub fn preprocess(&self, data: &mut [u8], width: usize, height: usize, _comp_ratio: usize, is_in_clip: bool) -> Result<()> {
        let b = width * height;
        debug!("Running preprocess");
        if !is_in_clip {
            for i in 0..b/2 {
                data.swap(i, b - 1 - i);
            }
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub fn get_catalog(&mut self) -> Result<()> {
        self.init()
    }

    pub fn count_photos(&self) -> usize {
        self.private_lib.nb_entries
    }

    pub fn get_photo_info(&self, photo_num: usize) -> Result<(usize, usize, usize, bool)> {
        if photo_num >= self.private_lib.nb_entries {
            return Err(anyhow!("Photo {} not found", photo_num));
        }
        let entry_data = &self.private_lib.catalog[photo_num * 16..photo_num * 16 + 16];
        let size = u32::from_le_bytes([entry_data[0], entry_data[1], entry_data[2], entry_data[3]]) as usize;
        let width = self.get_picture_width(photo_num);
        let comp_ratio = 1;
        let is_clip = self.is_clip(photo_num);
        let height = if width == 176 { 144 } else { 288 };
        let data_size = width * height;
        Ok((size, data_size, comp_ratio, is_clip))
    }

    pub fn download_photo(&mut self, photo_num: usize) -> Result<Vec<u8>> {
        let (_, data_size, _, _) = self.get_photo_info(photo_num)?;
        if self.private_lib.last_fetched_entry != photo_num as i32 - 1 {
            self.rewind()?;
            for i in 0..photo_num {
                let (_, skip_size, _, _) = self.get_photo_info(i)?;
                let mut dummy_data = vec![0u8; skip_size];
                self.read_picture_data(&mut dummy_data, skip_size)?;
            }
        }
        self.access_reg(DATA)?;
        let mut photo_data = vec![0u8; data_size];
        self.read_picture_data(&mut photo_data, data_size)?;
        self.private_lib.last_fetched_entry = photo_num as i32;
        Ok(photo_data)
    }

    #[allow(dead_code)]
    pub fn capture_preview(&mut self) -> Result<Vec<u8>> {
        let width = 352;
        let height = 288;
        let data_size = width * height;
        self.access_reg(CAPTURE)?;
        self.read_picture_data(&mut vec![0u8; data_size], data_size)?;
        let preview_data = vec![0u8; data_size];
        let mut processed_data = vec![0u8; data_size];
        self.preprocess(&mut processed_data, width, height, 1, false)?;
        self.reset()?;
        self.access_reg(CAPTURE)?;
        self.reset()?;
        Ok(preview_data)
    }

    pub fn raw_to_rgb(&self, raw_data: &[u8], width: usize, height: usize, is_in_clip: bool) -> Result<Vec<u8>> {
        let mut bayer = raw_data.to_vec();
        self.preprocess(&mut bayer, width, height, 1, is_in_clip)?;
        let mut rgb = crate::image::demosaic_rggb(&bayer, width, height);
        let gamma = 0.55;
        crate::image::apply_gamma_correction(&mut rgb, gamma);
        Ok(rgb)
    }

    pub fn download_clip_as_avi(&mut self, photo_num: usize, output_path: &std::path::Path) -> Result<()> {
        let num_frames = self.get_num_frames(photo_num);
        let width = self.get_picture_width(photo_num);
        let height = if width == 176 { 144 } else { 288 };
        info!("Downloading clip {} with {} frames at {}x{}", photo_num + 1, num_frames, width, height);
        if self.private_lib.last_fetched_entry != photo_num as i32 - 1 {
            self.rewind()?;
            for i in 0..photo_num {
                let (_, skip_size, _, _) = self.get_photo_info(i)?;
                let mut dummy_data = vec![0u8; skip_size];
                self.read_picture_data(&mut dummy_data, skip_size)?;
            }
        }
        self.access_reg(DATA)?;
        let frame_size = width * height;
        let fps = 10;
        let mut avi_data = crate::avi::create_avi_header_mjpg(width as u32, height as u32, fps, num_frames as u32)?;
        let header_size = avi_data.len();
        let mut movie_data_size = 0u32;
        let mut frame_index = Vec::new();
        for frame_idx in 0..num_frames {
            debug!("Processing frame {} of {}", frame_idx + 1, num_frames);
            let chunk_offset = movie_data_size + 4;
            let mut frame_data = vec![0u8; frame_size];
            self.read_picture_data(&mut frame_data, frame_size)?;
            let rgb_data = self.raw_to_rgb(&frame_data, width, height, true)?;
            let mut jpeg_buf = Vec::new();
            let encoder = jpeg_encoder::Encoder::new(&mut jpeg_buf, 80);
            encoder.encode(&rgb_data, width as u16, height as u16, jpeg_encoder::ColorType::Rgb)?;
            avi_data.extend_from_slice(b"00dc");
            let frame_chunk_size = jpeg_buf.len() as u32;
            avi_data.write_all(&frame_chunk_size.to_le_bytes())?;
            avi_data.extend_from_slice(&jpeg_buf);
            if jpeg_buf.len() % 2 == 1 {
                avi_data.push(0);
                movie_data_size += 1;
            }
            frame_index.push((chunk_offset, frame_chunk_size));
            movie_data_size += 8 + frame_chunk_size;
        }
        let index_data = crate::avi::create_avi_index_mjpg(&frame_index)?;
        avi_data.extend_from_slice(&index_data);
        let total_size = (avi_data.len() - 8) as u32;
        avi_data[4..8].copy_from_slice(&total_size.to_le_bytes());
        let movi_list_size = movie_data_size + 4;
        let movi_size_offset = header_size - 8;
        avi_data[movi_size_offset..movi_size_offset + 4].copy_from_slice(&movi_list_size.to_le_bytes());
        let mut file = std::fs::File::create(output_path)?;
        file.write_all(&avi_data)?;
        self.private_lib.last_fetched_entry = photo_num as i32;
        Ok(())
    }
}
