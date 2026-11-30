use std::{env, fs, io::Cursor, path::Path};

use anyhow::{ensure, Context, Result};
use qbsdiff::{Bsdiff, Bspatch};
use sha2::{Digest, Sha256};

fn main() -> Result<()> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let [source, target, version, output] = arguments.as_slice() else {
        anyhow::bail!("usage: create_update_delta SOURCE TARGET SOURCE_VERSION OUTPUT_DIRECTORY");
    };
    let version = version.to_str().context("Invalid source version")?;
    let fields: Vec<_> = version
        .strip_prefix('v')
        .unwrap_or_default()
        .split('.')
        .collect();
    ensure!(
        fields.len() == 3 && fields.iter().all(|field| field.parse::<u32>().is_ok()),
        "Invalid source version"
    );

    let source = fs::read(source)?;
    let target = fs::read(target)?;
    let mut patch = Vec::new();
    Bsdiff::new(&source, &target).compare(&mut patch)?;
    if patch.len() * 4 > target.len() * 3 {
        println!(
            "Skipping {version}: {} byte delta for {} byte executable",
            patch.len(),
            target.len()
        );
        return Ok(());
    }

    let patcher = Bspatch::new(&patch)?;
    ensure!(
        patcher.hint_target_size() == target.len() as u64,
        "Patch target size mismatch"
    );
    let mut rebuilt = vec![0; target.len()];
    let written = patcher.apply(&source, Cursor::new(rebuilt.as_mut_slice()))?;
    ensure!(
        written == target.len() as u64 && rebuilt == target,
        "Patch reconstruction failed"
    );

    let digest = Sha256::digest(&source);
    let name = format!("AD-DM-from-{version}-{digest:x}.bsdiff");
    fs::write(Path::new(output).join(&name), &patch)?;
    println!(
        "{name}: {} bytes (full executable: {} bytes)",
        patch.len(),
        target.len()
    );
    Ok(())
}
