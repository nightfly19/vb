use std::error::Error;

use std::collections::HashMap;

use log::{debug, error, info, trace, warn};
use std::path::{Path, PathBuf};

use image::{
    DynamicImage, ImageFormat, ImageReader, ImageResult, Rgb, RgbImage,
    imageops::{crop_imm, overlay, overlay_bounds, replace},
};

use crate::dim;
use crate::util;

type Dimensions = dim::SpriteDimensionsEntry;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Location {
    pub x: u16,
    pub y: u16,
}

pub fn stage_sprite_index_info(stage: u16, sprite_index: u16) -> Option<(Dimensions, Location)> {
    let evo_picture = (
        Dimensions {
            width: 80,
            height: 160,
        },
        Location { x: 261, y: 1 },
    );

    match stage {
        0..=1 => {
            let dims = Dimensions {
                width: 32,
                height: 24,
            };
            match sprite_index {
                1 => Some((dims, Location { x: 17, y: 33 })),
                2 => Some((dims, Location { x: 82, y: 33 })),
                3 => Some((dims, Location { x: 147, y: 33 })),
                4 => Some((dims, Location { x: 17, y: 147 })),
                5 => Some((dims, Location { x: 82, y: 147 })),
                6 => match stage {
                    1 => Some(evo_picture),
                    _ => None,
                },
                _ => None,
            }
        }
        2..=5 => {
            let dims = Dimensions {
                width: 64,
                height: 56,
            };
            match sprite_index {
                1 => Some((dims, Location { x: 1, y: 1 })),
                2 => Some((dims, Location { x: 66, y: 1 })),
                3 => Some((dims, Location { x: 131, y: 1 })),
                4 => Some((dims, Location { x: 196, y: 1 })),
                5 => Some((dims, Location { x: 1, y: 58 })),
                6 => Some((dims, Location { x: 66, y: 58 })),
                7 => Some((dims, Location { x: 131, y: 58 })),
                8 => Some((dims, Location { x: 196, y: 58 })),
                9 => Some((dims, Location { x: 1, y: 115 })),
                10 => Some((dims, Location { x: 66, y: 115 })),
                11 => Some((dims, Location { x: 131, y: 115 })),
                12 => Some((dims, Location { x: 196, y: 115 })),
                13 => Some(evo_picture),
                _ => None,
            }
        }
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpriteSheet {
    pub image: RgbImage,
}

impl SpriteSheet {
    pub const WIDTH: usize = 342;
    pub const HEIGHT: usize = 172;

    pub fn new() -> Self {
        let mut image = RgbImage::new(Self::WIDTH as u32, Self::HEIGHT as u32);
        for pixel in image.pixels_mut() {
            *pixel = Rgb([255, 0, 255]);
        }
        Self { image }
    }

    pub fn from_image_file(
        file_path: &Path,
        reject_invalid_colors: bool,
    ) -> Result<Option<Self>, Box<dyn Error>> {
        match util::image::read_png_from_file(file_path, reject_invalid_colors) {
            Ok(image) => match image {
                Some(image) => {
                    if image.width() >= Self::WIDTH.try_into()?
                        && image.height() >= Self::HEIGHT.try_into()?
                    {
                        Ok(Some(Self { image }))
                    } else {
                        Err(format!(
                            "Image file {} not large enough to be a spritesheet",
                            file_path.display()
                        )
                        .into())
                    }
                }
                None => Ok(None),
            },
            Err(err) => Err(err),
        }
    }

    pub fn collect_sprite(
        &mut self,
        sprite_image: &RgbImage,
        stage: u16,
        sprite_index: u16,
    ) -> Result<(), Box<dyn Error>> {
        match stage_sprite_index_info(stage, sprite_index) {
            Some((dims, loc)) => {
                let sprite_dimensions = Dimensions {
                    height: u16::try_from(sprite_image.height())?,
                    width: u16::try_from(sprite_image.width())?,
                };
                if sprite_dimensions == dims {
                    replace(&mut self.image, sprite_image, loc.x as i64, loc.y as i64);
                    Ok(())
                } else {
                    Err(
                        format!("Sprite has invalid dimensions for its slot in the spritesheet")
                            .into(),
                    )
                }
            }
            None => Ok(()),
        }
    }

    pub fn extract_sprites(&self, stage: u16) -> Result<HashMap<usize, RgbImage>, Box<dyn Error>> {
        let expected_sprite_count = dim::stage_sprites(Some(stage));
        let mut sprites_with_index: HashMap<usize, RgbImage> = HashMap::new();
        for i in 0..expected_sprite_count {
            if let Some((dims, loc)) = stage_sprite_index_info(stage, i) {
                let crop = crop_imm(
                    &self.image,
                    loc.x as u32,
                    loc.y as u32,
                    dims.width as u32,
                    dims.height as u32,
                );
                sprites_with_index.insert(i as usize, crop.to_image());
            }
        }
        Ok(sprites_with_index)
    }
}
