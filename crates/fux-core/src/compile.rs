//! Deterministic compiler for species 1, 2 and 4.
//!
//! Refuse-first: a `Lattice` holds only transitions that pass every hard rule
//! (built once from the cantus). Integer `Weights` then pick among those
//! legal lines by exact dynamic programming (no beam, no pruning), so the
//! weights can never override a refusal. Ties: lowest cost, then the
//! lexicographically smallest pitch sequence.

use crate::check::{slot_refusals, Ctx};
use crate::pitch::{Interval, Motion, Pitch};
use crate::rules::{Refusal, Rule};
use crate::{CfPart, Mode, Species, Voice};
use alloc::vec::Vec;

pub const NF: usize = 22;
pub const WEIGHT_MAX: i32 = 9;
pub const FEATURES: [&str; NF] = [
    "repeat", "leap3", "leap4", "leap5", "leap6", "leap8", "perfect_mid", "accidental", "similar", "dist", "far",
    "dissonant", "turn", "centre", "leap_leap", "unrecovered", "v_third", "v_sixth",
    "start_octave", "start_fifth", "same_vert", "untied",
];

/// Integer cost weights, one per feature. All costs are sums of `weight * count`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Weights(pub [i32; NF]);

impl Weights {
    pub const DEFAULT: Weights = Weights([4, 1, 2, 3, 4, 5, 2, 3, 1, 1, 2, 2, 0, 0, 1, 1, 0, 0, 0, 0, 0, 9]);
}

