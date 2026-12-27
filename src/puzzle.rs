use anyhow::{bail, ensure, Result};
use solana_sdk::pubkey::Pubkey;
use std::str::FromStr;

pub struct Puzzle {
    pub address: String,
    pub commitment: String,
    pub mint: Pubkey,
    pub source_token_account: Pubkey,
    pub fixed_seed: [u8; 32],
    pub unknown_positions: Vec<usize>,
}

impl Puzzle {
    pub fn dawn() -> Result<Self> {
        let clue = "0?111?10100?11001?000?101?00000?0011?110?11011?11?00001?1010?0100?1011?00010?01??000?11111?0101011110?11?011011?0?101101?10?01000?10000?10?000010111?010000?01?0?01?1110?1000?0111?1111?001?001111?011?0001?011?1?11?101110?10101001?11101?1100?0?001110?0101?00";
        let address = "6o7RcZp3Mwf97WWLE7euJo65i8QzqnxmFMuTMeTBPFqs";
        let expected_hex = "561a6a78960d5704f839b3435df8ade89cddd25c99dfe05c71ca30532017d29a";
        let commitment = "dc63bb5b063e7da98a028723388e7cf551da30a96d22445f2af5d69c79081d90";
        let mint = Pubkey::from_str("3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh")?;
        let source_token_account = Pubkey::from_str("5y7yNCa2NAf9t6UdFR38wFZYedhvH4g4WrHYPWg1AvwW")?;
        ensure!(clue.len() == 256, "clue must contain exactly 256 bits");
        let mut row_major = vec!['?'; 256];
        for (i, ch) in clue.chars().enumerate() {
            let row = i / 16;
            let offset = i % 16;
            let col = if row % 2 == 0 { offset } else { 15 - offset };
            row_major[row * 16 + col] = ch;
        }
        let mut fixed_seed = [0u8; 32];
        let mut unknown_positions = Vec::new();
        for (i, ch) in row_major.iter().enumerate() {
            match ch {
                '0' => {}
                '1' => fixed_seed[i / 8] |= 1 << (7 - i % 8),
                '?' => unknown_positions.push(i),
                _ => bail!("invalid clue character: {ch}"),
            }
        }
        ensure!(unknown_positions.len() == 52, "expected 52 unknown bits, got {}", unknown_positions.len());
        let expected = decode_hex(expected_hex)?;
        ensure!(bs58::decode(address).into_vec()? == expected, "address and public-key hex disagree");
        Ok(Self { address: address.into(), commitment: commitment.into(), mint, source_token_account, fixed_seed, unknown_positions })
    }

    pub fn seed_for_candidate(&self, candidate: u64) -> [u8; 32] {
        let mut seed = self.fixed_seed;
        for (n, &bit) in self.unknown_positions.iter().enumerate() {
            if (candidate >> n) & 1 != 0 { seed[bit / 8] |= 1 << (7 - bit % 8); }
        }
        seed
    }

    pub fn fingerprint(&self) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(self.address.as_bytes());
        h.update(self.commitment.as_bytes());
        h.update(self.fixed_seed);
        for p in &self.unknown_positions { h.update((*p as u64).to_le_bytes()); }
        format!("{:x}", h.finalize())
    }
}

fn decode_hex(s: &str) -> Result<Vec<u8>> {
    ensure!(s.len() % 2 == 0, "odd-length hex");
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i+2], 16).map_err(Into::into)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dawn_clue_has_expected_shape() {
        let p = Puzzle::dawn().unwrap();
        assert_eq!(p.unknown_positions.len(), 52);
        assert_eq!(p.address, "6o7RcZp3Mwf97WWLE7euJo65i8QzqnxmFMuTMeTBPFqs");
    }
    #[test]
    fn candidate_bits_only_fill_unknown_positions() {
        let p = Puzzle::dawn().unwrap();
        let a = p.seed_for_candidate(0);
        let b = p.seed_for_candidate(1);
        let diff = a.iter().zip(b).map(|(x,y)| (x^y).count_ones()).sum::<u32>();
        assert_eq!(diff, 1);
    }
}
