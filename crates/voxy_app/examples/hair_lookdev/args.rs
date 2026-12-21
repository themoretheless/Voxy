//! CLI argument parsing for the hair look-dev example (extracted from main to
//! keep the evidence driver under 1500 lines; behaviour unchanged).
use std::path::PathBuf;

use super::camera;
use super::{DEFAULT_FLAT_VIEWS, DEFAULT_HEIGHT, DEFAULT_OUT, DEFAULT_PRESETS, DEFAULT_WIDTH};

#[derive(Clone, Debug)]
pub(super) struct Args {
    pub(super) out_dir: PathBuf,
    pub(super) presets_dir: PathBuf,
    pub(super) references_png_dir: Option<PathBuf>,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) samples: u32,
    pub(super) jpeg_quality: u8,
    pub(super) only: Option<Vec<String>>,
    pub(super) views: Vec<String>,
    pub(super) views_explicit: bool,
    pub(super) macro_presets: Vec<String>,
    pub(super) flat_views: Vec<String>,
    pub(super) self_test: bool,
    pub(super) no_references: bool,
    pub(super) no_sheets: bool,
}

impl Args {
    pub(super) fn parse() -> Result<Self, String> {
        let mut args = Self {
            out_dir: PathBuf::from(DEFAULT_OUT),
            presets_dir: PathBuf::from("assets/characters/hair-presets"),
            references_png_dir: None,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            samples: 4,
            jpeg_quality: 93,
            only: None,
            views: camera::VIEWS.iter().map(|s| (*s).to_owned()).collect(),
            views_explicit: false,
            macro_presets: camera::MACRO_PRESETS
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            flat_views: DEFAULT_FLAT_VIEWS.iter().map(|s| (*s).to_owned()).collect(),
            self_test: false,
            no_references: false,
            no_sheets: false,
        };
        let split = |text: String| -> Vec<String> {
            text.split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        };
        let mut it = std::env::args().skip(1);
        while let Some(arg) = it.next() {
            let value = |it: &mut std::iter::Skip<std::env::Args>| -> Result<String, String> {
                it.next().ok_or_else(|| format!("{arg} requires a value"))
            };
            match arg.as_str() {
                "--out-dir" => args.out_dir = PathBuf::from(value(&mut it)?),
                "--presets-dir" => args.presets_dir = PathBuf::from(value(&mut it)?),
                "--references-png-dir" => {
                    args.references_png_dir = Some(PathBuf::from(value(&mut it)?));
                }
                "--width" => {
                    args.width = value(&mut it)?
                        .parse()
                        .map_err(|e| format!("--width: {e}"))?;
                }
                "--height" => {
                    args.height = value(&mut it)?
                        .parse()
                        .map_err(|e| format!("--height: {e}"))?;
                }
                "--samples" => {
                    args.samples = value(&mut it)?
                        .parse()
                        .map_err(|e| format!("--samples: {e}"))?;
                }
                "--jpeg-quality" => {
                    args.jpeg_quality = value(&mut it)?
                        .parse()
                        .map_err(|e| format!("--jpeg-quality: {e}"))?;
                }
                "--only" => args.only = Some(split(value(&mut it)?)),
                "--views" => {
                    args.views = split(value(&mut it)?);
                    args.views_explicit = true;
                }
                "--macro-presets" => args.macro_presets = split(value(&mut it)?),
                "--flat-views" => args.flat_views = split(value(&mut it)?),
                "--self-test" => args.self_test = true,
                "--no-references" => args.no_references = true,
                "--no-sheets" => args.no_sheets = true,
                "--help" | "-h" => {
                    println!(
                        "hair_lookdev [--out-dir DIR] [--presets-dir DIR] [--only a,b] [--views back,side,crown,detail,closeup] [--macro-presets braid,soft-waves,curly,chignon,wolf-cut] [--flat-views back,closeup] [--width W --height H --samples 4] [--jpeg-quality Q] [--references-png-dir DIR] [--no-references] [--no-sheets] [--self-test]  (default views = 5 base + 3 macro views for macro presets; explicit --views disables auto macros)"
                    );
                    std::process::exit(0);
                }
                other => return Err(format!("unknown argument {other}")),
            }
        }
        if args.width < 64 || args.height < 64 || args.samples == 0 || args.samples > 4 {
            return Err("invalid resolution or samples".into());
        }
        for view in args.views.iter().chain(args.flat_views.iter()) {
            if !camera::VIEWS.contains(&view.as_str())
                && !camera::MACRO_VIEWS.contains(&view.as_str())
            {
                return Err(format!(
                    "unknown view {view}; valid: {} or {}",
                    camera::VIEWS.join(","),
                    camera::MACRO_VIEWS.join(",")
                ));
            }
        }
        for preset in &args.macro_presets {
            if !DEFAULT_PRESETS.contains(&preset.as_str()) {
                return Err(format!("unknown macro preset {preset}"));
            }
        }
        if args.views.is_empty() {
            return Err("no views selected".into());
        }
        Ok(args)
    }
}
