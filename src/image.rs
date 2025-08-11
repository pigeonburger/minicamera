pub fn demosaic_rggb(bayer: &[u8], w: usize, h: usize) -> Vec<u8> {
    fn clamp_s8(v: i32) -> u8 { v.max(0).min(255) as u8 }
    let mut rgb = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let (is_red, is_blue) = match (y & 1, x & 1) {
                (0,0) => (true, false),
                (0,1) => (false, false),
                (1,0) => (false, false),
                (1,1) => (false, true),
                _ => unreachable!()
            };
            let get = |yy: isize, xx: isize| -> u8 {
                if yy < 0 || xx < 0 || yy as usize >= h || xx as usize >= w {
                    bayer[idx]
                } else {
                    bayer[yy as usize * w + xx as usize]
                }
            };
            let (r, g, b) = if is_red {
                let g = ((get(y as isize, x as isize - 1) as i32 +
                         get(y as isize, x as isize + 1) as i32 +
                         get(y as isize - 1, x as isize) as i32 +
                         get(y as isize + 1, x as isize) as i32) / 4) as i32;
                let b = ((get(y as isize - 1, x as isize - 1) as i32 +
                         get(y as isize - 1, x as isize + 1) as i32 +
                         get(y as isize + 1, x as isize - 1) as i32 +
                         get(y as isize + 1, x as isize + 1) as i32) / 4) as i32;
                (bayer[idx], clamp_s8(g), clamp_s8(b))
            } else if is_blue {
                let g = ((get(y as isize, x as isize - 1) as i32 +
                         get(y as isize, x as isize + 1) as i32 +
                         get(y as isize - 1, x as isize) as i32 +
                         get(y as isize + 1, x as isize) as i32) / 4) as i32;
                let r = ((get(y as isize - 1, x as isize - 1) as i32 +
                         get(y as isize - 1, x as isize + 1) as i32 +
                         get(y as isize + 1, x as isize - 1) as i32 +
                         get(y as isize + 1, x as isize + 1) as i32) / 4) as i32;
                (clamp_s8(r), clamp_s8(g), bayer[idx])
            } else {
                let horiz_pref_red = (y & 1) == 0;
                let r = if horiz_pref_red {
                    (get(y as isize, x as isize - 1) as i32 + get(y as isize, x as isize + 1) as i32) / 2
                } else {
                    (get(y as isize - 1, x as isize) as i32 + get(y as isize + 1, x as isize) as i32) / 2
                };
                let b = if horiz_pref_red {
                    (get(y as isize - 1, x as isize) as i32 + get(y as isize + 1, x as isize) as i32) / 2
                } else {
                    (get(y as isize, x as isize - 1) as i32 + get(y as isize, x as isize + 1) as i32) / 2
                };
                (clamp_s8(r), bayer[idx], clamp_s8(b))
            };
            let o = idx * 3;
            rgb[o] = r;
            rgb[o + 1] = g;
            rgb[o + 2] = b;
        }
    }
    rgb
}

pub fn apply_gamma_correction(rgb: &mut [u8], gamma: f32) {
    let mut gamma_table = [0u8; 256];
    for i in 0..256 {
        let normalized = i as f32 / 255.0;
        let corrected = normalized.powf(gamma);
        gamma_table[i] = (corrected * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    for pixel in rgb.iter_mut() {
        *pixel = gamma_table[*pixel as usize];
    }
}
