use std::error::Error;
use std::fs::{self, read};
use std::path::{Path, PathBuf};

use std::collections::HashMap;

use derive_more::{Deref, DerefMut};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use write_atomic;

use image::{DynamicImage, ImageFormat, ImageReader, ImageResult, Rgb, RgbImage};
use rgb565::Rgb565;
use std::io::{self, BufRead, BufReader, Cursor};

use log::{debug, error, info, trace, warn};

use crate::util;

use crate::util::bytes::copy_in;

use crate::sprite_sheet;

const DIM_SIZE: usize = 0x400000;

const SYSTEM_SPRITES: u16 = 10;
pub fn stage_sprites(stage: Option<u16>) -> u16 {
    match stage {
        Some(stage) => match stage {
            0 => 6,
            1 => 7,
            _ => 14,
        },
        None => 0,
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    pub text: [u8; 32],
    pub id: u16,
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub revision: u16,
    pub header_signature: [u8; 32],
    pub flag_0x8f: u8,
    pub sprite_signature: [u8; 32],
}

impl Header {
    pub const SECTION_START: usize = 0x0;

    pub fn from_bytes(bytes: &[u8]) -> Result<Header, Box<dyn Error>> {
        Ok(Header {
            text: bytes[0x10..0x30].try_into()?,
            id: util::bytes::read_u16(bytes, 0x32)?,
            year: util::bytes::read_u16(bytes, 0x36)?,
            month: util::bytes::read_u16(bytes, 0x38)?,
            day: util::bytes::read_u16(bytes, 0x3a)?,
            revision: util::bytes::read_u16(bytes, 0x3c)?,
            header_signature: bytes[0x40..0x60].try_into()?,
            flag_0x8f: bytes[0x8f],
            sprite_signature: bytes[0x1010..0x1030].try_into()?,
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; 0x1030] = [0u8; 0x1030];
        copy_in(&mut bytes, 0x10, self.text.len(), &self.text)?;
        copy_in(&mut bytes, 0x32, 2, &self.id.to_le_bytes())?;
        copy_in(&mut bytes, 0x34, 2, &(self.id & 0xFF).to_le_bytes())?;
        copy_in(&mut bytes, 0x36, 2, &self.year.to_le_bytes())?;
        copy_in(&mut bytes, 0x38, 2, &self.month.to_le_bytes())?;
        copy_in(&mut bytes, 0x3a, 2, &self.day.to_le_bytes())?;
        copy_in(&mut bytes, 0x3c, 2, &self.revision.to_le_bytes())?;
        copy_in(
            &mut bytes,
            0x40,
            self.header_signature.len(),
            &self.header_signature,
        )?;
        copy_in(&mut bytes, 0x8f, 1, &[self.flag_0x8f])?;
        copy_in(
            &mut bytes,
            0x1010,
            self.sprite_signature.len(),
            &self.sprite_signature,
        )?;
        Ok(bytes.into())
    }

    pub fn strip_signatures(&mut self) -> () {
        info!("Stripping signatures");
        self.header_signature = [0u8; 32];
        self.sprite_signature = [0u8; 32];
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadata {
    pub header: Header,
    pub checksum: u16,
}

impl Metadata {
    pub const CHECKSUM_LOCATION: usize = 0x3F_FFFE;
    pub fn from_bytes(bytes: &[u8]) -> Result<Metadata, Box<dyn Error>> {
        // TODO:
        // if(values[0x30] != 0) {
        //     log.error("Reader only handles data DIMs");
        //     throw new IllegalArgumentException("Reader only handles data DIMs");
        // }
        Ok(Metadata {
            header: Header::from_bytes(&bytes)?,
            checksum: util::bytes::read_u16(&bytes[Self::CHECKSUM_LOCATION..], 0)?,
        })
    }

    pub fn from_json_file(path: &Path) -> Result<Metadata, Box<dyn Error>> {
        let metadata: Metadata = serde_json::from_str(&fs::read_to_string(path)?)?;
        Ok(metadata)
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct StatsEntry {
    pub stage: Option<u16>,
    pub attribute: Option<u16>,
    pub type_: Option<u16>,
    pub small_attack_id: Option<u16>,
    pub big_attack_id: Option<u16>,
    pub dp: Option<u16>,
    pub hp: Option<u16>,
    pub ap: Option<u16>,
    pub first_pool_battle_chance: Option<u16>,  //stage 2-3
    pub second_pool_battle_chance: Option<u16>, //stage 4-5
    pub unlock_required: bool,
    pub dp_stars: Option<u16>,
}

impl Default for StatsEntry {
    fn default() -> Self {
        Self {
            stage: None,
            attribute: None,
            type_: None,
            small_attack_id: None,
            big_attack_id: None,
            dp: None,
            hp: None,
            ap: None,
            first_pool_battle_chance: None,
            second_pool_battle_chance: None,
            unlock_required: false,
            dp_stars: None,
        }
    }
}

impl StatsEntry {
    pub const LENGTH_BYTES: usize = 24;
    pub fn from_bytes(bytes: &[u8]) -> Result<StatsEntry, Box<dyn Error>> {
        Ok(StatsEntry {
            stage: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 0)?),
            unlock_required: util::bytes::read_u16(bytes, 2)? == 1,
            attribute: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 4)?),
            type_: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 6)?),
            small_attack_id: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 8)?),
            big_attack_id: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 10)?),
            dp_stars: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 12)?),
            dp: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 14)?),
            hp: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 16)?),
            ap: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 18)?),
            first_pool_battle_chance: util::bytes::u16_max_is_none(util::bytes::read_u16(
                bytes, 20,
            )?),
            second_pool_battle_chance: util::bytes::u16_max_is_none(util::bytes::read_u16(
                bytes, 22,
            )?),
        })
    }

    pub fn from_json_file(path: &Path) -> Result<StatsEntry, Box<dyn Error>> {
        let stats_entry: StatsEntry = serde_json::from_str(&fs::read_to_string(path)?)?;
        Ok(stats_entry)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; Self::LENGTH_BYTES] = [0u8; Self::LENGTH_BYTES];
        copy_in(
            &mut bytes,
            0,
            2,
            &util::bytes::u16_none_is_max(self.stage).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            2,
            2,
            &(match self.unlock_required {
                false => u16::MAX,
                true => 1u16,
            })
            .to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            4,
            2,
            &util::bytes::u16_none_is_max(self.attribute).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            6,
            2,
            &util::bytes::u16_none_is_max(self.type_).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            8,
            2,
            &util::bytes::u16_none_is_max(self.small_attack_id).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            10,
            2,
            &util::bytes::u16_none_is_max(self.big_attack_id).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            12,
            2,
            &util::bytes::u16_none_is_max(self.dp_stars).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            14,
            2,
            &util::bytes::u16_none_is_max(self.dp).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            16,
            2,
            &util::bytes::u16_none_is_max(self.hp).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            18,
            2,
            &util::bytes::u16_none_is_max(self.ap).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            20,
            2,
            &util::bytes::u16_none_is_max(self.first_pool_battle_chance).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            22,
            2,
            &util::bytes::u16_none_is_max(self.second_pool_battle_chance).to_le_bytes(),
        )?;
        Ok(bytes.into())
    }
}

