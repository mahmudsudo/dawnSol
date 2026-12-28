use crate::puzzle::Puzzle;
use anyhow::{ensure, Context, Result};
use solana_client::rpc_client::RpcClient;
use solana_sdk::{commitment_config::CommitmentConfig, signature::Keypair, signer::Signer, transaction::Transaction};
use spl_associated_token_account::{get_associated_token_address, instruction::create_associated_token_account_idempotent};
use spl_token::state::{Account as TokenAccount, AccountState, Mint};
use solana_program::program_pack::Pack;

/// Transfer the complete verified classic-SPL wBTC balance to the fee payer's associated token account.
/// Both the source authority and fee-payer signatures are produced locally.
pub fn transfer_all_wbtc(rpc_url: &str, puzzle: &Puzzle, seed: &[u8; 32], fee_payer: &Keypair) -> Result<()> {
    let mut seed_and_pubkey = [0u8; 64];
    seed_and_pubkey[..32].copy_from_slice(seed);
    let signing = ed25519_dalek::SigningKey::from_bytes(seed);
    seed_and_pubkey[32..].copy_from_slice(&signing.verifying_key().to_bytes());
    let source = Keypair::try_from(&seed_and_pubkey[..]).context("constructing recovered keypair")?;
    ensure!(source.pubkey().to_string() == puzzle.address, "recovered key does not match puzzle address");
    ensure!(fee_payer.pubkey() != source.pubkey(), "fee payer must be a different wallet");

    let rpc = RpcClient::new_with_commitment(rpc_url.to_owned(), CommitmentConfig::confirmed());
    let source_data = rpc.get_account(&puzzle.source_token_account).context("fetching source token account")?;
    ensure!(source_data.owner == spl_token::id(), "source account is not owned by classic SPL Token program");
    let source_token = TokenAccount::unpack(&source_data.data).context("decoding source token account")?;
    ensure!(source_token.owner == source.pubkey(), "source token account authority mismatch");
    ensure!(source_token.mint == puzzle.mint, "source token account mint mismatch");
    ensure!(source_token.state == AccountState::Initialized, "source token account is not initialized");
    ensure!(source_token.amount > 0, "source token account has no wBTC");

    let mint_data = rpc.get_account(&puzzle.mint).context("fetching wBTC mint")?;
    ensure!(mint_data.owner == spl_token::id(), "mint is not owned by classic SPL Token program");
    let mint = Mint::unpack(&mint_data.data).context("decoding wBTC mint")?;
    ensure!(mint.is_initialized, "wBTC mint is not initialized");

    let destination = get_associated_token_address(&fee_payer.pubkey(), &puzzle.mint);
    let mut instructions = vec![create_associated_token_account_idempotent(
        &fee_payer.pubkey(), &fee_payer.pubkey(), &puzzle.mint, &spl_token::id(),
    )];
    instructions.push(spl_token::instruction::transfer_checked(
        &spl_token::id(),
        &puzzle.source_token_account,
        &puzzle.mint,
        &destination,
        &source.pubkey(),
        &[],
        source_token.amount,
        mint.decimals,
    ).context("building transfer_checked instruction")?);

    let blockhash = rpc.get_latest_blockhash().context("getting recent blockhash")?;
    let tx = Transaction::new_signed_with_payer(
        &instructions,
        Some(&fee_payer.pubkey()),
        &[fee_payer, &source],
        blockhash,
    );
    let signature = rpc.send_and_confirm_transaction(&tx)
        .context("sending/confirming transfer; recovered keypair is retained for safe retry")?;
    eprintln!("wBTC transfer confirmed: {signature}");

    let source_after_data = rpc.get_account(&puzzle.source_token_account).context("checking source balance after transfer")?;
    let source_after = TokenAccount::unpack(&source_after_data.data)?;
    let destination_data = rpc.get_account(&destination).context("checking destination balance after transfer")?;
    let destination_after = TokenAccount::unpack(&destination_data.data)?;
    ensure!(source_after.amount == 0, "source account still has {} token base units", source_after.amount);
    ensure!(destination_after.owner == fee_payer.pubkey() && destination_after.mint == puzzle.mint, "destination account validation failed");
    eprintln!("Verified destination token balance: {} base units", destination_after.amount);
    Ok(())
}
