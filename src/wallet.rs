use anyhow::{bail, Context, Result};
use solana_sdk::signature::{Keypair, Signer};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

/// Persist a recovered Solana keypair as the standard 64-byte JSON keypair array.
/// The file is created with mode 0600 and is never overwritten.
pub fn save_recovered_keypair(seed: &[u8; 32], path: &Path) -> Result<()> {
    let keypair = Keypair::from_seed(seed).context("constructing recovered keypair")?;
    let bytes = keypair.to_bytes();
    let checked = Keypair::from_bytes(&bytes).context("validating serialized recovered keypair")?;
    if checked.pubkey() != keypair.pubkey() {
        bail!("serialized keypair failed public-key validation");
    }

    let payload = serde_json::to_vec(&bytes).context("serializing Solana keypair")?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .with_context(|| format!("creating private key file {} (refusing to overwrite)", path.display()))?;

    if let Err(error) = file.write_all(&payload).and_then(|_| file.write_all(b"\n")).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error).with_context(|| format!("writing private key file {}", path.display()));
    }

    eprintln!("Recovered keypair saved locally with mode 0600: {}", path.display());
    Ok(())
}