#[derive(Copy, Clone, Debug, Deref, DerefMut, Default, PartialEq, Eq)]
pub struct Stats([Option<StatsEntry>; Stats::MAX_ENTRIES]);

impl Stats {
    pub const SECTION_START: usize = 0x30_000;
    pub const MAX_ENTRIES: usize = 17;
    pub fn from_bytes(bytes: &[u8]) -> Result<Stats, Box<dyn Error>> {
        if bytes.len() < StatsEntry::LENGTH_BYTES * Stats::MAX_ENTRIES {
            return Err("Not enough bytes to read Stats from".into());
        }
        let mut stats = Stats([None; Stats::MAX_ENTRIES]);
        for (i, entry_bytes) in bytes
            .chunks_exact(StatsEntry::LENGTH_BYTES)
            .take(Stats::MAX_ENTRIES)
            .enumerate()
        {
            let entry: Option<StatsEntry> = match util::bytes::all_zeros_or_ones(entry_bytes) {
                true => None,
                false => Some(StatsEntry::from_bytes(entry_bytes)?),
            };
            stats[i] = entry;
        }
        Ok(stats)
    }

    pub fn from_directory(dir_path: &Path) -> Result<Stats, Box<dyn Error>> {
        let mut stats = Stats::default();
        for entry in fs::read_dir(dir_path)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                if let Ok(string) = entry.file_name().into_string() {
                    if let Ok(i) = string.parse::<usize>() {
                        let stats_file = entry.path().join("stats.json");
                        let stats_entry = StatsEntry::from_json_file(&stats_file)?;
                        stats[i] = Some(stats_entry);
                    }
                }
            }
        }
        Ok(stats)
    }

    pub fn sanity_check(&self, dim: &DIM) -> Result<(), Box<dyn Error>> {
        let mut seen_none: bool = false;
        let mut first_pool_battle_chance = 0usize;
        let mut second_pool_battle_chance = 0usize;
        for (i, stat) in self.iter().enumerate() {
            match stat {
                Some(stat) => {
                    if seen_none {
                        warn!("Character {:02} missing", i - 1);
                    }
                    first_pool_battle_chance += stat.first_pool_battle_chance.unwrap_or(0) as usize;
                    second_pool_battle_chance +=
                        stat.second_pool_battle_chance.unwrap_or(0) as usize;
                }
                None => {
                    seen_none = true;
                }
            }
        }

        if first_pool_battle_chance != 100 {
            return Err(format!(
                "First pool battle chance doesn't add up to 100: {}",
                first_pool_battle_chance
            )
            .into());
        }

        if second_pool_battle_chance != 100 {
            return Err(format!(
                "Second pool battle chance doesn't add up to 100: {}",
                second_pool_battle_chance
            )
            .into());
        }

        // TODO: Validate type and attacks here

        Ok(())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; 0x1_0000] = [0u8; 0x1_0000];
        let mut position: usize = 0;
        for (i, maybe) in self.iter().enumerate() {
            let position = 0 + StatsEntry::LENGTH_BYTES * i;
            let stats = match maybe {
                Some(stats) => stats,
                None => &StatsEntry::default(),
            };
            if let Some(stats) = maybe {
                let stats_bytes = stats.to_bytes()?;
                copy_in(&mut bytes, position, StatsEntry::LENGTH_BYTES, &stats_bytes)?;
            }
        }
        Ok(bytes.into())
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)] //, Deref, DerefMut)]
pub struct EvolutionRequirement {
    pub from_character: Option<u16>, // 0
    pub hours: Option<u16>,          // 2
    pub vital_values: u16,           // 4
    // 6  None
    pub trophies: u16, // 8
    // 10 None
    pub battles: u16, // 12
    // 14 None
    pub win_ratio: u16, // 16
    // 18 None
    pub to_character: Option<u16>, // 20
                                   // 22 None
}

impl EvolutionRequirement {
    pub const LENGTH_BYTES: usize = 24;
    pub fn from_bytes(bytes: &[u8]) -> Result<EvolutionRequirement, Box<dyn Error>> {
        Ok(EvolutionRequirement {
            from_character: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 0)?),
            hours: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 2)?),
            vital_values: util::bytes::read_u16(bytes, 4)?,
            trophies: util::bytes::read_u16(bytes, 8)?,
            battles: util::bytes::read_u16(bytes, 12)?,
            win_ratio: util::bytes::read_u16(bytes, 16)?,
            to_character: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 20)?),
        })
    }

    pub fn from_json_file(path: &Path) -> Result<EvolutionRequirement, Box<dyn Error>> {
        let evolution_requirement: EvolutionRequirement =
            serde_json::from_str(&fs::read_to_string(path)?)?;
        Ok(evolution_requirement)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; EvolutionRequirement::LENGTH_BYTES] =
            [0u8; EvolutionRequirement::LENGTH_BYTES];
        copy_in(
            &mut bytes,
            0,
            2,
            &util::bytes::u16_none_is_max(self.from_character).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            2,
            2,
            &util::bytes::u16_none_is_max(self.hours).to_le_bytes(),
        )?;
        copy_in(&mut bytes, 4, 2, &self.vital_values.to_le_bytes())?;
        copy_in(
            &mut bytes,
            6,
            2,
            &util::bytes::u16_none_is_max(Option::<u16>::None).to_le_bytes(),
        )?;
        copy_in(&mut bytes, 8, 2, &self.trophies.to_le_bytes())?;
        copy_in(
            &mut bytes,
            10,
            2,
            &util::bytes::u16_none_is_max(Option::<u16>::None).to_le_bytes(),
        )?;
        copy_in(&mut bytes, 12, 2, &self.battles.to_le_bytes())?;
        copy_in(
            &mut bytes,
            14,
            2,
            &util::bytes::u16_none_is_max(Option::<u16>::None).to_le_bytes(),
        )?;
        copy_in(&mut bytes, 16, 2, &self.win_ratio.to_le_bytes())?;
        copy_in(
            &mut bytes,
            18,
            2,
            &util::bytes::u16_none_is_max(Option::<u16>::None).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            20,
            2,
            &util::bytes::u16_none_is_max(self.to_character).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            22,
            2,
            &util::bytes::u16_none_is_max(Option::<u16>::None).to_le_bytes(),
        )?;
        Ok(bytes.into())
    }
}

