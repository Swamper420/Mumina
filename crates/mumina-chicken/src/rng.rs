//! Tiny deterministic RNG (splitmix64): the engine must replay identically for a seed.

use mumina_protocol::PublicKeyBytes;

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (`n > 0`).
    pub fn below(&mut self, n: u64) -> u64 {
        ((u128::from(self.next_u64()) * u128::from(n)) >> 64) as u64
    }

    /// True with probability `pct` / 100.
    pub fn chance(&mut self, pct: u64) -> bool {
        self.below(100) < pct
    }
}

/// A seed bound to an identity and a purpose (IVs, natures, move offers per level).
#[must_use]
pub fn seed_from(pubkey: &PublicKeyBytes, salt: u64) -> u64 {
    let mut rng = Rng::new(salt);
    for chunk in pubkey.as_chunks::<8>().0 {
        let word = u64::from_le_bytes(*chunk);
        rng = Rng::new(rng.next_u64() ^ word);
    }
    rng.next_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_bounded() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..1000 {
            let x = a.below(6);
            assert_eq!(x, b.below(6));
            assert!(x < 6);
        }
        assert_ne!(seed_from(&[1; 32], 0), seed_from(&[1; 32], 1));
        assert_ne!(seed_from(&[1; 32], 0), seed_from(&[2; 32], 0));
    }
}
