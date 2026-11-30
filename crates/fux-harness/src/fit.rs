//! Integer weight fitting: deterministic coordinate descent, plus the
//! leave-one-out and leave-one-mode-out drivers. No randomness, no floats.

use fux_core::{Exercise, Lattice, Mode, Voice, Weights, NF, WEIGHT_MAX};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Fitter {
    /// Coordinate descent over weights 0..=WEIGHT_MAX, fixed order.
    Coord,
    /// Averaged integer structured perceptron (signed weights, fixed epochs).
    Perceptron,
}

pub const EPOCHS: usize = 60;

pub struct Item {
    pub id: String,
    pub ex: Exercise,
    pub sol: Voice,
    pub lat: Option<Lattice>,
}

pub fn predict(it: &Item, w: &Weights) -> Option<Voice> {
    it.lat.as_ref().and_then(|l| l.solve(w).ok())
}

/// (matching notes, total notes, first differing note index).
pub fn agreement(pred: Option<&Voice>, sol: &Voice) -> (usize, usize, Option<usize>) {
    let total = sol.len();
    let Some(p) = pred else { return (0, total, Some(0)) };
    let matches = p.notes().iter().zip(sol.notes()).filter(|(a, b)| a == b).count();
    let first = (0..total).find(|j| p.get(*j) != sol.get(*j));
    (matches, total, first)
}

/// Fit objective, compared lexicographically: exact matches, then matching notes.
fn score(items: &[&Item], w: &Weights) -> (usize, usize) {
    let mut exact = 0;
    let mut notes = 0;
    for it in items {
        let p = predict(it, w);
        let (m, t, _) = agreement(p.as_ref(), &it.sol);
        notes += m;
        if m == t && p.is_some() {
            exact += 1;
        }
    }
    (exact, notes)
}

/// Coordinate descent from `start`: weights in fixed order, values 0..=WEIGHT_MAX
/// ascending, a move is taken only if it strictly improves the objective.
pub fn fit(items: &[&Item], start: Weights) -> Weights {
    let mut w = start;
    let mut best = score(items, &w);
    for _pass in 0..5 {
        let mut changed = false;
        for k in 0..NF {
            let cur = w.0.get(k).copied().unwrap_or(0);
            let mut best_v = cur;
            for v in 0..=WEIGHT_MAX {
                if v == cur {
                    continue;
                }
                let mut t = w;
                if let Some(x) = t.0.get_mut(k) {
                    *x = v;
                }
                let sc = score(items, &t);
                if sc > best {
                    best = sc;
                    best_v = v;
                }
            }
            if best_v != cur {
                changed = true;
                if let Some(x) = w.0.get_mut(k) {
                    *x = best_v;
                }
            }
        }
        if !changed {
            break;
        }
    }
    w
}

pub struct Prediction {
    pub pred: Option<Voice>,
    pub weights: Weights,
}

/// Held-out predictions: fold `f` holds out the items whose `group` equals `f`.
/// `group(i)` = i for leave-one-out, mode index for leave-one-mode-out.
pub fn held_out(items: &[Item], fitter: Fitter, group: impl Fn(usize) -> usize) -> Vec<Prediction> {
    let mut cache: Vec<(usize, Weights)> = Vec::new();
    (0..items.len())
        .map(|i| {
            let g = group(i);
            let w = match cache.iter().find(|(k, _)| *k == g) {
                Some((_, w)) => *w,
                None => {
                    let train: Vec<&Item> = items.iter().enumerate().filter(|(j, _)| group(*j) != g).map(|(_, x)| x).collect();
                    let w = fit_with(fitter, &train);
                    cache.push((g, w));
                    w
                }
            };
            Prediction { pred: items.get(i).and_then(|it| predict(it, &w)), weights: w }
        })
        .collect()
}

pub fn mode_index(m: Mode) -> usize {
    match m {
        Mode::Dorian => 0,
        Mode::Phrygian => 1,
        Mode::Lydian => 2,
        Mode::Mixolydian => 3,
        Mode::Aeolian => 4,
        Mode::Ionian => 5,
    }
}

/// Averaged structured perceptron over the hard-rule lattice. Integer only:
/// the "average" is the running sum of weight vectors (argmin is scale-free).
/// Targets that break a hard rule (listed exceptions) are skipped, since the
/// lattice cannot represent them.
pub fn perceptron(items: &[&Item]) -> Weights {
    let mut w = Weights([0; NF]);
    let mut sum = [0i64; NF];
    for _ in 0..EPOCHS {
        for it in items {
            let (Some(lat), Some(tf)) = (it.lat.as_ref(), it.lat.as_ref().and_then(|l| l.line_features(&it.sol))) else { continue };
            let Ok(pred) = lat.solve(&w) else { continue };
            if pred != it.sol {
                if let Some(pf) = lat.line_features(&pred) {
                    // cost = w . F ; lower the target's cost, raise the prediction's.
                    for k in 0..NF {
                        let d = pf.get(k).copied().unwrap_or(0) - tf.get(k).copied().unwrap_or(0);
                        if let Some(x) = w.0.get_mut(k) {
                            *x = x.saturating_add(i32::try_from(d).unwrap_or(0));
                        }
                    }
                }
            }
            for (a, b) in sum.iter_mut().zip(w.0.iter()) {
                *a += i64::from(*b);
            }
        }
    }
    let mut out = [0i32; NF];
    for (o, a) in out.iter_mut().zip(sum.iter()) {
        *o = i32::try_from(*a).unwrap_or(0);
    }
    Weights(out)
}

pub fn fit_with(f: Fitter, items: &[&Item]) -> Weights {
    match f {
        Fitter::Coord => fit(items, Weights::DEFAULT),
        Fitter::Perceptron => perceptron(items),
    }
}