#[derive(Copy, Clone, Debug, Deref, DerefMut, PartialEq, Eq)]
pub struct EvolutionRequirements(
    [Option<EvolutionRequirement>; EvolutionRequirements::MAX_ENTRIES],
); //[Option<EvolutionRequirementsEntry>; EvolutionRequirements::MAX_ENTRIES]);

impl EvolutionRequirements {
    pub const SECTION_START: usize = 0x40_000;
    pub const MAX_ENTRIES: usize = 34;
    pub fn from_bytes(bytes: &[u8]) -> Result<EvolutionRequirements, Box<dyn Error>> {
        if bytes.len() < EvolutionRequirement::LENGTH_BYTES * EvolutionRequirements::MAX_ENTRIES {
            return Err("Not enough bytes to read EvolutionRequirements from".into());
        }
        let mut evolution_requirements =
            EvolutionRequirements([None; EvolutionRequirements::MAX_ENTRIES]);
        for (i, entry_bytes) in bytes
            .chunks_exact(EvolutionRequirement::LENGTH_BYTES)
            .take(EvolutionRequirements::MAX_ENTRIES)
            .enumerate()
        {
            let entry: Option<EvolutionRequirement> = match util::bytes::all_zeros(entry_bytes) {
                true => None,
                false => Some(EvolutionRequirement::from_bytes(entry_bytes)?),
            };
            evolution_requirements[i] = entry;
        }
        Ok(evolution_requirements)
    }

    pub fn from_directory(dir_path: &Path) -> Result<EvolutionRequirements, Box<dyn Error>> {
        let mut evolution_requirements =
            EvolutionRequirements([None; EvolutionRequirements::MAX_ENTRIES]);
        for entry in fs::read_dir(dir_path)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                let path = entry.path();
                let stem = path.file_stem();
                if let Some(stem) = stem {
                    if let Some(string) = stem.to_str() {
                        if let Ok(i) = string.parse::<usize>() {
                            let evolution_requirement =
                                EvolutionRequirement::from_json_file(&path)?;
                            evolution_requirements[i] = Some(evolution_requirement);
                        }
                    }
                }
            }
        }
        Ok(evolution_requirements)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; 0x1_0000] = [0u8; 0x1_0000];
        let mut position: usize = 0;
        for (i, maybe) in self.iter().enumerate() {
            let position = 0 + EvolutionRequirement::LENGTH_BYTES * i;
            let requirement = match maybe {
                Some(requirement) => requirement,
                None => &EvolutionRequirement::default(),
            };
            if let Some(requirement) = maybe {
                let requirement_bytes = requirement.to_bytes()?;
                copy_in(
                    &mut bytes,
                    position,
                    EvolutionRequirement::LENGTH_BYTES,
                    &requirement_bytes,
                )?;
            }
        }
        Ok(bytes.into())
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)] //, Deref, DerefMut)]
pub struct Adventure {
    pub steps: u16,
    pub character: u16,
    pub dp: u16,
    pub hp: u16,
    pub ap: u16,
}

impl Adventure {
    pub const LENGTH_BYTES: usize = 10;
    pub fn from_bytes(bytes: &[u8]) -> Result<Adventure, Box<dyn Error>> {
        Ok(Adventure {
            steps: util::bytes::read_u16(bytes, 0)?,
            character: util::bytes::read_u16(bytes, 2)?,
            dp: util::bytes::read_u16(bytes, 4)?,
            hp: util::bytes::read_u16(bytes, 6)?,
            ap: util::bytes::read_u16(bytes, 8)?,
        })
    }

    pub fn from_json_file(path: &Path) -> Result<Adventure, Box<dyn Error>> {
        let adventure: Adventure = serde_json::from_str(&fs::read_to_string(path)?)?;
        Ok(adventure)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; Self::LENGTH_BYTES] = [0u8; Self::LENGTH_BYTES];
        copy_in(&mut bytes, 0, 2, &self.steps.to_le_bytes())?;
        copy_in(&mut bytes, 2, 2, &self.character.to_le_bytes())?;
        copy_in(&mut bytes, 4, 2, &self.dp.to_le_bytes())?;
        copy_in(&mut bytes, 6, 2, &self.hp.to_le_bytes())?;
        copy_in(&mut bytes, 8, 2, &self.ap.to_le_bytes())?;
        Ok(bytes.into())
    }
}

impl Default for Adventure {
    fn default() -> Self {
        Self {
            steps: u16::MAX,
            character: u16::MAX,
            dp: u16::MAX,
            hp: u16::MAX,
            ap: u16::MAX,
        }
    }
}

#[derive(Copy, Clone, Debug, Deref, DerefMut, PartialEq, Eq)]
pub struct Adventures([Option<Adventure>; Adventures::MAX_ENTRIES]); //[Option<AdventuresEntry>; Adventures::MAX_ENTRIES]);

impl Adventures {
    pub const SECTION_START: usize = 0x50_000;
    pub const MAX_ENTRIES: usize = 15;
    pub fn from_bytes(bytes: &[u8]) -> Result<Adventures, Box<dyn Error>> {
        if bytes.len() < Adventure::LENGTH_BYTES * Adventures::MAX_ENTRIES {
            return Err("Not enough bytes to read Adventures from".into());
        }
        let mut adventures = Adventures([None; Adventures::MAX_ENTRIES]);
        for (i, entry_bytes) in bytes
            .chunks_exact(Adventure::LENGTH_BYTES)
            .take(Adventures::MAX_ENTRIES)
            .enumerate()
        {
            let entry: Option<Adventure> = match util::bytes::all_zeros(entry_bytes) {
                true => None,
                false => Some(Adventure::from_bytes(entry_bytes)?),
            };
            adventures[i] = entry;
        }
        Ok(adventures)
    }

