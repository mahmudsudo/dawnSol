use crate::puzzle::Puzzle;
use anyhow::{ensure, Context, Result};
use ed25519_dalek::SigningKey;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use solana_sdk::pubkey::Pubkey;
use std::{fs::{self, File, OpenOptions}, io::Write, path::Path, str::FromStr, time::{SystemTime, UNIX_EPOCH}};

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    version: u32,
    puzzle_fingerprint: String,
    next_candidate: u64,
    candidates_checked: u64,
    checksum: String,
}
impl Checkpoint {
    fn new(fingerprint: String, next: u64) -> Self {
        let mut c = Self { version: 1, puzzle_fingerprint: fingerprint, next_candidate: next, candidates_checked: next, checksum: String::new() };
        c.checksum = c.calculate_checksum();
        c
    }
    fn calculate_checksum(&self) -> String {
        let body = format!("{}:{}:{}:{}", self.version, self.puzzle_fingerprint, self.next_candidate, self.candidates_checked);
        format!("{:x}", Sha256::digest(body.as_bytes()))
    }
    fn validate(&self, fingerprint: &str, total: u64) -> Result<()> {
        ensure!(self.version == 1, "unsupported checkpoint version");
        ensure!(self.puzzle_fingerprint == fingerprint, "checkpoint belongs to a different puzzle");
        ensure!(self.next_candidate <= total, "checkpoint is beyond the search space");
        ensure!(self.candidates_checked == self.next_candidate, "checkpoint counters are inconsistent");
        ensure!(self.checksum == self.calculate_checksum(), "checkpoint checksum mismatch; refusing unsafe resume");
        Ok(())
    }
}

/// Durable atomic replacement: write+fsync temp, rename in same directory, fsync parent directory.
fn write_checkpoint_atomic(path: &Path, checkpoint: &Checkpoint) -> Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let name = path.file_name().context("checkpoint path has no filename")?.to_string_lossy();
    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let tmp = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), nonce));
    let bytes = serde_json::to_vec_pretty(checkpoint)?;
    let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)
        .with_context(|| format!("creating checkpoint temp file {}", tmp.display()))?;
    let write_result = file.write_all(&bytes).and_then(|_| file.write_all(b"\n")).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = write_result { let _ = fs::remove_file(&tmp); return Err(e).context("writing durable checkpoint temp file"); }
    fs::rename(&tmp, path).with_context(|| format!("atomically replacing {}", path.display()))?;
    File::open(parent).context("opening checkpoint directory for fsync")?.sync_all().context("fsync checkpoint directory")?;
    Ok(())
}

fn load_checkpoint(path: &Path, puzzle: &Puzzle, total: u64) -> Result<u64> {
    if !path.exists() { return Ok(0); }
    let data = fs::read(path).with_context(|| format!("reading checkpoint {}", path.display()))?;
    let cp: Checkpoint = serde_json::from_slice(&data).context("parsing checkpoint JSON")?;
    cp.validate(&puzzle.fingerprint(), total)?;
    Ok(cp.next_candidate)
}

fn format_duration(seconds: f64) -> String {
    if !seconds.is_finite() {
        return "unknown".to_string();
    }
    let total = seconds.max(0.0) as u64;
    let days = total / 86_400;
    let hours = (total % 86_400) / 3_600;
    let minutes = (total % 3_600) / 60;
    let secs = total % 60;
    if days > 0 {
        format!("{days}d {hours:02}h")
    } else if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes > 0 {
        format!("{minutes}m {secs:02}s")
    } else {
        format!("{secs}s")
    }
}

pub fn run(puzzle: &Puzzle, workers: usize, chunk_size: u64, checkpoint_path: &Path) -> Result<Option<(u64, [u8; 32])>> {
    ensure!(chunk_size > 0, "chunk size must be greater than zero");
    let pool = rayon::ThreadPoolBuilder::new().num_threads(workers.max(1)).build()?;
    let total = 1u64 << puzzle.unknown_positions.len();
    let mut next = load_checkpoint(checkpoint_path, puzzle, total)?;
    let start = next;
    let started = std::time::Instant::now();
    let target = Pubkey::from_str(&puzzle.address)?;
    eprintln!(
        "Search started at {next}/{total} ({:.6}%); progress is reported after each durable chunk.",
        next as f64 / total as f64 * 100.0
    );
    while next < total {
        let end = next.saturating_add(chunk_size).min(total);
        let found = pool.install(|| (next..end).into_par_iter().find_map_any(|index| {
            let seed = puzzle.seed_for_candidate(index);
            let public = SigningKey::from_bytes(&seed).verifying_key().to_bytes();
            if Pubkey::new_from_array(public) == target { Some((index, seed)) } else { None }
        }));
        if let Some(hit) = found {
            write_checkpoint_atomic(checkpoint_path, &Checkpoint::new(puzzle.fingerprint(), hit.0))?;
            return Ok(Some(hit));
        }
        next = end;
        write_checkpoint_atomic(checkpoint_path, &Checkpoint::new(puzzle.fingerprint(), next))?;

        let elapsed = started.elapsed().as_secs_f64();
        let checked = next - start;
        let rate = if elapsed > 0.0 { checked as f64 / elapsed } else { 0.0 };
        let remaining = total - next;
        let eta_seconds = if rate > 0.0 { remaining as f64 / rate } else { f64::INFINITY };
        eprintln!(
            "Progress: {next}/{total} ({:.6}%) | {:.0} candidates/s | elapsed {:.1}s | ETA {}",
            next as f64 / total as f64 * 100.0,
            rate,
            elapsed,
            format_duration(eta_seconds)
        );
    }
    Ok(None)
}

pub fn mark_progress(path: &Path, puzzle: &Puzzle, next_candidate: u64) -> Result<()> {
    let total = 1u64 << puzzle.unknown_positions.len();
    ensure!(next_candidate <= total, "progress exceeds search space");
    write_checkpoint_atomic(path, &Checkpoint::new(puzzle.fingerprint(), next_candidate))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checkpoint_roundtrip_and_checksum() {
        let p = Puzzle::dawn().unwrap();
        let cp = Checkpoint::new(p.fingerprint(), 1234);
        cp.validate(&p.fingerprint(), 1u64 << 52).unwrap();
        let mut bad = cp;
        bad.next_candidate += 1;
        assert!(bad.validate(&p.fingerprint(), 1u64 << 52).is_err());
    }
}
