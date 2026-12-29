use anyhow::{bail, ensure, Context, Result};
use clap::Parser;
use dawn_solver::{claim, puzzle, search, wallet};
use solana_sdk::signature::{read_keypair_file, Keypair, Signer};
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
    /// Local Solana fee-payer keypair JSON file.
    #[arg(long, conflicts_with = "fee_payer_hex_prompt")]
    fee_payer: Option<PathBuf>,
    /// Prompt securely for a Phantom key encoded as hex or base58.
    #[arg(long, conflicts_with = "fee_payer")]
    fee_payer_hex_prompt: bool,
    /// Where to save the recovered keypair if claiming is disabled or the transfer fails.
    #[arg(long, default_value = "dawn-recovered-keypair.json")]
    recovered_keypair: PathBuf,
}

fn keypair_from_secret_bytes(bytes: &[u8]) -> Result<Keypair> {
    let seed: [u8; 32] = match bytes.len() {
        32 => bytes.try_into().expect("length checked"),
        64 => {
            let seed: [u8; 32] = bytes[..32].try_into().expect("length checked");
            let signing = ed25519_dalek::SigningKey::from_bytes(&seed);
            ensure!(
                signing.verifying_key().to_bytes().as_slice() == &bytes[32..],
                "64-byte key's public-key half does not match its seed"
            );
            seed
        }
        _ => bail!("decoded key must be 32 or 64 bytes; got {}", bytes.len()),
    };
    let signing = ed25519_dalek::SigningKey::from_bytes(&seed);
    let mut keypair_bytes = [0u8; 64];
    keypair_bytes[..32].copy_from_slice(&seed);
    keypair_bytes[32..].copy_from_slice(&signing.verifying_key().to_bytes());
    Keypair::try_from(&keypair_bytes[..]).context("constructing fee-payer keypair")
}

fn decode_fee_payer_secret(input: &str) -> Result<Keypair> {
    let trimmed = input.trim();
    let without_prefix = trimmed.strip_prefix("0x").or_else(|| trimmed.strip_prefix("0X")).unwrap_or(trimmed);

    // Hex is unambiguous at the standard 32-byte / 64-byte lengths. Phantom's
    // exported Solana private key is commonly base58, so accept that as well.
    let looks_hex = (without_prefix.len() == 64 || without_prefix.len() == 128)
        && without_prefix.bytes().all(|b| b.is_ascii_hexdigit());

    if looks_hex {
        let mut bytes = Vec::with_capacity(without_prefix.len() / 2);
        for pair in without_prefix.as_bytes().chunks_exact(2) {
            let digit = |b: u8| -> Result<u8> {
                match b {
                    b'0'..=b'9' => Ok(b - b'0'),
                    b'a'..=b'f' => Ok(b - b'a' + 10),
                    b'A'..=b'F' => Ok(b - b'A' + 10),
                    _ => bail!("invalid hexadecimal digit"),
                }
            };
            bytes.push((digit(pair[0])? << 4) | digit(pair[1])?);
        }
        return keypair_from_secret_bytes(&bytes).context("invalid hexadecimal private key");
    }

    let bytes = bs58::decode(trimmed)
        .into_vec()
        .context("input is neither 64/128-character hex nor valid base58")?;
    keypair_from_secret_bytes(&bytes).context("invalid base58 Solana private key")
}

fn load_fee_payer(args: &Args) -> Result<Keypair> {
    if let Some(path) = &args.fee_payer {
        return read_keypair_file(path)
            .map_err(|e| anyhow::anyhow!("Could not read fee-payer keypair {}: {e}", path.display()));
    }
    if args.fee_payer_hex_prompt {
        let secret = rpassword::prompt_password("Paste Phantom private key (hex or base58, input hidden): ")
            .context("reading fee-payer key")?;
        return decode_fee_payer_secret(&secret).context("invalid Phantom fee-payer private key");
    }
    bail!("claiming requires either --fee-payer /path/to/keypair.json or --fee-payer-hex-prompt")
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.claim && args.fee_payer.is_none() && !args.fee_payer_hex_prompt {
        bail!("--claim requires --fee-payer or --fee-payer-hex-prompt");
    }
    if !args.claim && (args.fee_payer.is_some() || args.fee_payer_hex_prompt) {
        bail!("fee-payer options are only used with --claim");
    }

    let puzzle = puzzle::Puzzle::dawn()?;
    let fee_payer = if args.claim {
        let payer = load_fee_payer(&args)?;
        ensure!(payer.pubkey().to_string() != puzzle.address, "fee payer must be a different wallet from the Dawn target");
        eprintln!("Fee payer loaded and validated: {}", payer.pubkey());
        Some(payer)
    } else {
        None
    };

    if args.claim && args.recovered_keypair.exists() {
        let recovered = read_keypair_file(&args.recovered_keypair)
            .map_err(|e| anyhow::anyhow!("Could not read saved recovered keypair {}: {e}", args.recovered_keypair.display()))?;
        ensure!(recovered.pubkey().to_string() == puzzle.address, "saved recovered keypair does not match Dawn target; refusing to use it");
        let bytes = recovered.to_bytes();
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&bytes[..32]);
        claim::transfer_all_wbtc(&args.rpc, &puzzle, &seed, fee_payer.as_ref().expect("claim requires fee payer"))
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

    wallet::save_recovered_keypair(&seed, &args.recovered_keypair)?;
    eprintln!("Exact public-key match found at candidate index {candidate_index}.");
    search::mark_progress(&args.checkpoint, &puzzle, candidate_index + 1)?;

    if args.claim {
        claim::transfer_all_wbtc(&args.rpc, &puzzle, &seed, fee_payer.as_ref().expect("claim requires fee payer"))
            .context("wBTC claim failed; recovered keypair remains saved locally")?;
        search::mark_progress(&args.checkpoint, &puzzle, 1u64 << puzzle.unknown_positions.len())?;
        if let Err(error) = std::fs::remove_file(&args.recovered_keypair) {
            eprintln!("WARNING: transfer succeeded, but could not remove recovered private key file {}: {error}", args.recovered_keypair.display());
        } else {
            eprintln!("Claim confirmed; local recovered-key file removed.");
        }
    } else {
        eprintln!("Claim not requested. Recovered keypair remains at {}", args.recovered_keypair.display());
    }
    Ok(())
}
