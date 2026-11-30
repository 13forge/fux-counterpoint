//! Species 1, 2 and 4 checker. Collects every refusal; accepts only with zero.
//!
//! Slots: species 1 has one counterpoint note per bar (slot = bar). Species 2
//! and 4 have two half notes per bar and a final whole note: slots 0..=2n-2
//! (or 1..=2n-2 after an opening half rest). Slot s sits over cantus bar s/2;
//! even slots are downbeats.
//!
//! Species 4 writes a tie as the same pitch on an upbeat and the next
//! downbeat. A tied downbeat may be dissonant (a suspension) if it then steps
//! down to a consonance. A downbeat that is not tied is a broken ligature and
//! must be consonant.

use crate::pitch::{Interval, Motion, Pitch, Quality};
use crate::rules::{Refusal, Rule};
use crate::{CfPart, Exercise, Mode, Species, Voice};
use alloc::vec::Vec;

/// Proof of acceptance: every vertical interval, slot by slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub bars: u16,
    pub rules_checked: u16,
    pub intervals: Vec<Interval>,
}

/// Largest allowed vertical distance: two octaves (24 semitones).
/// Editorial bound, not from Fux: widened from a twelfth because Fux's own
/// fig. 43 reaches a minor thirteenth (see docs/PLAN.md).
pub const MAX_APART_SEMIS: i16 = 24;

#[derive(Copy, Clone)]
pub(crate) struct Ctx<'a> {
    pub cf: &'a Voice,
    pub cf_part: CfPart,
    pub mode: Mode,
    pub species: Species,
    pub lead_rest: bool,
}

impl Ctx<'_> {
    pub fn second(&self) -> bool {
        self.species == Species::Second
    }
    pub fn fourth(&self) -> bool {
        self.species == Species::Fourth
    }
    /// Two half notes per bar (species 2 and 4).
    pub fn halves(&self) -> bool {
        self.second() || self.fourth()
    }
    pub fn first(&self) -> usize {
        usize::from(self.halves() && self.lead_rest)
    }
    pub fn last(&self) -> usize {
        let n = self.cf.len();
        if self.halves() {
            (2 * n).saturating_sub(2)
        } else {
            n.saturating_sub(1)
        }
    }
    pub fn bar(&self, s: usize) -> usize {
        if self.halves() {
            s / 2
        } else {
            s
        }
    }
    pub fn downbeat(&self, s: usize) -> bool {
        !self.halves() || s % 2 == 0
    }
    pub fn cf_at(&self, s: usize) -> Option<Pitch> {
        self.cf.get(self.bar(s))
    }
    /// (lower, upper) given the counterpoint note.
    pub fn sides(&self, cf: Pitch, cp: Pitch) -> (Pitch, Pitch) {
        match self.cf_part {
            CfPart::Upper => (cp, cf),
            CfPart::Lower => (cf, cp),
        }
    }
}

fn bar16(i: usize) -> u16 {
    u16::try_from(i).unwrap_or(u16::MAX)
}

fn stepwise(a: Pitch, b: Pitch) -> bool {
    (i16::from(a.dia) - i16::from(b.dia)).abs() == 1
}

/// Parallel/direct perfect test for one pair of verticals.
fn perfect_pair(out: &mut Vec<Refusal>, b: u16, v0: Interval, v: Interval, motion: Motion, direct: bool, detail: &'static str) {
    let same_kind = v.is_octave_class() == v0.is_octave_class();
    let both_move = !matches!(motion, Motion::Static | Motion::Oblique);
    if v.is_perfect_consonance() && v0.is_perfect_consonance() && same_kind && both_move {
        out.push(Refusal::new(Rule::ParallelPerfect, b, Some(v), detail));
    } else if direct && v.is_perfect_consonance() && matches!(motion, Motion::Similar | Motion::Parallel) {
        out.push(Refusal::new(Rule::DirectPerfect, b, Some(v), "similar motion into a perfect"));
    }
}

