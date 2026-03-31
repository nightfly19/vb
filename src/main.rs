#![allow(unused)]

use std::any::Any;
use std::error::Error;
use std::fs::read;
use std::io::{self};

use std::collections::HashMap;

use std::path::Path;

use std::io::Write;
use std::process::{Command, Stdio};

use std::fs;

use base64::prelude::*;

pub mod util;

use std::path::PathBuf;

use byteorder::{BigEndian, ByteOrder, LittleEndian};
use clap::{Parser, Subcommand};

pub mod dim;

use crate::util::image;

pub mod sprite_sheet;

#[derive(Parser, Debug)]
#[command(version)]
struct Args {
    /// Verbose output
    #[arg(short, long)]
    debug: bool,
    /// Generate spritesheets or load from them if they exist
    #[arg(short, long)]
    sprite_sheets: bool,
    #[arg(short, long)]
    /// Reject colors in images files that aren't strictly RGB565
    reject_invalid_colors: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Dump a DIM image into a directory
    Dump {
        dim_image: PathBuf,
        output_dir: PathBuf,
    },

    /// Compile a directory into a DIM image
    Compile {
        input_dir: PathBuf,
        dim_image: PathBuf,
    },
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or(match args.debug {
            true => "debug",
            false => "error",
        }),
    )
    .init();
    match args.command {
        Commands::Dump {
            ref dim_image,
            ref output_dir,
        } => {
            let mut dim = dim::DIM::from_image_file(&dim_image)?;
            dim.dump_to_directory(&output_dir, args.sprite_sheets)?;
        }
        Commands::Compile {
            ref input_dir,
            ref dim_image,
        } => {
            let mut dim = dim::DIM::from_directory(&input_dir, args.sprite_sheets, args.reject_invalid_colors)?;
            dim.to_image_file(dim_image)?;
        }
    }

    Ok(())
}
