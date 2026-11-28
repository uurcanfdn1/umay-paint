use crate::canvas::{MAX_SIDE, open_image};
use image::RgbaImage;

pub fn read_image() -> Result<RgbaImage, String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|err| format!("Pano açılamadı. {err}"))?;
    let image_error = match clipboard.get_image() {
        Ok(data) => {
            if data.width > MAX_SIDE as usize || data.height > MAX_SIDE as usize {
                return Err("Panodaki görsel 4096 × 4096 piksel sınırını aşıyor.".into());
            }
            return RgbaImage::from_raw(
                data.width as u32,
                data.height as u32,
                data.bytes.into_owned(),
            )
            .filter(|image| !image.is_empty())
            .ok_or_else(|| "Panodaki görsel okunamadı.".into());
        }
        Err(err) => err,
    };

    #[cfg(windows)]
    if let Some(bitmap) = windows_bitmap() {
        return bitmap.map_err(|err| format!("Panodaki bit eşlem okunamadı. {err}"));
    }

    if let Ok(paths) = clipboard.get().file_list() {
        for path in paths {
            if !path.is_file() {
                continue;
            }
            if let Ok(image) = open_image(&path) {
                return Ok(image);
            }
        }
        return Err("Kopyalanan dosyalarda açılabilen bir PNG, JPEG veya BMP bulunamadı.".into());
    }

    match image_error {
        arboard::Error::ContentNotAvailable => {
            Err("Panoda yapıştırılabilir bir görsel yok.".into())
        }
        err => Err(format!("Panodan görsel alınamadı. {err}")),
    }
}

#[cfg(windows)]
fn windows_bitmap() -> Option<image::ImageResult<RgbaImage>> {
    use clipboard_win::{Clipboard, formats, is_format_avail, raw};

    if !is_format_avail(formats::CF_DIB) {
        return None;
    }
    let mut bytes = Vec::new();
    {
        let _clipboard = Clipboard::new_attempts(10).ok()?;
        raw::get_vec(formats::CF_DIB, &mut bytes).ok()?;
    }
    Some(decode_dib(&bytes))
}

#[cfg(windows)]
fn decode_dib(bytes: &[u8]) -> image::ImageResult<RgbaImage> {
    use image::{ImageDecoder, codecs::bmp::BmpDecoder};
    let mut decoder = BmpDecoder::new_without_file_header(std::io::Cursor::new(bytes))?;
    decoder.set_limits(crate::canvas::image_limits())?;
    Ok(image::DynamicImage::from_decoder(decoder)?.into_rgba8())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgb, RgbImage};
    use std::io::Cursor;

    #[test]
    fn reads_a_windows_dib_without_a_bmp_file_header() {
        let bitmap = RgbImage::from_pixel(3, 2, Rgb([24, 99, 180]));
        let mut file = Cursor::new(Vec::new());
        bitmap.write_to(&mut file, ImageFormat::Bmp).unwrap();
        let dib = &file.get_ref()[14..];

        let decoded = decode_dib(dib).unwrap();
        assert_eq!(decoded.dimensions(), (3, 2));
        assert_eq!(decoded.get_pixel(0, 0).0, [24, 99, 180, 255]);
    }
}