/// All refusals decidable at slot `s` from the two notes before it and `cur`.
pub(crate) fn slot_refusals(c: &Ctx<'_>, s: usize, p2: Option<Pitch>, p1: Option<Pitch>, cur: Pitch, out: &mut Vec<Refusal>) {
    let Some(cfp) = c.cf_at(s) else {
        out.push(Refusal::new(Rule::Shape, bar16(c.bar(s)), None, "missing note"));
        return;
    };
    let b = bar16(c.bar(s));
    let (lo, hi) = c.sides(cfp, cur);
    let v = Interval::between(lo, hi);
    let first = s == c.first();
    let last = s == c.last();
    let down = c.downbeat(s);

    if !c.mode.allows(cur) {
        out.push(Refusal::new(Rule::OutOfMode, b, None, "accidental not in mode or ficta set"));
    }
    if v.semis < 0 {
        out.push(Refusal::new(Rule::VoiceCrossing, b, Some(v), "upper voice below lower"));
    }
    if v.abs().semis > MAX_APART_SEMIS {
        out.push(Refusal::new(Rule::TooFarApart, b, Some(v), "more than two octaves"));
    }
    // Species 4: a tie is the upbeat's pitch held over the barline.
    let tied = c.fourth() && down && !first && !last && p1 == Some(cur);
    let may_clash = if c.fourth() { tied } else { !down };
    if !may_clash && !v.is_consonant() {
        out.push(Refusal::new(Rule::Dissonance, b, Some(v), "vertical dissonance"));
    }
    if first {
        let ok = v.is_perfect_consonance() && (c.cf_part == CfPart::Lower || v.is_octave_class());
        if !ok {
            out.push(Refusal::new(Rule::StartNotPerfect, b, Some(v), "first interval"));
        }
    }
    if last && !v.is_octave_class() {
        out.push(Refusal::new(Rule::EndNotOctave, b, Some(v), "last interval"));
    }
    // A unison mid-line is refused on the downbeat only: Fux writes it on the
    // upbeat in species 2 (figs 36, 39, 42) and species 4 (fig. 73).
    if !first && !last && v.abs().semis == 0 && down {
        out.push(Refusal::new(Rule::MidUnison, b, Some(v), "unison mid-line"));
    }

    // Species 2: the previous note, if an upbeat dissonance, must be a passing note.
    if let (Some(q1), true) = (p1, c.second()) {
        let sp = s.saturating_sub(1);
        if !c.downbeat(sp) {
            if let Some(cf1) = c.cf_at(sp) {
                let (l1, h1) = c.sides(cf1, q1);
                if !Interval::between(l1, h1).is_consonant() {
                    let passing = p2.is_some_and(|q2| {
                        stepwise(q2, q1) && stepwise(q1, cur) && (q1.dia - q2.dia) == (cur.dia - q1.dia)
                    });
                    if !passing {
                        out.push(Refusal::new(Rule::BadPassing, bar16(c.bar(sp)), Some(Interval::between(l1, h1)), "dissonant upbeat"));
                    }
                }
            }
        }
    }

    // Species 4: a dissonant downbeat (a suspension) resolves down by step,
    // never into a unison and, below the cantus, never from a seventh into an octave.
    if let (Some(q1), true, false) = (p1, c.fourth(), down) {
        if let Some(cf1) = s.checked_sub(1).and_then(|t| c.cf_at(t)) {
            let (l1, h1) = c.sides(cf1, q1);
            let sus = Interval::between(l1, h1);
            if !sus.is_consonant() {
                let step_down = i16::from(q1.dia) - i16::from(cur.dia) == 1;
                let bad_goal = v.abs().semis == 0 || (c.cf_part == CfPart::Upper && v.is_octave_class());
                if !step_down || bad_goal {
                    out.push(Refusal::new(Rule::BadSuspension, bar16(c.bar(s)), Some(sus), "suspension not resolved"));
                }
            }
        }
    }

    // Species 4: octaves on successive upbeats with a suspension between them
    // (8-9-8) are parallel octaves in disguise. Fifths in that pattern are
    // allowed, and so are octaves joined by a consonant tie (Fux figs 75, 77).
    if c.fourth() && !down {
        if let (Some(q2), Some(cf2), Some(q1), Some(cf1)) = (p2, s.checked_sub(2).and_then(|t| c.cf_at(t)), p1, s.checked_sub(1).and_then(|t| c.cf_at(t))) {
            let (l2, h2) = c.sides(cf2, q2);
            let (l1, h1) = c.sides(cf1, q1);
            let moved = !matches!(Motion::of(l2, lo, h2, hi), Motion::Static | Motion::Oblique);
            let suspended = !Interval::between(l1, h1).is_consonant();
            if moved && suspended && v.is_octave_class() && Interval::between(l2, h2).is_octave_class() {
                out.push(Refusal::new(Rule::ParallelPerfect, b, Some(v), "octaves on successive upbeats"));
            }
        }
    }

    // Species 2: successive downbeats may not be parallel perfects, unless the
    // upbeat between them is reached by a leap larger than a third (Fux's
    // allowance; he uses it in figs 36, 40 and 42, each time with a fourth).
    if c.second() && down {
        let saved = matches!((p2, p1), (Some(a), Some(m)) if (i16::from(a.dia) - i16::from(m.dia)).abs() > 2);
        if let (Some(q2), Some(cf2), false) = (p2, s.checked_sub(2).and_then(|t| c.cf_at(t)), saved) {
            let (l2, h2) = c.sides(cf2, q2);
            let v2 = Interval::between(l2, h2);
            let motion = Motion::of(l2, lo, h2, hi);
            perfect_pair(out, b, v2, v, motion, false, "perfects on successive downbeats");
        }
    }

    let Some(q1) = p1 else { return };
    let Some(cf1) = s.checked_sub(1).and_then(|t| c.cf_at(t)) else { return };
    let (lo0, hi0) = c.sides(cf1, q1);
    let v0 = Interval::between(lo0, hi0);
    let motion = Motion::of(lo0, lo, hi0, hi);

    perfect_pair(out, b, v0, v, motion, true, "consecutive perfects of one kind");

    if hi.semis() < lo0.semis() || lo.semis() > hi0.semis() {
        out.push(Refusal::new(Rule::VoiceOverlap, b, None, "overlap"));
    }

    // Species 2 moves in half notes: the same note twice is a tie, not a line.
    // Species 4 repeats a note only as a tie, from an upbeat into a downbeat.
    if q1 == cur && (c.second() || (c.fourth() && !down)) {
        out.push(Refusal::new(Rule::RepeatedNote, b, None, "note repeated"));
    }

    // Melodic rules on the counterpoint.
    let m = Interval::between(q1, cur);
    let ma = m.abs();
    let q = ma.quality();
    let st = ma.simple().steps;
    if ma.steps < 7 && (st == 3 || st == 4) && matches!(q, Quality::Augmented | Quality::Diminished) {
        out.push(Refusal::new(Rule::MelodicTritone, b, Some(m), "tritone leap"));
    } else {
        let falling = m.semis < 0;
        let bad = ma.steps > 7
            || (ma.steps == 7 && ma.semis != 12)
            || ma.steps == 6
            || (ma.steps == 5 && (q == Quality::Major || falling))
            || matches!(q, Quality::Augmented | Quality::Diminished);
        if bad {
            out.push(Refusal::new(Rule::ForbiddenLeap, b, Some(m), "leap not allowed"));
        }
    }

    // Cadence: decided at the last slot.
    if last {
        let step = |a: Pitch, z: Pitch| Interval::between(a, z).abs().steps == 1;
        let ps = v0.simple();
        let up = hi.dia > hi0.dia && lo.dia < lo0.dia; // expanding
        let down = hi.dia < hi0.dia && lo.dia > lo0.dia; // contracting
        let sixth = ps.steps == 5 && v0.quality() == Quality::Major && up;
        let third = ps.steps == 2 && v0.quality() == Quality::Minor && down;
        if !((sixth || third) && step(lo0, lo) && step(hi0, hi) && v.is_octave_class()) {
            out.push(Refusal::new(Rule::Cadence, b, Some(v0), "penultimate approach"));
        }
    }
}

