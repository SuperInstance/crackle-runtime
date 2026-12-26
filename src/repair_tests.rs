//! Checks of the repaired functions against slow, plain versions, seed fixed.
use crate::*;
use std::collections::HashMap;

struct Rng(u64);
impl Rng {
    fn int(&mut self, k: u64) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % k) as f64
    }
    /// Values in 0..k that always include both ends, so k bins are the values.
    fn series(&mut self, n: usize, k: u64) -> Vec<f64> {
        let mut v: Vec<f64> = (0..n).map(|_| self.int(k)).collect();
        v[0] = 0.0;
        v[1] = (k - 1) as f64;
        v
    }
}

fn prob<K: std::hash::Hash + Eq>(keys: impl Iterator<Item = K>) -> HashMap<K, f64> {
    let keys: Vec<K> = keys.collect();
    let n = keys.len() as f64;
    let mut m = HashMap::new();
    for k in keys {
        *m.entry(k).or_insert(0.0) += 1.0 / n;
    }
    m
}

#[test]
fn transfer_entropy_matches_definition() {
    let mut r = Rng(1);
    for _ in 0..200 {
        let k = 2 + r.int(3) as u64;
        let lag = 1 + r.int(2) as usize;
        let n = 12 + r.int(30) as usize;
        let x = r.series(n, k);
        let mut y = r.series(n, k);
        // Pin the ends inside every slice used.
        y[n - 2] = 0.0;
        y[n - 1] = (k - 1) as f64;
        let mut x2 = x.clone();
        x2[0] = 0.0;
        x2[1] = (k - 1) as f64;
        let t: Vec<(u64, u64, u64)> = (0..n - lag)
            .map(|t| (y[t + lag] as u64, x2[t] as u64, y[t] as u64))
            .collect();
        let full = prob(t.iter().copied());
        let yx = prob(t.iter().map(|a| (a.1, a.2)));
        let yy = prob(t.iter().map(|a| (a.0, a.2)));
        let yp = prob(t.iter().map(|a| a.2));
        let slow: f64 = full
            .iter()
            .map(|(&(f, xp, p), &q)| q * ((q / yx[&(xp, p)]) / (yy[&(f, p)] / yp[&p])).log2())
            .sum();
        let got = transfer_entropy(&x2, &y, lag, k as usize);
        assert!((got - slow).abs() < 1e-9, "got {got}, want {slow}");
    }
    // y copies x one step later: one full bit flows.
    let x: Vec<f64> = (0..400).map(|_| r.int(2)).collect();
    let mut y = vec![0.0; 400];
    y[1..].copy_from_slice(&x[..399]);
    assert!(transfer_entropy(&x, &y, 1, 2) > 0.9);
}

#[test]
fn divergences_use_shared_bins() {
    assert!((jsd(&[0.0, 1.0, 2.0, 3.0], &[100.0, 101.0, 102.0, 103.0], 4) - 1.0).abs() < 1e-9);
    assert!(kl_divergence(&[0.0, 1.0], &[100.0, 101.0], 4).is_infinite());
    let mut r = Rng(2);
    for _ in 0..200 {
        let k = 2 + r.int(5) as u64;
        let n = 2 + r.int(20) as usize;
        let p = r.series(n, k);
        // q lies anywhere inside the same range.
        let q: Vec<f64> = (0..3).map(|_| r.int(k)).collect();
        let (pp, pq) = (
            prob(p.iter().map(|&v| v as u64)),
            prob(q.iter().map(|&v| v as u64)),
        );
        let slow: f64 = (0..k)
            .map(|i| {
                let a = pp.get(&i).copied().unwrap_or(0.0);
                let b = pq.get(&i).copied().unwrap_or(0.0);
                let m = (a + b) / 2.0;
                let part = |v: f64| {
                    if v > 0.0 {
                        0.5 * v * (v / m).log2()
                    } else {
                        0.0
                    }
                };
                part(a) + part(b)
            })
            .sum();
        assert!((jsd(&p, &q, k as usize) - slow).abs() < 1e-9);
    }
}

