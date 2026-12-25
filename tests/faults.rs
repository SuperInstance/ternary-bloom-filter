use ternary_bloom_filter::TernaryBloom;

fn rng(x: &mut u64) -> u64 {
    *x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
    *x >> 33
}

fn item(x: &mut u64) -> Vec<u8> {
    (0..rng(x) % 6).map(|_| rng(x) as u8).collect()
}

#[test]
fn blocking_another_item_does_not_erase_a_member() {
    // "Aa" and "BB" are equal under the old `31 * h + byte` hash.
    let mut f = TernaryBloom::new(4);
    f.insert_positive(b"Aa");
    f.insert_negative(b"BB");
    assert!(f.contains(b"Aa") && !f.blocked(b"Aa"));
    assert!(f.blocked(b"BB") && !f.contains(b"BB"));
}

/// Against exact lists: a blocked item is always blocked; an allowed item is
/// always contained unless the block filter (perhaps falsely) claims it.
#[test]
fn no_false_negatives_and_merge_is_a_union() {
    let mut x = 5;
    for _ in 0..3000 {
        let k = 1 + (rng(&mut x) % 6) as usize;
        let mut whole = TernaryBloom::new(k);
        let mut parts = [TernaryBloom::new(k), TernaryBloom::new(k)];
        let (mut yes, mut no) = (Vec::new(), Vec::new());
        for _ in 0..rng(&mut x) % 40 {
            let it = item(&mut x);
            let part = &mut parts[(rng(&mut x) % 2) as usize];
            if rng(&mut x) % 3 < 2 {
                whole.insert_positive(&it);
                part.insert_positive(&it);
                yes.push(it);
            } else {
                whole.insert_negative(&it);
                part.insert_negative(&it);
                no.push(it);
            }
        }
        for it in &no {
            assert!(whole.blocked(it) && !whole.contains(it));
        }
        for it in &yes {
            assert!(whole.contains(it) || whole.blocked(it));
        }
        let [a, b] = parts;
        let (mut ab, mut ba) = (a.clone(), b.clone());
        ab.merge(&b);
        ba.merge(&a);
        assert_eq!(ab.pack_for_gpu(), whole.pack_for_gpu());
        assert_eq!(ba.pack_for_gpu(), whole.pack_for_gpu());
    }
}

#[test]
fn false_positive_rate_is_near_the_formula() {
    let mut x = 9;
    for n in [50usize, 100, 200] {
        let (mut hits, trials) = (0u32, 100 * 2000);
        for _ in 0..100 {
            let mut f = TernaryBloom::new(3);
            for _ in 0..n {
                f.insert_positive(&rng(&mut x).to_le_bytes());
            }
            for i in 0..2000u64 {
                hits += u32::from(f.contains(format!("absent-{i}").as_bytes()));
            }
        }
        let got = f64::from(hits) / f64::from(trials);
        let want = (1.0 - (-3.0 * n as f64 / 1024.0).exp()).powi(3);
        println!("n={n} k=3: measured {got:.4}, formula {want:.4}");
        assert!(got < want * 1.2 + 0.002, "{got} vs {want}");
    }
}
