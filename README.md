# Ternary Bloom Filter

**Ternary Bloom Filter** is a membership test with an allow side and a block side. Each of its 1024 slots reads as a trit: +1 allowed, -1 blocked, 0 neither or both. It can pack itself into 64 `u32` words for upload to a GPU; there is no GPU code here.

## Why It Matters

Standard Bloom filters answer "is this item in the set?" with true/probably-false. They can't answer "is this item explicitly excluded?" Ternary Bloom filters can — negative insertions mark items as blocked, and queries return a signed confidence score rather than a boolean. This enables blocklist+allowlist filtering in a single data structure, critical for fleet access control where both inclusion and exclusion matter simultaneously.

## How It Works

### Standard Bloom Filter Refresher

A Bloom filter uses k hash functions to map items to positions in a bit array:

```
insert(item):
    for i in 0..k:
        bits[hash_i(item)] = 1

check(item):
    return AND(bits[hash_i(item)] for i in 0..k)
```

False positive rate: (1 - e^(-kn/m))^k for n items, m bits, k hashes.

### Ternary Extension

Each slot keeps two flags, one per side:

```
insert_positive(item):
    for i in 0..k: slot[hash_i(item)].positive = true

insert_negative(item):
    for i in 0..k: slot[hash_i(item)].negative = true

blocked(item)  = all k slots have negative
contains(item) = all k slots have positive, and not blocked(item)
check(item)    = Σ (positive - negative) over the k slots
```

A block wins over an allow and cannot be taken back. `check` is a signed hint between -k and k, not a decision.

The k positions come from double hashing over FNV-1a with a SplitMix64 finish: `(h1 + i·h2) mod 1024`. Cost: **O(L + k)** where L = data length. It is not a keyed hash, so someone who picks the items can make collisions.

### False Positive Rate

With n+ allowed and n- blocked items, each side is an ordinary Bloom filter:

```
P(false allow) ≈ (1 - e^(-k·n+/1024))^k
P(false block) ≈ (1 - e^(-k·n-/1024))^k
```

A false block also hides a real member. Measured false allows, k = 3, nothing blocked, 200,000 lookups per row:

| n+  | measured | formula |
|-----|----------|---------|
| 50  | 0.26%    | 0.25%   |
| 100 | 1.63%    | 1.64%   |
| 200 | 8.78%    | 8.72%   |

The size is fixed, so the filter fills up: at n = 200 about one lookup in eleven is wrong.

### Memory

In memory each slot is one byte. Packed, it is 2 bits: 16× smaller than a 32-bit float per slot, and twice the size of a plain bit.

### Merge Operation

`merge` is the union of the flags, so the order does not matter. Both filters must use the same k. **O(m)** where m = 1024.

## Quick Start

```rust
use ternary_bloom_filter::TernaryBloom;

let mut filter = TernaryBloom::new(3); // 3 hash functions

filter.insert_positive(b"trusted_agent");
filter.insert_negative(b"banned_agent");

assert!(filter.contains(b"trusted_agent"));
assert!(filter.blocked(b"banned_agent"));
assert!(!filter.contains(b"unknown"));
```

## API

| Type | Description |
|------|-------------|
| `TernaryBloom` | 1024 slots, k hash functions |
| `insert_positive(item)` | Allow an item |
| `insert_negative(item)` | Block an item |
| `check(item) → i32` | Signed hint, -k to k |
| `contains(item) → bool` | Allowed and not blocked |
| `blocked(item) → bool` | Blocked |
| `merge(other)` | Union of two filters |
| `pack_for_gpu()` | 64 words, 2 bits per slot |

## Architecture Notes

Ternary Bloom Filter is meant for fleet access control in SuperInstance. In γ + η = C, positive insertions represent γ (growth — adding trusted agents to the allowlist) while negative insertions represent η (avoidance — blocking hostile agents via the blocklist). Because it can answer wrongly both ways, do not let it be the only guard.

See [ARCHITECTURE.md](https://github.com/SuperInstance/SuperInstance/blob/main/ARCHITECTURE.md) for fleet security architecture.

## References

1. Bloom, B. H. (1970). "Space/Time Trade-offs in Hash Coding with Allowable Errors." *Communications of the ACM*, 13(7), 422–426.
2. Fan, B. et al. (2014). "Cuckoo Filter: Practically Better Than Bloom." *Proceedings of the 10th ACM International on Conference on Emerging Networking Experiments and Technologies*.
3. Mitzenmacher, M. & Upfal, E. (2017). *Probability and Computing*, 2nd ed. Cambridge University Press.

## License

Apache-2.0

## Install

```bash
cargo add ternary-bloom-filter@0.2.1
```

**Latest release:** [0.2.1](https://docs.rs/ternary-bloom-filter/0.2.1) · [source](https://github.com/SuperInstance/ternary-bloom-filter) · [changelog](https://github.com/SuperInstance/ternary-bloom-filter/blob/main/CHANGELOG.md)

## Version history

| Version | Released | What changed |
|---|---|---|
| 0.2.1 | 2026-12-25 | Licence: MIT, everywhere and only MIT. Visitor-facing README. |
| 0.1.0 | 2026-06-11 | See the changelog. |
