//! Seeded deterministic RNG for deals: xorshift64* (PLAN.md §3). Pure — no pengvin imports, no IO.
//!
//! Same seed always produces the same deal, which is what makes the seeded fixtures in
//! `tests/game.rs` and the save-format round-trip tests meaningful.

/// xorshift64* PRNG. The state must never be zero (0 is xorshift's fixed point), so a
/// zero seed is remapped to a non-zero constant.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }

    /// Next state; xorshift64* multiplies by a constant after the shifts (vigna, 2016).
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform-ish draw in `0..bound` (bound > 0). Modulo bias over a u64 is irrelevant
    /// at our bounds (<= 52); rejection would be ceremony.
    pub fn below(&mut self, bound: usize) -> usize {
        assert!(bound > 0);
        (self.next_u64() % bound as u64) as usize
    }

    /// In-place Fisher-Yates shuffle.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Rng;

    #[test]
    fn same_seed_reproduces_the_same_stream() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn zero_seed_is_normalized_to_nonzero() {
        let mut a = Rng::new(0);
        let mut b = Rng::new(0x9E37_79B9_7F4A_7C15);
        for _ in 0..10 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn different_seeds_diverge() {
        let mut a = Rng::new(1);
        let mut b = Rng::new(2);
        assert_ne!(a.next_u64(), b.next_u64());
    }

    #[test]
    fn below_stays_in_range() {
        let mut r = Rng::new(7);
        for _ in 0..1000 {
            let v = r.below(52);
            assert!((0..52).contains(&v));
        }
    }

    #[test]
    fn shuffle_is_a_permutation_and_seed_deterministic() {
        let mut a: Vec<u8> = (0..52).collect();
        let mut b: Vec<u8> = (0..52).collect();
        Rng::new(123).shuffle(&mut a);
        Rng::new(123).shuffle(&mut b);
        assert_eq!(a, b, "same seed must shuffle identically");

        let mut sorted = a.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..52).collect::<Vec<u8>>(), "shuffle must keep all 52 cards");
    }
}
