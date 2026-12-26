//! # ternary-bloom-filter
//!
//! An allow filter and a block filter over the same 1024 slots. Each slot
//! reads as a trit: +1 allowed, -1 blocked, 0 neither or both. A block wins.
//! Like any Bloom filter it can report an item that was never inserted.

const DEFAULT_SIZE: usize = 1024;

const POSITIVE: u8 = 0b01;
const NEGATIVE: u8 = 0b10;

/// Finalizer of SplitMix64.
fn mix(mut h: u64) -> u64 {
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58476d1ce4e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d049bb133111eb);
    h ^ (h >> 31)
}

#[derive(Debug, Clone)]
pub struct TernaryBloom {
    slots: Vec<u8>, // POSITIVE | NEGATIVE flags
    hash_count: usize,
    positive_count: u64,
    negative_count: u64,
}

impl TernaryBloom {
    /// `hash_count` of 0 is treated as 1.
    pub fn new(hash_count: usize) -> Self {
        Self {
            slots: vec![0; DEFAULT_SIZE],
            hash_count: hash_count.max(1),
            positive_count: 0,
            negative_count: 0,
        }
    }

    /// The item's slots, by double hashing over FNV-1a.
    fn positions(&self, item: &[u8]) -> impl Iterator<Item = usize> {
        let h = item.iter().fold(0xcbf29ce484222325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
        let start = mix(h);
        let step = mix(h ^ 0x9e3779b97f4a7c15) | 1;
        (0..self.hash_count as u64)
            .map(move |i| (start.wrapping_add(i.wrapping_mul(step)) % DEFAULT_SIZE as u64) as usize)
    }

    fn mark(&mut self, item: &[u8], flag: u8) {
        for i in self.positions(item) {
            self.slots[i] |= flag;
        }
    }

    fn all_marked(&self, item: &[u8], flag: u8) -> bool {
        self.positions(item).all(|i| self.slots[i] & flag != 0)
    }

    fn trit(slot: u8) -> i32 {
        i32::from(slot & POSITIVE != 0) - i32::from(slot & NEGATIVE != 0)
    }

    /// Insert with positive weight (boost membership).
    pub fn insert_positive(&mut self, item: &[u8]) {
        self.mark(item, POSITIVE);
        self.positive_count += 1;
    }

    /// Insert with negative weight (block membership). This cannot be undone.
    pub fn insert_negative(&mut self, item: &[u8]) {
        self.mark(item, NEGATIVE);
        self.negative_count += 1;
    }

    /// Signed score: the sum of the trits at the item's slots. A hint only; use
    /// [`contains`](Self::contains) and [`blocked`](Self::blocked) to decide.
    pub fn check(&self, item: &[u8]) -> i32 {
        self.positions(item)
            .map(|i| Self::trit(self.slots[i]))
            .sum()
    }

    /// Probably inserted as positive, and not blocked. An allowed item is only
    /// reported absent if the block side claims it.
    pub fn contains(&self, item: &[u8]) -> bool {
        self.all_marked(item, POSITIVE) && !self.blocked(item)
    }

    /// Probably inserted as negative. Never false for a blocked item.
    pub fn blocked(&self, item: &[u8]) -> bool {
        self.all_marked(item, NEGATIVE)
    }

    /// Union of two filters; the order does not matter. Both must use the same
    /// `hash_count`, or lookups for the other side's items can fail.
    pub fn merge(&mut self, other: &TernaryBloom) {
        for (a, b) in self.slots.iter_mut().zip(&other.slots) {
            *a |= b;
        }
        self.positive_count += other.positive_count;
        self.negative_count += other.negative_count;
    }

    /// Pack to u32 for GPU transfer (16 slots per u32, 2 bits each):
    /// `00` empty, `01` positive, `11` negative, `10` both.
    pub fn pack_for_gpu(&self) -> Vec<u32> {
        self.slots
            .chunks(16)
            .map(|chunk| {
                let mut packed = 0u32;
                for (i, &v) in chunk.iter().enumerate() {
                    let bits = match v {
                        NEGATIVE => 0b11u32,
                        POSITIVE => 0b01,
                        0 => 0b00,
                        _ => 0b10,
                    };
                    packed |= bits << (i * 2);
                }
                packed
            })
            .collect()
    }

    pub fn positive_count(&self) -> u64 {
        self.positive_count
    }
    pub fn negative_count(&self) -> u64 {
        self.negative_count
    }
    pub fn fill_rate(&self) -> f64 {
        self.slots.iter().filter(|&&b| b != 0).count() as f64 / self.slots.len() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_check() {
        let mut bf = TernaryBloom::new(3);
        bf.insert_positive(b"hello");
        assert!(bf.contains(b"hello"));
    }

    #[test]
    fn test_negative_block() {
        let mut bf = TernaryBloom::new(3);
        bf.insert_negative(b"spam");
        assert!(bf.blocked(b"spam"));
    }

    #[test]
    fn test_absent() {
        let bf = TernaryBloom::new(3);
        assert!(!bf.contains(b"missing"));
    }

    #[test]
    fn test_check_score() {
        let mut bf = TernaryBloom::new(5);
        bf.insert_positive(b"good");
        let score = bf.check(b"good");
        assert!(score > 0);
    }

    #[test]
    fn test_merge() {
        let mut bf1 = TernaryBloom::new(3);
        let mut bf2 = TernaryBloom::new(3);
        bf1.insert_positive(b"hello");
        bf2.insert_positive(b"world");
        bf1.merge(&bf2);
        assert!(bf1.contains(b"hello"));
    }

    #[test]
    fn test_gpu_pack() {
        let mut bf = TernaryBloom::new(3);
        bf.insert_positive(b"test");
        let packed = bf.pack_for_gpu();
        assert!(!packed.is_empty());
        // Each packed u32 has 16 ternary values
        assert_eq!(packed.len(), DEFAULT_SIZE / 16);
    }

    #[test]
    fn test_fill_rate() {
        let mut bf = TernaryBloom::new(3);
        bf.insert_positive(b"a");
        bf.insert_positive(b"b");
        assert!(bf.fill_rate() > 0.0);
    }

    #[test]
    fn test_positive_negative_counts() {
        let mut bf = TernaryBloom::new(3);
        bf.insert_positive(b"a");
        bf.insert_negative(b"b");
        assert_eq!(bf.positive_count(), 1);
        assert_eq!(bf.negative_count(), 1);
    }
}
