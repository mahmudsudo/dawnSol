use anyhow::{bail, Context, Result};
use ed25519_dalek::SigningKey;
use solana_sdk::signature::{Keypair, Signer};
use std::{fs::{self, OpenOptions}, io::Write, os::unix::fs::OpenOptionsExt, path::Path};

/// Persist a standard Solana 64-byte keypair JSON array, mode 0600, without overwriting.
pub fn save_recovered_keypair(seed: &[u8; 32], path: &Path) -> Result<()> {
    let signing = SigningKey::from_bytes(seed);
    let public = signing.verifying_key().to_bytes();
    let mut bytes = [0u8; 64];
    bytes[..32].copy_from_slice(seed);
    bytes[32..].copy_from_slice(&public);
    let keypair = Keypair::from_bytes(&bytes).context("validating recovered Solana keypair")?;
    if keypair.pubkey().to_bytes() != public { bail!("recovered keypair public-key validation failed"); }
    let payload = serde_json::to_vec(&bytes)?;

    match OpenOptions::new().write(true).create_new(true).mode(0o600).open(path) {
        Ok(mut file) => {
            if let Err(error) = file.write_all(&payload).and_then(|_| file.write_all(b"\\n")).and_then(|_| file.sync_all()) {
                drop(file);
                let _ = fs::remove_file(path);
                return Err(error).with_context(|| format!("writing recovered keypair {}", path.display()));
            }
            if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
                OpenOptions::new().read(true).open(parent)?.sync_all()?;
            }
            eprintln!("Recovered keypair saved locally (0600): {}", path.display());
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            // A previous interrupted run may already have saved the exact same candidate.
            let existing: Vec<u8> = serde_json::from_slice(&fs::read(path).context("reading existing recovered-key file")?)
                .context("parsing existing recovered-key file")?;
            if existing.as_slice() == bytes {
                eprintln!("Matching recovered keypair already exists at {}", path.display());
                Ok(())
            } else {
                bail!("{} already exists and does not match this candidate; refusing to overwrite", path.display())
            }
        }
        Err(error) => Err(error).with_context(|| format!("creating recovered keypair {}", path.display())),
    }
}
