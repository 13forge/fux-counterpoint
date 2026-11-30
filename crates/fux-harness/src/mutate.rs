//! Single-note mutation test: every note of every accepted oracle solution
//! moved by -2, -1, +1, +2 diatonic steps (natural spelling). Counts refused
//! vs accepted mutants and keeps the accepted ones for inspection.

use crate::fit::Item;
use fux_core::{check, Pitch, Rule, Voice};

pub struct Accepted {
    pub id: String,
    pub note: usize,
    pub delta: i8,
    pub from: Pitch,
    pub to: Pitch,
    pub line: Voice,
}

#[derive(Default)]
pub struct MutStats {
    pub bases: usize,
    pub mutants: usize,
    pub refused: usize,
    pub accepted: Vec<Accepted>,
    /// Mutants that tripped each rule (a mutant can trip several).
    pub by_rule: Vec<(Rule, usize)>,
    /// Mutants refused by exactly one rule, per rule.
    pub sole_rule: Vec<(Rule, usize)>,
}

fn bump(v: &mut Vec<(Rule, usize)>, r: Rule) {
    match v.iter_mut().find(|(k, _)| *k == r) {
        Some((_, n)) => *n += 1,
        None => v.push((r, 1)),
    }
}

pub fn run(items: &[Item]) -> MutStats {
    let mut st = MutStats::default();
    for it in items {
        if check(&it.ex, &it.sol).is_err() {
            continue; // only clean oracle solutions are mutated
        }
        st.bases += 1;
        for j in 0..it.sol.len() {
            let Some(orig) = it.sol.get(j) else { continue };
            for delta in [-2i8, -1, 1, 2] {
                let dia = orig.dia + delta;
                if !(0..=62).contains(&dia) {
                    continue;
                }
                let to = Pitch { dia, alter: 0 };
                let notes: Vec<Pitch> = it.sol.notes().iter().enumerate().map(|(k, p)| if k == j { to } else { *p }).collect();
                let line = Voice::new(notes);
                st.mutants += 1;
                match check(&it.ex, &line) {
                    Ok(_) => st.accepted.push(Accepted { id: it.id.clone(), note: j, delta, from: orig, to, line }),
                    Err(rs) => {
                        st.refused += 1;
                        let mut kinds: Vec<Rule> = rs.iter().map(|r| r.rule).collect();
                        kinds.sort_unstable();
                        kinds.dedup();
                        for k in &kinds {
                            bump(&mut st.by_rule, *k);
                        }
                        if let [only] = kinds.as_slice() {
                            bump(&mut st.sole_rule, *only);
                        }
                    }
                }
            }
        }
    }
    st.by_rule.sort();
    st.sole_rule.sort();
    st
}
