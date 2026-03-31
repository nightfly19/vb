use std::error::Error;
use std::io::{self, BufRead, BufReader, Cursor};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use image::{DynamicImage, ImageFormat, ImageReader, ImageResult, Rgb, RgbImage};

pub static LOOKUP_TABLE_5_BIT_TO_8_BIT: [u8; 32] = [
    0, 8, 16, 25, 33, 41, 49, 58, 66, 74, 82, 90, 99, 107, 115, 123, 132, 140, 148, 156, 165, 173,
    181, 189, 197, 206, 214, 222, 230, 239, 247, 255,
];

pub static LOOKUP_TABLE_6_BIT_TO_8_BIT: [u8; 64] = [
    0, 4, 8, 12, 16, 20, 24, 28, 32, 36, 40, 45, 49, 53, 57, 61, 65, 69, 73, 77, 81, 85, 89, 93,
    97, 101, 105, 109, 113, 117, 121, 125, 130, 134, 138, 142, 146, 150, 154, 158, 162, 166, 170,
    174, 178, 182, 186, 190, 194, 198, 202, 206, 210, 215, 219, 223, 227, 231, 235, 239, 243, 247,
    251, 255,
];

fn make_reverse_lookup_table_8_bit_to_n_bit<const N: usize>(
    in_table: [u8; N],
) -> [Option<u8>; 256] {
    let mut out_table: [Option<u8>; 256] = [None; 256];
    for (in_, out) in in_table.iter().enumerate() {
        out_table[*out as usize] = Some(in_ as u8);
    }

    out_table
}

fn make_nearest_reverse_lookup_table_8_bit_to_n_bit<const N: usize>(
    in_table: [u8; N],
) -> [u8; 256] {
    let mut out_table: [u8; 256] = [0; 256];
    for (i) in 0..256 {
        let in_i = (i as f64 * (N - 1) as f64 / u8::MAX as f64).round();
        let val = in_table[in_i as usize];
        out_table[i] = val;
    }

    out_table[0] = 0;
    out_table[255] = 255;

    out_table
}

pub static LOOKUP_TABLE_8_BIT_TO_5_BIT: LazyLock<[Option<u8>; 256]> =
    LazyLock::new(|| make_reverse_lookup_table_8_bit_to_n_bit(LOOKUP_TABLE_5_BIT_TO_8_BIT));

pub static LOOKUP_TABLE_8_BIT_TO_6_BIT: LazyLock<[Option<u8>; 256]> =
    LazyLock::new(|| make_reverse_lookup_table_8_bit_to_n_bit(LOOKUP_TABLE_6_BIT_TO_8_BIT));

pub static LOOKUP_TABLE_8_BIT_TO_NEAREST_5_BIT: LazyLock<[u8; 256]> =
    LazyLock::new(|| make_nearest_reverse_lookup_table_8_bit_to_n_bit(LOOKUP_TABLE_5_BIT_TO_8_BIT));

pub static LOOKUP_TABLE_8_BIT_TO_NEAREST_6_BIT: LazyLock<[u8; 256]> =
    LazyLock::new(|| make_nearest_reverse_lookup_table_8_bit_to_n_bit(LOOKUP_TABLE_6_BIT_TO_8_BIT));

// Stolen from image crate
pub fn enc565_decode(value: u16) -> [u8; 3] {
    let red = (value >> 11) & 0x1F;
    let green = (value >> 5) & 0x3F;
    let blue = (value) & 0x1F;
    [
        LOOKUP_TABLE_5_BIT_TO_8_BIT[red as usize] as u8,
        LOOKUP_TABLE_6_BIT_TO_8_BIT[green as usize] as u8,
        LOOKUP_TABLE_5_BIT_TO_8_BIT[blue as usize] as u8,
    ]
}