    pub fn from_directory(dir_path: &Path) -> Result<Adventures, Box<dyn Error>> {
        let mut adventures = Adventures([None; Adventures::MAX_ENTRIES]);
        for entry in fs::read_dir(dir_path)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                let path = entry.path();
                let stem = path.file_stem();
                if let Some(stem) = stem {
                    if let Some(string) = stem.to_str() {
                        if let Ok(i) = string.parse::<usize>() {
                            let adventure = Adventure::from_json_file(&path)?;
                            adventures[i] = Some(adventure);
                        }
                    }
                }
            }
        }
        Ok(adventures)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; 0x1_0000] = [0u8; 0x1_0000];
        let mut position: usize = 0;
        for (i, maybe) in self.iter().enumerate() {
            let position = 0 + Adventure::LENGTH_BYTES * i;
            let requirement = match maybe {
                Some(requirement) => requirement,
                None => &Adventure::default(),
            };
            if let Some(requirement) = maybe {
                let requirement_bytes = requirement.to_bytes()?;
                copy_in(
                    &mut bytes,
                    position,
                    Adventure::LENGTH_BYTES,
                    &requirement_bytes,
                )?;
            }
        }
        Ok(bytes.into())
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)] //, Deref, DerefMut)]
pub struct AttributeFusion {
    pub character: u16,
    pub attribute_3: Option<u16>,
    pub attribute_2: Option<u16>,
    pub attribute_1: Option<u16>,
    pub attribute_4: Option<u16>,
}

impl Default for AttributeFusion {
    fn default() -> Self {
        Self {
            character: u16::MAX,
            attribute_3: None,
            attribute_2: None,
            attribute_1: None,
            attribute_4: None,
        }
    }
}

impl AttributeFusion {
    pub const LENGTH_BYTES: usize = 10;

    pub fn from_bytes(bytes: &[u8]) -> Result<AttributeFusion, Box<dyn Error>> {
        Ok(AttributeFusion {
            character: util::bytes::read_u16(bytes, 0)?,
            attribute_3: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 2)?),
            attribute_2: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 4)?),
            attribute_1: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 6)?),
            attribute_4: util::bytes::u16_max_is_none(util::bytes::read_u16(bytes, 8)?),
        })
    }

    pub fn from_json_file(path: &Path) -> Result<AttributeFusion, Box<dyn Error>> {
        let attribute_fusion: AttributeFusion = serde_json::from_str(&fs::read_to_string(path)?)?;
        Ok(attribute_fusion)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; AttributeFusion::LENGTH_BYTES] = [0u8; AttributeFusion::LENGTH_BYTES];
        copy_in(&mut bytes, 0, 2, &self.character.to_le_bytes())?;
        copy_in(
            &mut bytes,
            2,
            2,
            &util::bytes::u16_none_is_max(self.attribute_3).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            4,
            2,
            &util::bytes::u16_none_is_max(self.attribute_2).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            6,
            2,
            &util::bytes::u16_none_is_max(self.attribute_1).to_le_bytes(),
        )?;
        copy_in(
            &mut bytes,
            8,
            2,
            &util::bytes::u16_none_is_max(self.attribute_4).to_le_bytes(),
        )?;
        Ok(bytes.into())
    }
}

#[derive(Copy, Clone, Debug, Deref, DerefMut, Serialize, Deserialize, PartialEq, Eq)]
pub struct AttributeFusions([Option<AttributeFusion>; AttributeFusions::MAX_ENTRIES]); //[Option<AttributeFusionsEntry>; AttributeFusions::MAX_ENTRIES]);

impl AttributeFusions {
    pub const SECTION_START: usize = 0x70_000;
    pub const MAX_ENTRIES: usize = 10;

    pub fn from_bytes(bytes: &[u8]) -> Result<AttributeFusions, Box<dyn Error>> {
        if bytes.len() < AttributeFusion::LENGTH_BYTES * AttributeFusions::MAX_ENTRIES {
            return Err("Not enough bytes to read AttributeFusions from".into());
        }
        let mut attribute_fusions = AttributeFusions([None; AttributeFusions::MAX_ENTRIES]);
        for (i, entry_bytes) in bytes
            .chunks_exact(AttributeFusion::LENGTH_BYTES)
            .take(AttributeFusions::MAX_ENTRIES)
            .enumerate()
        {
            let entry: Option<AttributeFusion> = match util::bytes::all_zeros_or_ones(entry_bytes) {
                true => None,
                false => Some(AttributeFusion::from_bytes(entry_bytes)?),
            };
            attribute_fusions[i] = entry;
        }
        Ok(attribute_fusions)
    }

    pub fn from_directory(dir_path: &Path) -> Result<AttributeFusions, Box<dyn Error>> {
        let mut attribute_fusions = AttributeFusions([None; AttributeFusions::MAX_ENTRIES]);
        for entry in fs::read_dir(dir_path)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                let path = entry.path();
                let stem = path.file_stem();
                if let Some(stem) = stem {
                    if let Some(string) = stem.to_str() {
                        if let Ok(i) = string.parse::<usize>() {
                            let attribute_fusion = AttributeFusion::from_json_file(&path)?;
                            attribute_fusions[i] = Some(attribute_fusion);
                        }
                    }
                }
            }
        }
        Ok(attribute_fusions)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; 0x1_0000] = [0u8; 0x1_0000];
        let mut position: usize = 0;
        for (i, maybe) in self.iter().enumerate() {
            let position = 0 + AttributeFusion::LENGTH_BYTES * i;
            let fusion = match maybe {
                Some(requirement) => requirement,
                None => &AttributeFusion::default(),
            };
            if let Some(requirement) = maybe {
                let requirement_bytes = requirement.to_bytes()?;
                copy_in(
                    &mut bytes,
                    position,
                    AttributeFusion::LENGTH_BYTES,
                    &requirement_bytes,
                )?;
            }
        }
        Ok(bytes.into())
    }
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)] //, Deref, DerefMut)]
pub struct SpecificFusion {
    pub from_character: u16,
    pub to_character: u16,
    pub dim: u16,
    pub character: u16,
}

impl Default for SpecificFusion {
    fn default() -> Self {
        Self {
            from_character: u16::MAX,
            to_character: u16::MAX,
            dim: u16::MAX,
            character: u16::MAX,
        }
    }
}

impl SpecificFusion {
    pub const LENGTH_BYTES: usize = 10;
    pub fn from_bytes(bytes: &[u8]) -> Result<SpecificFusion, Box<dyn Error>> {
        Ok(SpecificFusion {
            from_character: util::bytes::read_u16(bytes, 0)?,
            to_character: util::bytes::read_u16(bytes, 2)?,
            dim: util::bytes::read_u16(bytes, 4)?,
            character: util::bytes::read_u16(bytes, 6)?,
        })
    }