impl Default for Weights {
    fn default() -> Self {
        Weights::DEFAULT
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CompileSpec {
    pub species: Species,
    pub mode: Mode,
    pub cf_part: CfPart,
    pub lead_rest: bool,
    pub weights: Weights,
}

const NONE: u16 = u16::MAX;

#[derive(Clone, Debug)]
struct Trans {
    i2: u16,
    i1: u16,
    ic: u16,
    f: [u8; NF],
}

/// Every hard-rule-legal transition for one cantus. Build with `lattice`.
#[derive(Clone, Debug)]
pub struct Lattice {
    first: usize,
    cand: Vec<Vec<Pitch>>,
    trans: Vec<Vec<Trans>>,
}

fn candidates(c: &Ctx<'_>, s: usize) -> Vec<Pitch> {
    let mut out = Vec::new();
    let Some(cfp) = c.cf_at(s) else { return out };
    let down = c.downbeat(s);
    for off in 0..=14i8 {
        let dia = match c.cf_part {
            CfPart::Lower => cfp.dia.checked_add(off),
            CfPart::Upper => cfp.dia.checked_sub(off),
        };
        let Some(dia) = dia.filter(|d| (0..=62).contains(d)) else { continue };
        for alter in [0i8, -1, 1] {
            let p = Pitch { dia, alter };
            if !c.mode.allows(p) {
                continue;
            }
            let (lo, hi) = c.sides(cfp, p);
            // Species 4 fixes the upbeat as the consonance; its downbeat may be a suspension.
            let free = if c.fourth() { down } else { !down };
            if free || Interval::between(lo, hi).abs().is_consonant() {
                out.push(p);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn clamp8(x: i16) -> u8 {
    u8::try_from(x.clamp(0, 255)).unwrap_or(255)
}

fn features(c: &Ctx<'_>, s: usize, p2: Option<Pitch>, p1: Option<Pitch>, cur: Pitch, centre: i16) -> [u8; NF] {
    let mut f = [0u8; NF];
    let Some(cfp) = c.cf_at(s) else { return f };
    let (lo, hi) = c.sides(cfp, cur);
    let v = Interval::between(lo, hi);
    let mut set = |i: usize, x: u8| {
        if let Some(slot) = f.get_mut(i) {
            *slot = x;
        }
    };
    if let Some(q1) = p1 {
        let k = (i16::from(cur.dia) - i16::from(q1.dia)).abs();
        match k {
            0 if c.fourth() => {}
            0 => set(0, 1),
            2 => set(1, 1),
            3 => set(2, 1),
            4 => set(3, 1),
            5 => set(4, 1),
            7 => set(5, 1),
            _ => {}
        }
        if let Some(cf1) = s.checked_sub(1).and_then(|t| c.cf_at(t)) {
            let (lo0, hi0) = c.sides(cf1, q1);
            let v0 = Interval::between(lo0, hi0);
            if v0.simple() == v.simple() {
                set(20, 1);
            }
            if matches!(Motion::of(lo0, lo, hi0, hi), Motion::Similar | Motion::Parallel) {
                set(8, 1);
            }
        }
        if let Some(q2) = p2 {
            let a = (q1.dia - q2.dia).signum();
            let b = (cur.dia - q1.dia).signum();
            if a != 0 && b != 0 && a != b {
                set(12, 1);
            }
            let k1 = (i16::from(q1.dia) - i16::from(q2.dia)).abs();
            if k1 >= 2 {
                if !(k == 1 && a != b) {
                    set(15, 1); // a leap not answered by a step back
                }
                if k >= 2 {
                    set(14, 1);
                }
            }
        }
    }
    if s != c.first() && s != c.last() && v.is_perfect_consonance() {
        set(6, 1);
    }
    if cur.alter != 0 && s + 1 != c.last() {
        set(7, 1);
    }
    let dist = (i16::from(cur.dia) - i16::from(cfp.dia)).abs();
    set(9, clamp8(dist));
    set(10, clamp8(dist - 9));
    if !v.is_consonant() {
        set(11, 1);
    }
    set(13, clamp8((i16::from(cur.dia) - centre).abs()));
    if s == c.first() {
        set(if v.is_octave_class() { 18 } else { 19 }, 1);
    }
    if c.fourth() && c.downbeat(s) && s != c.first() && s != c.last() && p1 != Some(cur) {
        set(21, 1); // a broken ligature
    }
    match dist % 7 {
        2 => set(16, 1),
        5 => set(17, 1),
        _ => {}
    }
    f
}

fn u16i(i: usize) -> u16 {
    u16::try_from(i).unwrap_or(NONE - 1)
}

/// Build the legal-transition lattice for `cf`, or refuse.
pub fn lattice(cf: &Voice, spec: &CompileSpec) -> Result<Lattice, Refusal> {
    if !matches!(spec.species, Species::First | Species::Second | Species::Fourth) {
        return Err(Refusal::new(Rule::Unsupported, 0, None, "compiles species 1, 2 and 4 only"));
    }
    if crate::check::expected_len(spec.species, cf.len(), spec.lead_rest).is_none() {
        return Err(Refusal::new(Rule::Shape, 0, None, "cantus too short"));
    }
    let c = Ctx { cf, cf_part: spec.cf_part, mode: spec.mode, species: spec.species, lead_rest: spec.lead_rest };
    let (first, last) = (c.first(), c.last());
    let total: i32 = cf.notes().iter().map(|p| i32::from(p.dia)).sum();
    let centre = i16::try_from(total / i32::try_from(cf.len()).unwrap_or(1)).unwrap_or(0);
    let cand: Vec<Vec<Pitch>> = (first..=last).map(|s| candidates(&c, s)).collect();
    let mut trans: Vec<Vec<Trans>> = Vec::new();
    let mut scratch = Vec::new();
    for (j, cs) in cand.iter().enumerate() {
        let s = first + j;
        let mut ts = Vec::new();
        let empty: Vec<Pitch> = Vec::new();
        let prev1 = j.checked_sub(1).and_then(|k| cand.get(k)).unwrap_or(&empty);
        let prev2 = j.checked_sub(2).and_then(|k| cand.get(k)).unwrap_or(&empty);
        // Index options; NONE means "no such note".
        let o1: Vec<u16> = if j == 0 { alloc::vec![NONE] } else { (0..prev1.len()).map(u16i).collect() };
        let o2: Vec<u16> = if j <= 1 { alloc::vec![NONE] } else { (0..prev2.len()).map(u16i).collect() };
        for &i2 in &o2 {
            for &i1 in &o1 {
                let p2 = prev2.get(usize::from(i2));
                let p1 = prev1.get(usize::from(i1));
                for (ic, cur) in cs.iter().enumerate() {
                    scratch.clear();
                    slot_refusals(&c, s, p2.copied(), p1.copied(), *cur, &mut scratch);
                    if scratch.is_empty() {
                        ts.push(Trans { i2, i1, ic: u16i(ic), f: features(&c, s, p2.copied(), p1.copied(), *cur, centre) });
                    }
                }
            }
        }
        trans.push(ts);
    }
    Ok(Lattice { first, cand, trans })
}

fn cost(w: &Weights, f: &[u8; NF]) -> i64 {
    w.0.iter().zip(f.iter()).map(|(a, b)| i64::from(*a) * i64::from(*b)).sum()
}

fn lex_less(prefix: &[u8], ic: u8, other: &[u8]) -> bool {
    let a = prefix.iter().copied().chain(core::iter::once(ic));
    a.cmp(other.iter().copied()) == core::cmp::Ordering::Less
}

impl Lattice {
    pub fn is_empty(&self) -> bool {
        self.trans.iter().any(Vec::is_empty)
    }
    /// Summed feature counts along `line`, or None if `line` is not a legal
    /// path through the lattice (it breaks a hard rule or leaves the candidates).
    pub fn line_features(&self, line: &Voice) -> Option<[i64; NF]> {
        if line.len() != self.cand.len() {
            return None;
        }
        let idx: Vec<u16> = (0..line.len())
            .map(|j| {
                let p = line.get(j)?;
                self.cand.get(j)?.iter().position(|c| *c == p).map(u16i)
            })
            .collect::<Option<Vec<u16>>>()?;
        let mut total = [0i64; NF];
        for (j, ts) in self.trans.iter().enumerate() {
            let ic = *idx.get(j)?;
            let i1 = if j == 0 { NONE } else { *idx.get(j - 1)? };
            let i2 = if j <= 1 { NONE } else { *idx.get(j - 2)? };
            let t = ts.iter().find(|t| t.ic == ic && t.i1 == i1 && t.i2 == i2)?;
            for (a, b) in total.iter_mut().zip(t.f.iter()) {
                *a += i64::from(*b);
            }
        }
        Some(total)
    }
    /// Number of distinct legal lines (saturating at u64::MAX).
    pub fn count_lines(&self) -> u64 {
        self.count_lines_where(|_, _, _, _| true)
    }
    fn pitches(&self, j: usize, t: &Trans) -> (Option<Pitch>, Option<Pitch>, Option<Pitch>) {
        let at = |back: usize, i: u16| j.checked_sub(back).and_then(|k| self.cand.get(k)).and_then(|c| c.get(usize::from(i))).copied();
        (at(2, t.i2), at(1, t.i1), at(0, t.ic))
    }
    /// Legal lines whose every step also satisfies `keep(slot, two back, one back, note)`.
    pub fn count_lines_where(&self, keep: impl Fn(usize, Option<Pitch>, Option<Pitch>, Pitch) -> bool) -> u64 {
        let mut prev: Vec<u64> = Vec::new();
        let (mut prev_cols, mut prev_rows) = (0usize, 0usize);
        for (j, ts) in self.trans.iter().enumerate() {
            let cols = self.cand.get(j).map_or(0, Vec::len);
            let rows = if j == 0 { 1 } else { self.cand.get(j - 1).map_or(0, Vec::len) + 1 };
            let mut cur = alloc::vec![0u64; rows * cols];
            for t in ts {
                let (q2, q1, Some(q)) = self.pitches(j, t) else { continue };
                if !keep(self.first + j, q2, q1, q) {
                    continue;
                }
                let base = if j == 0 {
                    1
                } else {
                    let r = if t.i2 == NONE { prev_rows - 1 } else { usize::from(t.i2) };
                    prev.get(r * prev_cols + usize::from(t.i1)).copied().unwrap_or(0)
                };
                let row = if j == 0 { 0 } else { usize::from(t.i1) };
                if let Some(slot) = cur.get_mut(row * cols + usize::from(t.ic)) {
                    *slot = slot.saturating_add(base);
                }
            }
            prev = cur;
            prev_cols = cols;
            prev_rows = rows;
        }
        prev.iter().fold(0u64, |a, b| a.saturating_add(*b))
    }
    /// Cheapest legal line under `w` (exact dynamic programming), or refuse.
    pub fn solve(&self, w: &Weights) -> Result<Voice, Refusal> {
        self.solve_where(w, |_, _, _, _| true)
    }
    /// As `solve`, over the lines that also satisfy `keep` at every step.
    pub fn solve_where(&self, w: &Weights, keep: impl Fn(usize, Option<Pitch>, Option<Pitch>, Pitch) -> bool) -> Result<Voice, Refusal> {
        type State = Option<(i64, Vec<u8>)>;
        let mut prev: Vec<State> = Vec::new();
        let mut prev_cols = 0usize;
        let mut prev_rows = 0usize;
        for (j, ts) in self.trans.iter().enumerate() {
            let cols = self.cand.get(j).map_or(0, Vec::len);
            let rows = if j == 0 { 1 } else { self.cand.get(j - 1).map_or(0, Vec::len) + 1 };
            let mut cur: Vec<State> = alloc::vec![None; rows * cols];
            for t in ts {
                let (q2, q1, Some(q)) = self.pitches(j, t) else { continue };
                if !keep(self.first + j, q2, q1, q) {
                    continue;
                }
                let (base, src_path): (i64, &[u8]) = if j == 0 {
                    (0, &[])
                } else {
                    let r = if t.i2 == NONE { prev_rows - 1 } else { usize::from(t.i2) };
                    match prev.get(r * prev_cols + usize::from(t.i1)).and_then(|x| x.as_ref()) {
                        Some((c0, p)) => (*c0, p.as_slice()),
                        None => continue,
                    }
                };
                let new_cost = base.saturating_add(cost(w, &t.f));
                let row = if j == 0 { 0 } else { usize::from(t.i1) };
                let ic = u8::try_from(t.ic).unwrap_or(u8::MAX);
                let Some(slot) = cur.get_mut(row * cols + usize::from(t.ic)) else { continue };
                let better = match slot {
                    None => true,
                    Some((bc, bp)) => new_cost < *bc || (new_cost == *bc && lex_less(src_path, ic, bp)),
                };
                if better {
                    let mut p = src_path.to_vec();
                    p.push(ic);
                    *slot = Some((new_cost, p));
                }
            }
            if cur.iter().all(Option::is_none) {
                return Err(Refusal::new(Rule::NotImplemented, u16i(j), None, "no line passes every hard rule"));
            }
            prev = cur;
            prev_cols = cols;
            prev_rows = rows;
        }
        let best = prev.into_iter().flatten().min_by(|a, b| a.cmp(b));
        let Some((_, path)) = best else {
            return Err(Refusal::new(Rule::NotImplemented, 0, None, "no line passes every hard rule"));
        };
        let notes = path.iter().enumerate().filter_map(|(j, i)| self.cand.get(j)?.get(usize::from(*i)).copied()).collect();
        Ok(Voice::new(notes))
    }
}

/// Compile a counterpoint for `cf`, or refuse.
pub fn compile(cf: &Voice, spec: &CompileSpec) -> Result<Voice, Refusal> {
    lattice(cf, spec)?.solve(&spec.weights)
}
