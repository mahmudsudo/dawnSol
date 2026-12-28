use anyhow::{bail, Context, Result};
use ed25519_dalek::SigningKey;
use solana_sdk::signature::{Keypair, Signer};
use std::{fs::{self, File, OpenOptions}, io::Write, os::unix::fs::OpenOptionsExt, path::Path, time::{SystemTime, UNIX_EPOCH}};

/// Persist a standard Solana 64-byte keypair JSON array with mode 0600.
/// The temporary file is fsynced and hard-linked into place so a crash cannot
/// leave a truncated final key file. Existing files are never overwritten.
pub fn save_recovered_keypair(seed: &[u8; 32], path: &Path) -> Result<()> {
    let signing = SigningKey::from_bytes(seed);
    let public = signing.verifying_key().to_bytes();
    let mut bytes = [0u8; 64];
    bytes[..32].copy_from_slice(seed);
    bytes[32..].copy_from_slice(&public);
    let keypair = Keypair::try_from(&bytes[..]).context("validating recovered Solana keypair")?;
    if keypair.pubkey().to_bytes() != public { bail!("recovered keypair public-key validation failed"); }
    let payload = serde_json::to_vec(&bytes.to_vec())?;

    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path.file_name().context("recovered-key path has no filename")?.to_string_lossy();
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let temp = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), nonce));

    let result = (|| -> Result<()> {
        let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temp)
            .with_context(|| format!("creating temporary recovered-key file {}", temp.display()))?;
        file.write_all(&payload).context("writing temporary recovered-key file")?;
        file.write_all(b"\n")?;
        file.sync_all().context("fsync recovered-key temporary file")?;
        drop(file);

        match fs::hard_link(&temp, path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing: Vec<u8> = serde_json::from_slice(&fs::read(path).context("reading existing recovered-key file")?)
                    .context("parsing existing recovered-key file")?;
                if existing.as_slice() != &bytes[..] {
                    bail!("{} already exists and does not match this candidate; refusing to overwrite", path.display());
                }
                eprintln!("Matching recovered keypair already exists at {}", path.display());
            }
            Err(error) => return Err(error).with_context(|| format!("atomically installing recovered keypair at {}", path.display())),
        }
        fs::remove_file(&temp).context("removing temporary recovered-key file")?;
        File::open(parent)?.sync_all().context("fsync recovered-key directory")?;
        Ok(())
    })();

    if result.is_err() { let _ = fs::remove_file(&temp); }
    result?;
    eprintln!("Recovered keypair safely persisted locally (0600): {}", path.display());
    Ok(())
}