    pub fn from_json_file(path: &Path) -> Result<SpecificFusion, Box<dyn Error>> {
        let specific_fusion: SpecificFusion = serde_json::from_str(&fs::read_to_string(path)?)?;
        Ok(specific_fusion)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; SpecificFusion::LENGTH_BYTES] = [0u8; SpecificFusion::LENGTH_BYTES];
        copy_in(&mut bytes, 0, 2, &self.from_character.to_le_bytes())?;
        copy_in(&mut bytes, 2, 2, &self.to_character.to_le_bytes())?;
        copy_in(&mut bytes, 4, 2, &self.dim.to_le_bytes())?;
        copy_in(&mut bytes, 6, 2, &self.character.to_le_bytes())?;
        Ok(bytes.into())
    }
}

#[derive(Copy, Clone, Debug, Deref, DerefMut, PartialEq, Eq)]
pub struct SpecificFusions([Option<SpecificFusion>; SpecificFusions::MAX_ENTRIES]); //[Option<SpecificFusionsEntry>; SpecificFusions::MAX_ENTRIES]);

impl SpecificFusions {
    pub const SECTION_START: usize = 0x80_000;
    pub const MAX_ENTRIES: usize = 1;
    pub fn from_bytes(bytes: &[u8]) -> Result<SpecificFusions, Box<dyn Error>> {
        if bytes.len() < SpecificFusion::LENGTH_BYTES * SpecificFusions::MAX_ENTRIES {
            return Err("Not enough bytes to read SpecificFusions from".into());
        }
        let mut specific_fusions = SpecificFusions([None; SpecificFusions::MAX_ENTRIES]);
        for (i, entry_bytes) in bytes
            .chunks_exact(SpecificFusion::LENGTH_BYTES)
            .take(SpecificFusions::MAX_ENTRIES)
            .enumerate()
        {
            let entry: Option<SpecificFusion> = match util::bytes::all_zeros_or_ones(entry_bytes) {
                true => None,
                false => Some(SpecificFusion::from_bytes(entry_bytes)?),
            };
            specific_fusions[i] = entry;
        }
        Ok(specific_fusions)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SpriteDimensionsEntry {
    pub width: u16,
    pub height: u16,
}

impl SpriteDimensionsEntry {
    pub const LENGTH_BYTES: usize = 4;

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut bytes: [u8; Self::LENGTH_BYTES] = [0u8; Self::LENGTH_BYTES];
        copy_in(&mut bytes, 0, 2, &self.width.to_le_bytes())?;
        copy_in(&mut bytes, 2, 2, &self.height.to_le_bytes())?;
        Ok(bytes.into())
    }
}

#[derive(Clone, Debug, Deref, DerefMut, PartialEq, Eq)]
pub struct SpriteDimensions(Vec<SpriteDimensionsEntry>);

impl SpriteDimensions {
    pub const SECTION_START: usize = 0x60_000;
    pub fn from_bytes(bytes: &[u8]) -> Result<SpriteDimensions, Box<dyn Error>> {
        if (bytes.len() % std::mem::size_of::<u16>() * 2) != 0 {
            return Err("Invalid bytes length".into());
        }
        let mut sprite_dimensions = SpriteDimensions(Vec::new());
        for (row_bytes) in bytes.chunks_exact(std::mem::size_of::<u16>() * 2) {
            let width = util::bytes::read_u16(row_bytes, 0)?;
            let height = util::bytes::read_u16(row_bytes, 2)?;
            if width == 0 && height == 0 {
                return Ok(sprite_dimensions);
            }
            sprite_dimensions.push(SpriteDimensionsEntry { width, height });
        }
        Ok(sprite_dimensions)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub dimensions: SpriteDimensionsEntry,
    pub pixels: Vec<u8>,
}

impl Sprite {
    pub fn as_rgb_image(&self) -> RgbImage {
        let mut image = RgbImage::new(self.dimensions.width as u32, self.dimensions.height as u32);

        let pixel_values: Vec<[u8; 2]> = self
            .pixels
            .clone()
            .chunks_exact(2)
            .map(|chunk| chunk.try_into().unwrap())
            .collect();
        for (y, row) in pixel_values
            .chunks_exact(self.dimensions.width as usize)
            .enumerate()
        {
            for (x, pixel) in row.iter().rev().enumerate() {
                let unpacked_x = (self.dimensions.width - 1) as usize - x;
                image.put_pixel(
                    unpacked_x as u32,
                    y as u32,
                    util::image::enc565_decode(util::bytes::read_u16(pixel, 0).unwrap()).into(),
                );
            }
        }

        image
    }

    pub fn write_png_to_file(&self, path: &Path) -> Result<(), Box<dyn Error>> {
        let image = self.as_rgb_image();
        util::image::write_png_to_file(&image, path)
    }