pub fn read_png_from_file(
    path: &Path,
    reject_invalid_colors: bool,
) -> Result<Option<RgbImage>, Box<dyn Error>> {
    match ImageReader::open(path) {
        Ok(reader) => match reader.with_guessed_format()?.decode()? {
            DynamicImage::ImageRgb8(mut image) => {
                for y in 0..image.height() {
                    for x in 0..image.width() {
                        let mut pixel = image.get_pixel_mut(x, y);
                        if reject_invalid_colors {
                            LOOKUP_TABLE_8_BIT_TO_5_BIT[pixel[0] as usize]
                                .ok_or("Image contains invalid RGB565 color...")?;
                            LOOKUP_TABLE_8_BIT_TO_6_BIT[pixel[1] as usize]
                                .ok_or("Image contains invalid RGB565 color...")?;
                            LOOKUP_TABLE_8_BIT_TO_5_BIT[pixel[2] as usize]
                                .ok_or("Image contains invalid RGB565 color...")?;
                        } else {
                            pixel[0] = LOOKUP_TABLE_8_BIT_TO_NEAREST_5_BIT[pixel[0] as usize];
                            pixel[1] = LOOKUP_TABLE_8_BIT_TO_NEAREST_6_BIT[pixel[1] as usize];
                            pixel[2] = LOOKUP_TABLE_8_BIT_TO_NEAREST_5_BIT[pixel[2] as usize];
                        }
                    }
                }
                Ok(Some(image))
            }
            DynamicImage::ImageRgba8(mut image_with_alpha) => {
                let mut image = RgbImage::new(image_with_alpha.width(), image_with_alpha.height());
                for y in 0..image_with_alpha.height() {
                    for x in 0..image_with_alpha.width() {
                        let mut pixel_with_alpha = image_with_alpha.get_pixel_mut(x, y);
                        let mut pixel = image.get_pixel_mut(x, y);
                        if reject_invalid_colors {
                            LOOKUP_TABLE_8_BIT_TO_5_BIT[pixel_with_alpha[0] as usize]
                                .ok_or("Image contains invalid RGB565 color...")?;
                            LOOKUP_TABLE_8_BIT_TO_6_BIT[pixel_with_alpha[1] as usize]
                                .ok_or("Image contains invalid RGB565 color...")?;
                            LOOKUP_TABLE_8_BIT_TO_5_BIT[pixel_with_alpha[2] as usize]
                                .ok_or("Image contains invalid RGB565 color...")?;
                        } else {
                            pixel_with_alpha[0] =
                                LOOKUP_TABLE_8_BIT_TO_NEAREST_5_BIT[pixel_with_alpha[0] as usize];
                            pixel_with_alpha[1] =
                                LOOKUP_TABLE_8_BIT_TO_NEAREST_6_BIT[pixel_with_alpha[1] as usize];
                            pixel_with_alpha[2] =
                                LOOKUP_TABLE_8_BIT_TO_NEAREST_5_BIT[pixel_with_alpha[2] as usize];
                        }

                        match pixel_with_alpha[4] {
                            u8::MAX => {
                                pixel[0] = pixel_with_alpha[0];
                                pixel[1] = pixel_with_alpha[1];
                                pixel[2] = pixel_with_alpha[2];
                            }
                            _ => {
                                pixel[0] = 0;
                                pixel[1] = 255;
                                pixel[2] = 255;
                            }
                        }
                    }
                }
                Ok(Some(image))
            }
            _ => Err(format!("image {} was unexpected format", path.display()).into()),
        },
        Err(err) => match err.kind() {
            io::ErrorKind::NotFound => Ok(None),
            _ => Err(err.into()),
        },
    }
}

pub fn write_png_to_file(image: &RgbImage, path: &Path) -> Result<(), Box<dyn Error>> {
    let mut png_bytes = Vec::new();
    let mut cursor = Cursor::new(&mut png_bytes);

    image.write_to(&mut cursor, ImageFormat::Png)?;

    write_atomic::write_file(path, &png_bytes)?;
    Ok(())
}
