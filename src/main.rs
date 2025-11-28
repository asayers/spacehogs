mod breakdown;

use crate::breakdown::Breakdown;
use anyhow::Result;
use bpaf::Bpaf;
use std::{fs::File, path::PathBuf};

#[derive(Bpaf, Clone)]
#[bpaf(options, fallback_to_usage)]
struct Opts {
    #[bpaf(short, long, fallback(1024))]
    min_size: usize,
    #[bpaf(positional("PATH"))]
    file: Option<PathBuf>,
}

pub fn main() -> Result<()> {
    let opts = opts().run();
    crate::breakdown::MIN_SIZE.set(opts.min_size).unwrap();
    let breakdown: Breakdown = match opts.file {
        Some(path) => ron::de::from_reader(File::open(path)?)?,
        None => ron::de::from_reader(std::io::stdin())?,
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