    pub fn from_image(image: &RgbImage) -> Result<Sprite, Box<dyn Error>> {
        let dimensions = SpriteDimensionsEntry {
            width: image.width() as u16,
            height: image.height() as u16,
        };
        let mut packed_pixel_data =
            vec![0u8; dimensions.width as usize * dimensions.height as usize * 2];
        let mut i = 0usize;
        for y in 0..image.height() {
            for x in 0..image.width() {
                let pixel = image.get_pixel(x, y);
                let red = util::image::LOOKUP_TABLE_8_BIT_TO_5_BIT[pixel[0] as usize]
                    .ok_or("Image contains invalid RGB565 color...")?;
                let green = util::image::LOOKUP_TABLE_8_BIT_TO_6_BIT[pixel[1] as usize]
                    .ok_or("Image contains invalid RGB565 color...")?;
                let blue = util::image::LOOKUP_TABLE_8_BIT_TO_5_BIT[pixel[2] as usize]
                    .ok_or("Image contains invalid RGB565 color...")?;
                let mut packed_pixel = Rgb565::pack_565((red, green, blue));
                packed_pixel_data[i] = (packed_pixel & 0xff) as u8;
                packed_pixel_data[i + 1] = ((packed_pixel & 0xff00) >> 8) as u8;
                i += 2;
            }
        }
        Ok(Sprite {
            dimensions,
            pixels: packed_pixel_data,
        })
    }
}

#[derive(Clone, Debug, Deref, DerefMut, Default, PartialEq, Eq)]
pub struct Sprites(Vec<Sprite>);

impl Sprites {
    pub const SECTION_START: usize = 0x100_000;
    pub const TABLE_START: usize = 0x40;
    pub const PIXEL_POINTER_TABLE_START: usize = 0x4C;
    pub const FINAL_OFFSET_LOCATION: usize = 0x18;
    pub const NUMBER_OF_SPRITES_LOCATION: usize = 0x48;
    pub const POINTER_LOCATION: usize = Sprites::NUMBER_OF_SPRITES_LOCATION + 4;
    pub const TERMINATION_BYTES_OF_POINTER_TABLE: usize = 0x18;
    pub const TERMINATION_BYTES: usize = 0xFFFFFF02;
    pub const MAGIC_STRING: [u8; 25] = [
        71, 80, 95, 83, 80, 73, 70, 73, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 148,
    ];
    pub fn from_bytes_and_dimensions(
        bytes: &[u8],
        dimensions: &SpriteDimensions,
    ) -> Result<Sprites, Box<dyn Error>> {
        let text = &bytes[0..=Sprites::FINAL_OFFSET_LOCATION];
        let text2 = String::from_utf8_lossy(text);
        let final_offset = util::bytes::read_u32(&bytes[Sprites::FINAL_OFFSET_LOCATION..], 0)?;
        let sprite_count = util::bytes::read_u32(&bytes[Sprites::NUMBER_OF_SPRITES_LOCATION..], 0)?;
        let sprites_end_location = Sprites::POINTER_LOCATION + (4 * sprite_count) as usize;
        let mut pointers: Vec<u32> = Vec::new();
        for chunk in bytes[Sprites::POINTER_LOCATION..sprites_end_location].chunks_exact(4) {
            pointers.push(util::bytes::read_u32(chunk, 0)?);
        }
        let end_signal = util::bytes::read_u32(&bytes[sprites_end_location..], 0)?;
        let sprites_data_start_location = sprites_end_location + 4;
        let mut sprites: Vec<Sprite> = Vec::new();
        for (i, pointer) in pointers.into_iter().enumerate() {
            let dims = dimensions[i];
            let size: usize = dims.width as usize * dims.height as usize * 2;
            let this_sprite_data_start_location = pointer as usize;
            let this_sprite_data_end_location: usize = this_sprite_data_start_location + size;
            let sprite_data: Vec<u8> =
                bytes[this_sprite_data_start_location..this_sprite_data_end_location].to_vec();
            sprites.push(Sprite {
                dimensions: dims,
                pixels: sprite_data,
            });
        }
        Ok(Sprites(sprites))
    }

