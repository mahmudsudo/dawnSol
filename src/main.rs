use anyhow::{Context, Result};
use clap::Parser;
use dawn_solver::{claim, puzzle, search, wallet};
use solana_sdk::signature::{read_keypair_file, Signer};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "dawn-solver", about = "Local Dawn 52-bit Solana puzzle solver")]
struct Args {
    /// Number of CPU worker threads (0 = available logical CPUs)
    #[arg(long, default_value_t = 0)]
    workers: usize,
    /// Checkpoint file; search resumes from its next_candidate value
    #[arg(long, default_value = "dawn.checkpoint.json")]
    checkpoint: PathBuf,
    /// Number of candidates processed per checkpoint interval
    #[arg(long, default_value_t = 1_048_576)]
    chunk_size: u64,
    /// RPC endpoint (defaults to public Solana mainnet)
    #[arg(long, default_value = "https://api.mainnet-beta.solana.com")]
    rpc: String,
    /// Enable transfer after an exact public-key match. Without this flag, no transaction is sent.
    #[arg(long)]
    claim: bool,
    /// Local Solana fee-payer keypair JSON file. Required with --claim.
    #[arg(long)]
    fee_payer: Option<PathBuf>,
    /// Where to save the recovered keypair if claiming is disabled or the transfer fails.
    #[arg(long, default_value = "dawn-recovered-keypair.json")]
    recovered_keypair: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.claim && args.fee_payer.is_none() {
        anyhow::bail!("--claim requires --fee-payer /path/to/fee-payer.json");
    }

    let puzzle = puzzle::Puzzle::dawn()?;

    // If a previous run saved the recovered key but the claim failed or the host
    // shut down during submission, retry the claim directly instead of searching again.
    if args.claim && args.recovered_keypair.exists() {
        let recovered = read_keypair_file(&args.recovered_keypair)
            .map_err(|e| anyhow::anyhow!("Could not read saved recovered keypair {}: {e}", args.recovered_keypair.display()))?;
        if recovered.pubkey().to_string() != puzzle.address {
            anyhow::bail!("saved recovered keypair does not match Dawn target; refusing to use it");
        }
        let bytes = recovered.to_bytes();
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&bytes[..32]);
        let payer_path = args.fee_payer.as_ref().expect("validated above");
        let fee_payer = read_keypair_file(payer_path)
            .map_err(|e| anyhow::anyhow!("Could not read fee-payer keypair {}: {e}", payer_path.display()))?;
        claim::transfer_all_wbtc(&args.rpc, &puzzle, &seed, &fee_payer)
            .context("claim retry failed; recovered keypair remains saved locally")?;
        search::mark_progress(&args.checkpoint, &puzzle, 1u64 << puzzle.unknown_positions.len())?;
        if let Err(error) = std::fs::remove_file(&args.recovered_keypair) {
            eprintln!("WARNING: claim confirmed but recovered key file could not be removed: {error}");
        } else {
            eprintln!("Claim confirmed; local recovered-key file removed.");
        }
        return Ok(());
    }
    let workers = if args.workers == 0 {
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
    } else {
        args.workers
    };
    eprintln!(
        "Dawn solver | {} unknown bits | {} candidates | {workers} CPU workers",
        puzzle.unknown_positions.len(),
        1u64 << puzzle.unknown_positions.len()
    );
    eprintln!("Target wallet: {}", puzzle.address);
    eprintln!("The commitment is retained as metadata; its hash construction is not specified.");

    let found = search::run(&puzzle, workers, args.chunk_size, &args.checkpoint)?;
    let Some((candidate_index, seed)) = found else {
        eprintln!("Search exhausted without a matching public key.");
        return Ok(());
    };

    // Save before attempting any network operation. If sending or confirmation fails,
    // the owner retains a local Solana CLI-compatible keypair file.
    wallet::save_recovered_keypair(&seed, &args.recovered_keypair)?;
    eprintln!("Exact public-key match found at candidate index {candidate_index}.");
    // Commit progress only after the private key backup is durable. A crash before
    // this point repeats at most the current chunk; a crash after it resumes after the hit.
    search::mark_progress(&args.checkpoint, &puzzle, candidate_index + 1)?;

    if args.claim {
        let payer_path = args.fee_payer.as_ref().expect("validated above");
        let fee_payer = read_keypair_file(payer_path)
            .map_err(|e| anyhow::anyhow!("Could not read fee-payer keypair {}: {e}", payer_path.display()))?;
        if fee_payer.pubkey().to_string() == puzzle.address {
            anyhow::bail!("fee payer must be a different wallet; recovered keypair remains saved");
        }

        // Keep the recovered key file if the claim path returns any error.
        claim::transfer_all_wbtc(&args.rpc, &puzzle, &seed, &fee_payer)
            .context("wBTC claim failed; recovered keypair remains saved locally")?;

        search::mark_progress(&args.checkpoint, &puzzle, 1u64 << puzzle.unknown_positions.len())?;
        if let Err(error) = std::fs::remove_file(&args.recovered_keypair) {
            eprintln!(
                "WARNING: transfer succeeded, but could not remove recovered private key file {}: {error}",
                args.recovered_keypair.display()
            );
        } else {
            eprintln!("Claim confirmed; local recovered-key file removed.");
        }
    } else {
        eprintln!(
            "Claim not requested. Recovered keypair remains at {}",
            args.recovered_keypair.display()
        );
    }
    Ok(())
}