/// Number of counterpoint notes expected for a cantus of `n` bars.
pub fn expected_len(species: Species, n: usize, lead_rest: bool) -> Option<usize> {
    match species {
        Species::First if n >= 2 => Some(n),
        Species::Second | Species::Fourth if n >= 3 => Some(2 * n - 1 - usize::from(lead_rest)),
        _ => None,
    }
}

/// Check a counterpoint against an exercise's cantus firmus.
pub fn check(ex: &Exercise, cp: &Voice) -> Result<Proof, Vec<Refusal>> {
    let mut out = Vec::new();
    if !matches!(ex.species, Species::First | Species::Second | Species::Fourth) {
        out.push(Refusal::new(Rule::Unsupported, 0, None, "checks species 1, 2 and 4 only"));
        return Err(out);
    }
    let n = ex.cf.len();
    if expected_len(ex.species, n, ex.lead_rest) != Some(cp.len()) {
        out.push(Refusal::new(Rule::Shape, 0, None, "counterpoint length does not fit the cantus"));
        return Err(out);
    }
    let c = Ctx { cf: &ex.cf, cf_part: ex.cf_part, mode: ex.mode, species: ex.species, lead_rest: ex.lead_rest };
    let mut intervals = Vec::new();
    for s in c.first()..=c.last() {
        let j = s - c.first();
        let get = |k: Option<usize>| k.and_then(|k| cp.get(k));
        let Some(cur) = cp.get(j) else { break };
        slot_refusals(&c, s, get(j.checked_sub(2)), get(j.checked_sub(1)), cur, &mut out);
        if let Some(cfp) = c.cf_at(s) {
            let (lo, hi) = c.sides(cfp, cur);
            intervals.push(Interval::between(lo, hi));
        }
    }
    if !out.is_empty() {
        return Err(out);
    }
    Ok(Proof {
        bars: bar16(n),
        rules_checked: u16::try_from(Rule::ALL_HARD.len()).unwrap_or(0),
        intervals,
    })
}