    fn from_directory(
        dir_path: &Path,
        indexed_images: Option<&mut HashMap<usize, RgbImage>>,
        reject_invalid_colors: bool,
    ) -> Result<Sprites, Box<dyn Error>> {
        let mut sprites: Vec<Sprite> = Vec::new();
        let mut sprites_with_index: HashMap<usize, RgbImage>;
        let indexed_images = match indexed_images {
            Some(map) => map,
            None => {
                sprites_with_index = HashMap::new();
                &mut sprites_with_index
            }
        };

        for entry in fs::read_dir(dir_path)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                let path = entry.path();
                let stem = path.file_stem();
                if let Some(stem) = stem {
                    if let Some(string) = stem.to_str() {
                        if let Ok(i) = string.parse::<usize>() {
                            if indexed_images.contains_key(&i) {
                                debug!(
                                    "index {} already in image map, skipping reading {}",
                                    i,
                                    path.display()
                                );
                            } else {
                                if let Some(sprite) =
                                    util::image::read_png_from_file(&path, reject_invalid_colors)?
                                {
                                    indexed_images.insert(i, sprite);
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(max_key) = indexed_images.keys().max() {
            for i in 0..=*max_key {
                let image = indexed_images
                    .remove(&i)
                    .ok_or::<String>(format!("Missing image for index {}", i).into())?;
                let sprite = Sprite::from_image(&image)?;
                sprites.push(sprite);
            }
        }
        Ok(Sprites(sprites))
    }

    pub fn to_bytes(&self) -> Result<(Vec<u8>, Vec<u8>), Box<dyn Error>> {
        let mut sprites_dimensions_bytes = vec![0u8; 0x1_0000];
        let mut sprites_bytes = vec![0u8; 0x10_0000];
        let sprite_count = self.len();
        let mut sprite_pointer_entry_location = Self::PIXEL_POINTER_TABLE_START;
        let mut sprite_offset: usize = Self::PIXEL_POINTER_TABLE_START
            + sprite_count * SpriteDimensionsEntry::LENGTH_BYTES
            + 4;
        // pub const SECTION_START: usize = 0x100_000;
        // pub const TABLE_START: usize = 0x40;
        // pub const PIXEL_POINTER_TABLE_START: usize = 0x4C;
        // pub const FINAL_OFFSET_LOCATION: usize = 0x18;
        // pub const NUMBER_OF_SPRITES_LOCATION: usize = 0x48;
        // pub const POINTER_LOCATION: usize = Sprites::NUMBER_OF_SPRITES_LOCATION + 4;
        // pub const TERMINATION_BYTES_OF_POINTER_TABLE: usize = 0x18;
        // pub const TERMINATION_BYTES: usize = 0xFFFFFF02;
        copy_in(
            &mut sprites_bytes,
            0,
            Self::MAGIC_STRING.len(),
            &Self::MAGIC_STRING,
        )?;
        copy_in(
            &mut sprites_bytes,
            Self::TABLE_START,
            4,
            &1_u32.to_le_bytes(),
        )?;
        copy_in(
            &mut sprites_bytes,
            Self::TABLE_START + 4,
            4,
            &(Self::NUMBER_OF_SPRITES_LOCATION as u32).to_le_bytes(),
        )?;
        copy_in(
            &mut sprites_bytes,
            Self::NUMBER_OF_SPRITES_LOCATION,
            4,
            &(self.len() as u32).to_le_bytes(),
        )?;
        for (i, sprite) in self.iter().enumerate() {
            let dimensions_offset = i * SpriteDimensionsEntry::LENGTH_BYTES;
            let sprite_dimensions_bytes = sprite.dimensions.to_bytes()?;
            copy_in(
                &mut sprites_dimensions_bytes,
                dimensions_offset,
                SpriteDimensionsEntry::LENGTH_BYTES,
                &sprite_dimensions_bytes,
            )?;
            copy_in(
                &mut sprites_bytes,
                sprite_pointer_entry_location,
                4,
                &(sprite_offset as u32).to_le_bytes(),
            )?;

            if sprites_bytes.len() < sprite_offset + sprite.pixels.len() {
                sprites_bytes.resize(sprite_offset + sprite.pixels.len(), 0u8);
            }

            copy_in(
                &mut sprites_bytes,
                sprite_offset,
                sprite.pixels.len(),
                &sprite.pixels,
            )?;

            //println!("{:3} {:x} {}", i, sprite_pointer_entry_location, sprite_offset);
            sprite_pointer_entry_location += SpriteDimensionsEntry::LENGTH_BYTES;
            sprite_offset += sprite.pixels.len();
        }

        if sprites_bytes.len() < sprite_offset + 4 {
            sprites_bytes.resize(sprite_offset + 4, 0u8);
        }

        copy_in(
            &mut sprites_bytes,
            sprite_offset,
            4,
            &(Self::TERMINATION_BYTES as u32).to_le_bytes(),
        )?;

        copy_in(
            &mut sprites_bytes,
            sprite_pointer_entry_location,
            4,
            &(sprite_offset as u32).to_le_bytes(),
        )?;
        copy_in(
            &mut sprites_bytes,
            Self::FINAL_OFFSET_LOCATION,
            4,
            &(sprite_offset as u32).to_le_bytes(),
        )?;

        Ok((sprites_dimensions_bytes, sprites_bytes))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DIM {
    pub metadata: Metadata,
    pub stats: Stats,
    pub evolution_requirements: EvolutionRequirements,
    pub adventures: Adventures,
    pub attribute_fusions: AttributeFusions,
    pub specific_fusion: Option<SpecificFusion>,
    pub sprites: Sprites,
}

impl DIM {
    pub const SIZE_BYTES: usize = 0x40_0000;
    pub fn from_bytes(bytes: &[u8]) -> Result<DIM, Box<dyn Error>> {
        let metadata = Metadata::from_bytes(bytes)?;
        let stats = Stats::from_bytes(&bytes[Stats::SECTION_START..])?;
        let evolution_requirements =
            EvolutionRequirements::from_bytes(&bytes[EvolutionRequirements::SECTION_START..])?;
        let adventures = Adventures::from_bytes(&bytes[Adventures::SECTION_START..])?;
        let sprite_dimensions =
            SpriteDimensions::from_bytes(&bytes[SpriteDimensions::SECTION_START..])?;
        let attribute_fusions =
            AttributeFusions::from_bytes(&bytes[AttributeFusions::SECTION_START..])?;
        let specific_fusions =
            SpecificFusions::from_bytes(&bytes[SpecificFusions::SECTION_START..])?;
        let specific_fusion = specific_fusions[0];
        let sprites = Sprites::from_bytes_and_dimensions(
            &bytes[Sprites::SECTION_START..],
            &sprite_dimensions,
        )?;
        Ok(DIM {
            metadata,
            stats,
            evolution_requirements,
            adventures,
            attribute_fusions,
            specific_fusion,
            sprites,
        })
    }

    pub fn from_image_file(file_path: &Path) -> Result<DIM, Box<dyn Error>> {
        let mut bytes = read(file_path)?;

        if bytes.len() != DIM_SIZE {
            return Err("Invalid file length for DIM".into());
        }

        for byte in bytes.iter_mut() {
            *byte = !(*byte);
        }

        let bytes = bytes;

        let dim = DIM::from_bytes(&bytes)?;

        Ok(dim)
    }

    pub fn to_image_file(&self, file_path: &Path) -> Result<(), Box<dyn Error>> {
        let mut bytes = self.to_bytes()?;

        for byte in bytes.iter_mut() {
            *byte = !(*byte);
        }

        write_atomic::write_file(file_path, &bytes)?;

        Ok(())
    }

    pub fn sanity_check(&self) -> Result<(), Box<dyn Error>> {
        self.stats.sanity_check(&self)?;
        Ok(())
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        self.sanity_check()?;
        let mut bytes: Vec<u8> = vec![0; DIM::SIZE_BYTES];
        let header = self.metadata.header.to_bytes()?;
        copy_in(&mut bytes, Header::SECTION_START, header.len(), &header)?;

        let stats = self.stats.to_bytes()?;
        copy_in(&mut bytes, Stats::SECTION_START, stats.len(), &stats)?;

        let evolution_requirements = self.evolution_requirements.to_bytes()?;
        copy_in(
            &mut bytes,
            EvolutionRequirements::SECTION_START,
            evolution_requirements.len(),
            &evolution_requirements,
        )?;

        let adventures = self.adventures.to_bytes()?;
        copy_in(
            &mut bytes,
            Adventures::SECTION_START,
            adventures.len(),
            &adventures,
        )?;

        let fusions = self.attribute_fusions.to_bytes()?;
        copy_in(
            &mut bytes,
            AttributeFusions::SECTION_START,
            fusions.len(),
            &fusions,
        )?;

        let specific_fusion = match self.specific_fusion {
            Some(specific_fusion) => specific_fusion,
            None => SpecificFusion::default(),
        };

        copy_in(
            &mut bytes,
            SpecificFusions::SECTION_START,
            SpecificFusion::LENGTH_BYTES,
            &specific_fusion.to_bytes()?,
        )?;

        let (sprites_dim_bytes, sprites_bytes) = self.sprites.to_bytes()?;

        copy_in(
            &mut bytes,
            SpriteDimensions::SECTION_START,
            sprites_dim_bytes.len(),
            &sprites_dim_bytes,
        )?;
        copy_in(
            &mut bytes,
            Sprites::SECTION_START,
            sprites_bytes.len(),
            &sprites_bytes,
        )?;

        let checksum = Self::calculate_checksum(&bytes);
        copy_in(
            &mut bytes,
            Metadata::CHECKSUM_LOCATION,
            2,
            &checksum.to_le_bytes(),
        )?;

        Ok(bytes)
    }

    pub fn dump_to_directory(
        &self,
        dir_path: &Path,
        sprite_sheets: bool,
    ) -> Result<(), Box<dyn Error>> {
        fs::create_dir_all(&dir_path)?;
        write_atomic::write_file(
            dir_path.join("metadata.json"),
            &serde_json::to_vec_pretty(&self.metadata)?,
        )?;

        let mut used_sprites = SYSTEM_SPRITES;
        let mut character_sprites_offset: [u16; Stats::MAX_ENTRIES] = [0u16; Stats::MAX_ENTRIES];
        let mut character_dir_path: [Option<PathBuf>; Stats::MAX_ENTRIES] =
            std::array::from_fn(|_| None);

        for (i, entry) in self.stats.iter().enumerate() {
            character_sprites_offset[i] = used_sprites;
            match entry {
                Some(character) => {
                    let character_sprite_offset = used_sprites;
                    let character_sprite_count = stage_sprites(character.stage);
                    used_sprites += character_sprite_count;
                    let character_dir = dir_path.join(format!("characters/{:02}", i));
                    fs::create_dir_all(&character_dir)?;
                    let character_sprites_dir = character_dir.join("sprites");
                    let character_sprite_sheet_path = character_sprites_dir.join("spritesheet.png");
                    let mut sprite_sheet = match sprite_sheets {
                        true => Some(sprite_sheet::SpriteSheet::new()),
                        false => None,
                    };
                    fs::create_dir_all(&character_sprites_dir)?;
                    for (sprite_i, sprite) in self.sprites[character_sprite_offset as usize..]
                        .iter()
                        .take(character_sprite_count as usize)
                        .enumerate()
                    {
                        if let Some(stage) = character.stage {
                            let sprite_image = sprite.as_rgb_image();
                            if let Some(ref mut sprite_sheet) = sprite_sheet {
                                sprite_sheet.collect_sprite(
                                    &sprite_image,
                                    stage,
                                    sprite_i as u16,
                                )?;
                            }
                            let sprite_png_file =
                                character_sprites_dir.join(format!("{:02}.png", sprite_i));
                            util::image::write_png_to_file(&sprite_image, &sprite_png_file)?;
                        }
                    }
                    if let Some(sprite_sheet) = sprite_sheet {
                        util::image::write_png_to_file(
                            &sprite_sheet.image,
                            &character_sprite_sheet_path,
                        )?;
                    }
                    write_atomic::write_file(
                        character_dir.join("stats.json"),
                        &serde_json::to_vec_pretty(&character)?,
                    )?;
                    character_dir_path[i] = Some(character_dir);
                }
                _ => {}
            }
        }

        let adventures_dir = dir_path.join("adventures");
        fs::create_dir_all(&adventures_dir)?;
        for (fusion_i, adventure) in self.adventures.iter().enumerate() {
            match adventure {
                Some(adventure) => {
                    write_atomic::write_file(
                        adventures_dir.join(format!("{:02}.json", fusion_i)),
                        &serde_json::to_vec_pretty(&adventure)?,
                    )?;
                }
                _ => {}
            }
        }

        let evolution_requirements_dir = dir_path.join("evolution_requirements");
        fs::create_dir_all(&evolution_requirements_dir)?;
        for (fusion_i, evolution_requirement) in self.evolution_requirements.iter().enumerate() {
            match evolution_requirement {
                Some(evolution_requirement) => {
                    write_atomic::write_file(
                        evolution_requirements_dir.join(format!("{:02}.json", fusion_i)),
                        &serde_json::to_vec_pretty(&evolution_requirement)?,
                    )?;
                }
                _ => {}
            }
        }

        let attribute_fusions_dir = dir_path.join("attribute_fusions");
        fs::create_dir_all(&attribute_fusions_dir)?;
        for (fusion_i, attribute_fusion) in self.attribute_fusions.iter().enumerate() {
            match attribute_fusion {
                Some(attribute_fusion) => {
                    write_atomic::write_file(
                        attribute_fusions_dir.join(format!("{:02}.json", fusion_i)),
                        &serde_json::to_vec_pretty(&attribute_fusion)?,
                    )?;
                }
                _ => {}
            }
        }

        let sprite_dir = dir_path.join("sprites");
        fs::create_dir_all(&sprite_dir)?;
        for (i, sprite) in self
            .sprites
            .iter()
            .take(SYSTEM_SPRITES as usize)
            .enumerate()
        {
            let file_name = sprite_dir.join(&format!("{:02}.png", i));
            sprite.write_png_to_file(&file_name)?;
        }
        Ok(())
    }

    pub fn from_directory(
        dir_path: &Path,
        sprite_sheets: bool,
        reject_invalid_colors: bool,
    ) -> Result<DIM, Box<dyn Error>> {
        let metadata: Metadata = Metadata::from_json_file(&dir_path.join("metadata.json"))?;
        let stats: Stats = Stats::from_directory(&dir_path.join("characters"))?;
        let evolution_requirements: EvolutionRequirements =
            EvolutionRequirements::from_directory(&dir_path.join("evolution_requirements"))?;
        let adventures: Adventures = Adventures::from_directory(&dir_path.join("adventures"))?;
        let attribute_fusions: AttributeFusions =
            AttributeFusions::from_directory(&dir_path.join("attribute_fusions"))?;
        let mut sprites =
            Sprites::from_directory(&dir_path.join("sprites"), None, reject_invalid_colors)?;
        if sprites.len() != 10 {
            return Err("Invalid number of system sprite images".into());
        }
        for (i, stat) in stats.iter().enumerate() {
            if let Some(stat) = stat {
                let char_sprite_dir = dir_path.join(format!("characters/{:02}/sprites", i));
                let character_sprite_sheet_path = char_sprite_dir.join("spritesheet.png");
                let sprite_sheet = sprite_sheet::SpriteSheet::from_image_file(
                    &character_sprite_sheet_path,
                    false,
                )?;
                let mut index_images = match sprite_sheet {
                    Some(sprite_sheet) => {
                        Some(sprite_sheet.extract_sprites(stat.stage.ok_or("")?)?)
                    }
                    None => None,
                };
                let expected_sprite_count = stage_sprites(stat.stage);
                let mut char_sprites = match index_images {
                    Some(mut index_images) => Sprites::from_directory(
                        &char_sprite_dir,
                        Some(&mut index_images),
                        reject_invalid_colors,
                    )?,
                    None => Sprites::from_directory(&char_sprite_dir, None, reject_invalid_colors)?,
                };
                if expected_sprite_count as usize != char_sprites.len() {
                    return Err("Invalid number of images for character".into());
                }
                sprites.append(&mut char_sprites);
            }
        }
        let specific_fusion: Option<SpecificFusion> = None;
        Ok(DIM {
            metadata,
            stats,
            evolution_requirements,
            adventures,
            attribute_fusions,
            specific_fusion,
            sprites,
        })
    }

    pub fn calculate_checksum(bytes: &[u8]) -> u16 {
        let locations_to_skip = [0x1_0000 as usize, 0x1_0002, 0x1_0004, 0x1_0006, 0x3f_fffe];
        let bytes_to_check = &bytes[0..0x3f_fffe];
        let mut sum: u16 = 0;
        for i in (0..0x400_000).step_by(2) {
            let cur_num = util::bytes::read_u16(bytes, i).unwrap();
            if !locations_to_skip.contains(&i) {
                sum = sum.wrapping_add(cur_num);
            }
        }
        sum
    }
}
