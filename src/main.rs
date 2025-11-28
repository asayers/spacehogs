mod breakdown;

use crate::breakdown::Breakdown;
use anyhow::Result;
use bpaf::Bpaf;
use std::{fs::File, path::PathBuf};

/// Shows how much space is taken up by which parts of the file
#[derive(Bpaf, Clone)]
#[bpaf(options, fallback_to_usage)]
struct Opts {
    #[bpaf(external, optional)]
    format: Option<Format>,
    /// Paths smaller than this will be coalesced
    #[bpaf(short, long, fallback(1024), argument("BYTES"), display_fallback)]
    min_size: usize,
    /// File to read (reads from stdin if omitted)
    #[bpaf(positional("PATH"))]
    file: Option<PathBuf>,
}

#[derive(Clone, Bpaf)]
enum Format {
    /// Parse input as RON
    Ron,
    /// Parse input as JSON (default)
    Json,
}

pub fn main() -> Result<()> {
    let opts = opts().run();
    crate::breakdown::MIN_SIZE.set(opts.min_size).unwrap();
    let format = opts
        .format
        .or_else(|| match opts.file.as_ref()?.extension()?.to_str()? {
            "json" => Some(Format::Json),
            "ron" => Some(Format::Ron),
            _ => None,
        })
        .unwrap_or(Format::Json);
    let input: Box<dyn std::io::Read> = match &opts.file {
        Some(path) => Box::new(File::open(path)?),
        None => Box::new(std::io::stdin()),
    };
    let breakdown: Breakdown = match format {
        Format::Ron => ron::de::from_reader(input)?,
        Format::Json => serde_json::from_reader(input)?,
    };
    match breakdown {
        Breakdown::Leaf(x) => println!("{x}"),
        Breakdown::Map(xs) => {
            for (k, x) in xs {
                println!("{k}: {x}");
            }
        }
    }
    Ok(())
}
