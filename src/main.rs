use anyhow::{anyhow, Result};
use clap::{Arg, Command};
use log::info;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use jpeg_encoder::{ColorType, Encoder as JpegEncoder};
mod protocol;
mod image;
mod avi;
use crate::protocol::{MiniCamera, VENDOR_ID, PRODUCT_ID};
use rusb::{Context, UsbContext};

fn find_camera() -> Result<MiniCamera> {
    let context = Context::new()?;
    
    for device in context.devices()?.iter() {
        let device_desc = device.device_descriptor()?;
        
        if device_desc.vendor_id() == VENDOR_ID && device_desc.product_id() == PRODUCT_ID {
            info!("Found camera (vendor: 0x{:04x}, product: 0x{:04x})", 
                  device_desc.vendor_id(), device_desc.product_id());
            
            let handle = device.open()?;
            
            handle.claim_interface(0)?;
            
            let mut camera = MiniCamera::new(handle);

            camera.init()?;
            
            return Ok(camera);
        }
    }

    Err(anyhow!("Camera not found. Please check that the camera is connected and powered on."))
}

fn main() -> Result<()> {
    env_logger::init();
    
    let matches = Command::new("Mini Camera CLI")
        .version("0.1.0")
        .author("Pigeonburger")
        .about("Extract images from Mini Camera")
        .arg(Arg::new("list")
            .short('l')
            .long("list")
            .action(clap::ArgAction::SetTrue)
            .help("List photos on camera"))
        .arg(Arg::new("download")
            .short('d')
            .long("download")
            .value_name("NUMBER")
            .help("Download specific photo by number"))
        .arg(Arg::new("download-all")
            .short('a')
            .long("download-all")
            .action(clap::ArgAction::SetTrue)
            .help("Download all photos"))
        .arg(Arg::new("delete-all")
            .long("delete-all")
            .action(clap::ArgAction::SetTrue)
            .help("Delete all photos from camera"))
        .arg(Arg::new("output")
            .short('o')
            .long("output")
            .value_name("DIRECTORY")
            .default_value(".")
            .help("Output directory for downloaded photos"))
        .get_matches();

    let mut camera = find_camera()?;
    info!("Successfully connected to camera");
    
    let photo_count = camera.count_photos();
    info!("Found {} photos on camera", photo_count);
    
    let output_dir = matches.get_one::<String>("output").map(|s| s.as_str()).unwrap_or(".");
    match (
        matches.get_flag("list"),
        matches.get_one::<String>("download"),
        matches.get_flag("download-all"),
        matches.get_flag("delete-all")
    ) {
        (true, _, _, _) => {
            println!("Photos on camera:");
            for i in 0..photo_count {
                if let Ok((_, data_size, _, is_clip)) = camera.get_photo_info(i) {
                    let width = camera.get_picture_width(i);
                    let height = if width == 176 { 144 } else { 288 };
                    let (kind, filename, size_str) = if is_clip {
                        let num_frames = camera.get_num_frames(i);
                        let avg_jpeg = (width * height) / 5;
                        let avi_header = 2048;
                        let chunk_overhead = 8 * num_frames;
                        let total = avi_header + num_frames * (avg_jpeg + chunk_overhead);
                        ("CLIP", format!("clip_{:03}.avi", i + 1), human_readable_bytes(total))
                    } else {
                        ("PHOTO", format!("photo_{:03}.jpg", i + 1), human_readable_bytes(data_size))
                    };
                    println!(
                        "  {:>3}: {:<5} {:>4}x{:<3} {:>10} {:<15}",
                        i + 1, kind, width, height, size_str, filename
                    );
                }
            }
        }
        (_, Some(photo_num_str), _, _) => {
            let photo_num: usize = photo_num_str.parse()?;
            if !(1..=photo_count).contains(&photo_num) {
                return Err(anyhow!("Invalid photo number. Use 1-{}", photo_count));
            }
            download_single_photo(&mut camera, photo_num - 1, output_dir)?;
            camera.reset()?;
        }
        (_, _, true, _) => {
            for i in 0..photo_count {
                download_single_photo(&mut camera, i, output_dir)?;
            }
            camera.reset()?;
        }
        (_, _, _, true) => {
            camera.delete_all()?;
            println!("All photos deleted from camera");
        }
        _ => println!("Use --help for usage information"),
    }
    Ok(())
}

fn download_single_photo(camera: &mut MiniCamera, photo_num: usize, output_dir: &str) -> Result<()> {
    info!("Downloading photo {}", photo_num + 1);
    
    if camera.is_clip(photo_num) {
        let filename = format!("clip_{:03}.avi", photo_num + 1);
        let file_path = Path::new(output_dir).join(&filename);
        
        camera.download_clip_as_avi(photo_num, &file_path)?;
        println!("Saved clip {} as {}", photo_num + 1, file_path.display());
        return Ok(());
    }
    
    let raw_data = camera.download_photo(photo_num)?;
    let (_, _, _, _) = camera.get_photo_info(photo_num)?;

    let filename = format!("photo_{:03}.jpg", photo_num + 1);
    let file_path = Path::new(output_dir).join(&filename);
    let mut file = File::create(&file_path)?;
    let width = camera.get_picture_width(photo_num);
    let height = if width == 176 { 144 } else { 288 };
    let rgb_data = camera.raw_to_rgb(&raw_data, width, height, false)?;
    let mut jpeg_buf = Vec::new();
    let encoder = JpegEncoder::new(&mut jpeg_buf, 100);
    encoder.encode(&rgb_data, width as u16, height as u16, ColorType::Rgb)?;
    file.write_all(&jpeg_buf)?;
    println!("Saved photo {} as {}", photo_num + 1, file_path.display());
    Ok(())
}

fn human_readable_bytes(bytes: usize) -> String {
    match bytes {
        b if b >= 1024 * 1024 => format!("{:.2} MB", b as f64 / 1024.0 / 1024.0),
        b if b >= 1024 => format!("{:.2} KB", b as f64 / 1024.0),
        b => format!("{} B", b),
    }
}