#[test]
fn bad_or_huge_input_is_not_a_number() {
    let v = [1.0, 2.0, 3.0, 4.0];
    let bad = [1.0, f64::NAN, 3.0, 4.0];
    for h in [
        entropy(&bad, 4),
        entropy(&v, usize::MAX),
        joint_entropy(&v, &bad, 4),
        mutual_information(&v, &v, usize::MAX),
        kl_divergence(&bad, &v, 4),
        jsd(&v, &[f64::INFINITY], 4),
        transfer_entropy(&v, &bad, 1, 4),
        permutation_entropy(&bad, 3),
        permutation_entropy(&v.repeat(20), 30),
        CorrelationPattern::pearson_correlation(&[(1.0, 1.0), (f64::NAN, 2.0)]),
    ] {
        assert!(h.is_nan(), "{h}");
    }
    assert_eq!(transfer_entropy(&v, &v, usize::MAX, 4), 0.0);
    assert!((entropy(&[-f64::MAX, f64::MAX], 2) - 1.0).abs() < 1e-9);
    assert!((entropy(&[1e-20, 2e-20], 2) - 1.0).abs() < 1e-9);
    // A long window over distinct values does not build a table of order! slots.
    let long: Vec<f64> = (0..40).map(f64::from).collect();
    assert_eq!(permutation_entropy(&long, 12), 0.0);
}

#[test]
fn pearson_matches_centred_sums() {
    let p: Vec<(f64, f64)> = (1..=3).map(|i| (1e9 + i as f64, 1e9 + i as f64)).collect();
    assert!((CorrelationPattern::pearson_correlation(&p) - 1.0).abs() < 1e-9);
    let huge = [(1e300, 1e300), (2e300, 2e300), (3e300, 3e300)];
    assert!((CorrelationPattern::pearson_correlation(&huge) - 1.0).abs() < 1e-9);
}

fn m(pairs: &[(&str, f64)]) -> Vec<(String, f64)> {
    pairs.iter().map(|(n, v)| (n.to_string(), *v)).collect()
}

#[test]
fn phase_transition_with_zero_mean_is_seen_and_graded() {
    let labels: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
    let rows = |v: [f64; 4]| v.iter().map(|&x| m(&[("x", x)])).collect::<Vec<_>>();
    let big = PhaseTransitionPattern::detect(&labels, &rows([-10.0, -10.0, 10.0, 10.0]), 0.5);
    let small = PhaseTransitionPattern::detect(&labels, &rows([4.0, 4.0, 8.0, 8.0]), 0.5);
    assert_eq!((big.len(), small.len()), (1, 1));
    assert!(small[0].confidence() < big[0].confidence() && big[0].confidence() < 1.0);
}

#[test]
fn correlation_names_the_tasks_that_had_both_metrics() {
    let labels: Vec<String> = ["a", "b", "c", "d"].map(String::from).to_vec();
    let rows = vec![
        m(&[("x", 9.0)]),
        m(&[("x", 1.0), ("y", 1.0)]),
        m(&[("x", 2.0), ("y", 2.0)]),
        m(&[("x", 3.0), ("y", 3.0)]),
    ];
    let p = CorrelationPattern::detect(&labels, &rows, 0.7);
    assert_eq!(p[0].involved_tasks(), ["b", "c", "d"]);
    // Fewer labels than rows must not panic.
    CorrelationPattern::detect(&labels[..2], &rows, 0.7);
    ClusteringPattern::detect(&labels, &rows[..2], 1.0);
    PhaseTransitionPattern::detect(&labels[..1], &rows, 0.5);
}

#[test]
fn nothing_is_called_conserved_on_nan_and_zero_is_constant() {
    let labels: Vec<String> = ["a", "b"].map(String::from).to_vec();
    let zero = vec![m(&[("z", 0.0)]), m(&[("z", 0.0)])];
    assert_eq!(ConservationPattern::detect(&labels, &zero, 0.1).len(), 1);
    let nan = vec![m(&[("z", f64::NAN)]), m(&[("z", 1.0)])];
    assert!(ConservationPattern::detect(&labels, &nan, 0.5).is_empty());
    assert_eq!(
        CracklePattern::new(PatternKind::Clustering, "", vec![], f64::NAN).confidence(),
        0.0
    );
}

#[test]
fn kiln_tables_are_in_name_order_and_paired_by_task() {
    let mut kiln = Kiln::default_profile();
    for name in ["h", "g", "f", "e", "d", "c", "b"] {
        kiln.add_entry("lone", m(&[(name, 1.0)]));
    }
    for i in 0..8 {
        let v = f64::from(i % 2);
        kiln.add_entry("both", m(&[("a", v), ("b", v)]));
    }
    let names: Vec<String> = kiln
        .permutation_entropies(2)
        .into_iter()
        .map(|p| p.0)
        .collect();
    assert_eq!(names, ["a", "b", "c", "d", "e", "f", "g", "h"]);
    // Matrix rows follow the same order; a and b agree on every task that has both.
    let mi = kiln.mi_matrix(2);
    assert!((mi[0][1] - 1.0).abs() < 1e-9, "{}", mi[0][1]);
}
