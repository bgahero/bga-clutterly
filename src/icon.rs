use image::imageops::FilterType;

/// High-resolution BGA-Clutterly mark embedded in the binary.
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

pub fn rgba() -> (Vec<u8>, u32, u32) {
    rgba_resized(None)
}

pub fn rgba_resized(size: Option<u32>) -> (Vec<u8>, u32, u32) {
    match try_rgba_resized(size) {
        Ok(icon) => icon,
        Err(err) => {
            crate::diagnostics::log_error(&format!("icon decode failed: {err}"));
            fallback_icon(size.unwrap_or(32))
        }
    }
}

pub fn try_rgba_resized(size: Option<u32>) -> Result<(Vec<u8>, u32, u32), String> {
    let image = image::load_from_memory(ICON_PNG)
        .map_err(|e| e.to_string())?
        .to_rgba8();
    let image = if let Some(size) = size {
        image::imageops::resize(&image, size.max(1), size.max(1), FilterType::Lanczos3)
    } else {
        image
    };
    let (width, height) = image.dimensions();
    let rgba = image.into_raw();
    if rgba.len() != (width as usize) * (height as usize) * 4 {
        return Err("decoded icon pixel buffer had an unexpected length".into());
    }
    Ok((rgba, width, height))
}

fn fallback_icon(size: u32) -> (Vec<u8>, u32, u32) {
    let size = size.max(1);
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for pixel in rgba.chunks_exact_mut(4) {
        pixel[0] = 0x25;
        pixel[1] = 0x63;
        pixel[2] = 0xEB;
        pixel[3] = 0xFF;
    }
    (rgba, size, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_icon_decodes() {
        let (rgba, w, h) = rgba();
        assert_eq!(w, 512);
        assert_eq!(h, 512);
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        // Rounded corners are transparent; the center of the mark is opaque.
        assert_eq!(rgba[3], 0);
        let center = ((h / 2 * w + w / 2) * 4 + 3) as usize;
        assert_eq!(rgba[center], 255);
    }
}
