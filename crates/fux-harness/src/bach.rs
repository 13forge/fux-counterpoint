//! `fux-harness bach`: Fux's prohibitions measured on the 370 Bach chorales.
//!
//! Three views of every chorale:
//! - `attack`: a slice at every attack in any voice; free-texture rules
//!   (`fux_core::free`). The primary view.
//! - `beat`: a slice at every notated beat; the same free-texture rules.
//! - `strict`: the unchanged species-1 checker (`fux_core::check`) run
//!   on every voice pair (lower voice as cantus, upper as counterpoint) over
//!   the beat grid, one segment per stretch where both voices sound.
//!
//! Every hit is classified into exactly one bucket and the bucket counts are
//! asserted to add up to the total:
//! - A: a contrapuntal breach Fux prohibits in any texture.
//! - B: a refusal caused by applying two-voice/species rules to four-voice
//!   florid writing (upper-pair 4ths, start/end/cadence formulas, prepared or
//!   tied suspensions, sub-beat dissonance, leap limits, spacing, gamut).
//! - C: a seam: the transition crosses a fermata phrase boundary, or the hit
//!   sits in the anacrusis (bar 0).
//!
//! Seams are checked first, then B reasons, else A.

use crate::{esc, name};
use fux_core::free::{analyse, Basis, Finding, FreeRule, Tally, PAIRS, PAIR_NAMES, VOICE_NAMES};
use fux_core::{check, CfPart, Exercise, Interval, Mode, Pitch, Quality, Rule, Species, Voice};
use fux_oracle::chorale::{parse_chorale, Chorale, ChoraleError, KeyMode, Placed, Reduction};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

const COMMIT: &str = include_str!("../../../data/BACH_COMMIT");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum View {
    Attack,
    Beat,
    Strict,
}

impl View {
    const ALL: [View; 3] = [View::Attack, View::Beat, View::Strict];
    pub const fn code(self) -> &'static str {
        match self {
            View::Attack => "attack",
            View::Beat => "beat",
            View::Strict => "strict",
        }
    }
    pub fn parse(s: &str) -> Option<View> {
        View::ALL.into_iter().find(|v| v.code() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bucket {
    A,
    B,
    C,
}

impl Bucket {
    const ALL: [Bucket; 3] = [Bucket::A, Bucket::B, Bucket::C];
    pub const fn code(self) -> &'static str {
        match self {
            Bucket::A => "A",
            Bucket::B => "B",
            Bucket::C => "C",
        }
    }
    pub fn parse(s: &str) -> Option<Bucket> {
        Bucket::ALL.into_iter().find(|b| b.code().eq_ignore_ascii_case(s))
    }
    fn idx(self) -> usize {
        match self {
            Bucket::A => 0,
            Bucket::B => 1,
            Bucket::C => 2,
        }
    }
}

/// Command-line options for `bach`.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub json: bool,
    pub split: bool,
    pub list: Option<String>,
    pub receipts: bool,
    pub bucket: Option<Bucket>,
    pub pair: Option<String>,
    pub view: Option<View>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RuleId {
    Free(FreeRule),
    Strict(Rule),
}

impl RuleId {
    fn code(self) -> &'static str {
        match self {
            RuleId::Free(r) => r.code(),
            RuleId::Strict(r) => r.code(),
        }
    }
}

#[derive(Clone, Debug)]
struct Hit {
    piece: usize,
    view: View,
    rule: RuleId,
    /// Melodic / leading-tone rule: `upper == lower` is the voice.
    melodic: bool,
    upper: u8,
    lower: u8,
    slice: usize,
    from_slice: usize,
    /// Pair rules: lower -> upper at the hit. Melodic rules: from -> to.
    /// Strict rules: the interval the checker reported.
    interval: Option<Interval>,
    from_interval: Option<Interval>,
    /// [upper, lower] before and at the hit (melodic: [voice, -]).
    from: [Option<Pitch>; 2],
    to: [Option<Pitch>; 2],
    across: bool,
    pickup: bool,
    bucket: Bucket,
    reason: &'static str,
    treatment: Option<&'static str>,
    /// Strict transitions only: neither voice of the pair attacks or rests
    /// strictly between the two beats, so the beat-to-beat motion is also a
    /// surface motion (Some(false) = the beat grid skipped intervening notes).
    surface: Option<bool>,
}

struct Piece {
    c: Chorale,
    num: u32,
    attack: Vec<Placed>,
    beat: Vec<Placed>,
    ta: Tally,
    tb: Tally,
    dup_of: Option<usize>,
    /// Chorale number of the canonical copy, when this one is a duplicate.
    dup_num: Option<u32>,
}

impl Piece {
    fn grid(&self, v: View) -> &[Placed] {
        match v {
            View::Attack => &self.attack,
            View::Beat | View::Strict => &self.beat,
        }
    }
}

#[derive(Default, Clone, Copy)]
struct StrictTally {
    slots: [u64; 6],
    transitions: [u64; 6],
    across: [u64; 6],
    segments: u64,
    singletons: u64,
}

impl StrictTally {
    fn add(&mut self, o: &StrictTally) {
        for (a, b) in self.slots.iter_mut().zip(o.slots) {
            *a += b;
        }
        for (a, b) in self.transitions.iter_mut().zip(o.transitions) {
            *a += b;
        }
        for (a, b) in self.across.iter_mut().zip(o.across) {
            *a += b;
        }
        self.segments += o.segments;
        self.singletons += o.singletons;
    }
}

// ---------------------------------------------------------------- helpers

/// "x.xx" per 1000, integer math.
fn per1000(n: u64, d: u64) -> String {
    let v = per1000_x100(n, d);
    format!("{}.{:02}", v / 100, v % 100)
}

fn per1000_x100(n: u64, d: u64) -> u64 {
    n.saturating_mul(100_000).checked_div(d).unwrap_or(0)
}

fn u64s(x: usize) -> u64 {
    u64::try_from(x).unwrap_or(u64::MAX)
}

fn pidx(u: u8, l: u8) -> usize {
    PAIRS.iter().position(|p| *p == (u, l)).unwrap_or(0)
}

fn pair_name(u: u8, l: u8) -> &'static str {
    PAIR_NAMES.get(pidx(u, l)).copied().unwrap_or("?")
}

fn voice_name(v: u8) -> &'static str {
    VOICE_NAMES.get(usize::from(v)).copied().unwrap_or("?")
}

fn iname(i: Interval) -> String {
    let a = i.abs();
    let n = String::from_utf8_lossy(&a.name()).into_owned();
    // name() is the simple interval; show compound octave-class as P8.
    if n == "P1" && a.steps >= 7 {
        "P8".into()
    } else {
        n
    }
}

fn oname(i: Option<Interval>) -> String {
    i.map_or_else(|| "-".into(), iname)
}

fn pn(p: Option<Pitch>) -> String {
    p.map_or_else(|| "rest".into(), |p| name(&p))
}

fn between(lo: Option<Pitch>, hi: Option<Pitch>) -> Option<Interval> {
    Some(Interval::between(lo?, hi?))
}

fn is_aug_dim(i: Interval) -> bool {
    matches!(i.abs().quality(), Quality::Augmented | Quality::Diminished)
}

fn is_p4(i: Interval) -> bool {
    let a = i.abs();
    a.quality() == Quality::Perfect && a.simple().steps == 3
}

fn place(g: Option<&Placed>) -> String {
    match g {
        Some(p) => {
            let (n, d) = p.beat_fraction();
            if d == 1 {
                format!("bar {} beat {}", p.bar, n)
            } else {
                format!("bar {} beat {}/{}", p.bar, n, d)
            }
        }
        None => "?".into(),
    }
}

fn chorale_num(id: &str) -> u32 {
    id.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(0)
}

// ------------------------------------------------------- dissonance treatment

/// A voice's move: (diatonic steps, semitones) from one note to the next.
#[derive(Clone, Copy)]
struct Move {
    dia: i16,
    semis: i16,
}

impl Move {
    fn of(a: Pitch, b: Pitch) -> Move {
        Move { dia: i16::from(b.dia) - i16::from(a.dia), semis: b.semis() - a.semis() }
    }
    fn step(self) -> bool {
        self.dia.abs() == 1 || (self.dia == 0 && self.semis != 0)
    }
    fn repeat(self) -> bool {
        self.dia == 0 && self.semis == 0
    }
    fn leap(self) -> bool {
        self.dia.abs() >= 2
    }
    fn dir(self) -> i16 {
        self.semis.signum()
    }
}

/// Moves into and out of the note voice `v` attacks at `tick` (only between
/// contiguous notes; a rest breaks the line).
fn moves_at(c: &Chorale, v: usize, tick: u32) -> (Option<Move>, Option<Move>) {
    let Some((idx, n)) = c.note_at(v, tick) else { return (None, None) };
    let notes = c.voices.get(v);
    let prev = idx.checked_sub(1).and_then(|k| notes.and_then(|ns| ns.get(k))).filter(|p| p.start + p.dur == n.start);
    let next = notes.and_then(|ns| ns.get(idx + 1)).filter(|x| n.start + n.dur == x.start);
    (prev.map(|p| Move::of(p.pitch, n.pitch)), next.map(|x| Move::of(n.pitch, x.pitch)))
}

/// Species-2 window: the beat containing `p` splits 2:1. Voice `d` attacks
/// the beat and its midpoint with two equal halves; voice `o` holds one note
/// through the whole beat. `p` must sit at the midpoint.
fn two_to_one(c: &Chorale, p: &Placed, d: usize, o: usize) -> bool {
    let bt = p.beat_ticks;
    if bt < 2 || p.offset.saturating_mul(2) != bt {
        return false;
    }
    let bs = p.tick - p.offset;
    let half = bt / 2;
    let cur = c.note_at(d, p.tick);
    let first = c.note_at(d, bs);
    let held = c.note_at(o, bs);
    let (Some((ci, cn)), Some((fi, fnn)), Some((_, hn))) = (cur, first, held) else { return false };
    ci == fi + 1 && cn.start == p.tick && cn.dur == half && fnn.start == bs && fnn.dur == half && hn.start <= bs && hn.start + hn.dur >= bs + bt
}

fn label(on_beat: bool, inn: Option<Move>, out: Option<Move>) -> &'static str {
    match (inn, out) {
        (Some(a), Some(b)) if a.step() && b.step() && a.dir() == b.dir() => {
            if on_beat {
                "accented_passing"
            } else {
                "passing"
            }
        }
        (Some(a), Some(b)) if a.step() && b.step() => {
            if on_beat {
                "accented_neighbour"
            } else {
                "neighbour"
            }
        }
        (Some(a), Some(b)) if a.step() && b.repeat() => "anticipation",
        (Some(a), Some(b)) if a.step() && b.leap() => "escape",
        (Some(a), Some(b)) if a.leap() && b.step() => {
            if on_beat {
                "appoggiatura"
            } else {
                "leap_in_step_out"
            }
        }
        _ => {
            if on_beat {
                "accented_other"
            } else {
                "other"
            }
        }
    }
}

const TREATMENTS: [&str; 15] = [
    "tied_suspension",
    "restruck_preparation",
    "accented_passing",
    "accented_neighbour",
    "appoggiatura",
    "accented_other",
    "passing_2to1",
    "passing",
    "neighbour",
    "anticipation",
    "escape",
    "leap_in_step_out",
    "other",
    "held_dissonance",
    "unprepared_seam",
];

/// How a dissonance is treated (free views only).
fn treatment(c: &Chorale, grid: &[Placed], f: &Finding) -> &'static str {
    let i = usize::try_from(f.slice).unwrap_or(0);
    let Some(cur) = grid.get(i) else { return "other" };
    let prev = i.checked_sub(1).and_then(|j| grid.get(j)).filter(|g| g.phrase == cur.phrase);
    let (u, l) = (usize::from(f.upper), usize::from(f.lower));
    let att = |v: usize| cur.slice.attack.get(v).copied().unwrap_or(false);
    let pit = |g: &Placed, v: usize| g.slice.pitch.get(v).copied().flatten();
    if f.rule == FreeRule::StrongDissonancePrepared {
        let held = |v: usize| prev.is_some_and(|pg| pit(pg, v) == pit(cur, v)) && !att(v);
        return if held(u) || held(l) { "tied_suspension" } else { "restruck_preparation" };
    }
    let cands: Vec<usize> = [u, l].into_iter().filter(|v| att(*v)).collect();
    if cands.is_empty() {
        // Neither voice of the pair was struck here: the dissonance is
        // sounding over from the previous slice (or opens a phrase).
        return if prev.is_none() { "unprepared_seam" } else { "held_dissonance" };
    }
    // Prefer the struck voice whose line is stepwise in and out.
    let mut best: Option<(usize, Option<Move>, Option<Move>)> = None;
    for v in cands {
        let (a, b) = moves_at(c, v, cur.tick);
        let stepwise = a.is_some_and(Move::step) && b.is_some_and(Move::step);
        let better = match best {
            None => true,
            Some((_, ba, bb)) => stepwise && !(ba.is_some_and(Move::step) && bb.is_some_and(Move::step)),
        };
        if better {
            best = Some((v, a, b));
        }
    }
    let Some((d, inn, out)) = best else { return "other" };
    let lab = label(cur.slice.on_beat, inn, out);
    if lab == "passing" {
        let o = if d == u { l } else { u };
        if two_to_one(c, cur, d, o) {
            return "passing_2to1";
        }
    }
    lab
}

// ------------------------------------------------------------- buckets

fn free_vertical(r: FreeRule) -> bool {
    matches!(r, FreeRule::StrongDissonanceUnprepared | FreeRule::StrongDissonancePrepared | FreeRule::WeakDissonance | FreeRule::VoiceCrossing)
}

fn free_bucket(r: FreeRule, across: bool, pickup: bool, treat: Option<&'static str>) -> (Bucket, &'static str) {
    if across {
        return (Bucket::C, "across_fermata");
    }
    if pickup {
        return (Bucket::C, "pickup");
    }
    match r {
        FreeRule::StrongDissonancePrepared => (Bucket::B, treat.unwrap_or("prepared")),
        FreeRule::WeakDissonance => (Bucket::B, "sub_beat_dissonance"),
        FreeRule::LeadingToneUnresolved => (Bucket::B, "leading_tone_cadence"),
        FreeRule::StrongDissonanceUnprepared => (Bucket::A, "unprepared_dissonance"),
        other => (Bucket::A, other.code()),
    }
}

fn strict_transition(r: Rule) -> bool {
    matches!(r, Rule::ParallelPerfect | Rule::DirectPerfect | Rule::VoiceOverlap | Rule::MelodicTritone | Rule::ForbiddenLeap | Rule::Cadence)
}

struct StrictCtx {
    across: bool,
    pickup: bool,
    upper_pair: bool,
    /// Dissonance only: (prepared, tied).
    prep: (bool, bool),
}

fn strict_bucket(r: Rule, found: Option<Interval>, x: &StrictCtx) -> (Bucket, &'static str) {
    if x.across {
        return (Bucket::C, "across_fermata");
    }
    if x.pickup {
        return (Bucket::C, "pickup");
    }
    match r {
        Rule::StartNotPerfect | Rule::EndNotOctave | Rule::Cadence => (Bucket::B, "start_end_cadence"),
        Rule::MidUnison => (Bucket::B, "unison"),
        Rule::OutOfMode => (Bucket::B, "outside_modal_gamut"),
        Rule::TooFarApart => (Bucket::B, "spacing"),
        Rule::ForbiddenLeap => {
            if found.is_some_and(is_aug_dim) {
                (Bucket::A, "melodic_aug_dim")
            } else {
                (Bucket::B, "leap_limit")
            }
        }
        Rule::Dissonance => {
            if x.upper_pair && found.is_some_and(is_p4) {
                (Bucket::B, "upper_pair_p4")
            } else if x.prep.0 {
                (Bucket::B, if x.prep.1 { "tied_suspension" } else { "restruck_preparation" })
            } else {
                (Bucket::A, "unprepared_dissonance")
            }
        }
        Rule::ParallelPerfect | Rule::DirectPerfect | Rule::VoiceCrossing | Rule::VoiceOverlap | Rule::MelodicTritone => (Bucket::A, r.code()),
        _ => (Bucket::B, "other_scope"),
    }
}

const B_REASONS_STRICT: [&str; 9] = ["upper_pair_p4", "start_end_cadence", "tied_suspension", "restruck_preparation", "leap_limit", "spacing", "unison", "outside_modal_gamut", "other_scope"];

// ------------------------------------------------------------ hit builders

fn free_hits(pi: usize, p: &Piece, view: View, findings: &[Finding], out: &mut Vec<Hit>) {
    let grid = p.grid(view);
    let phr = |i: usize| grid.get(i).map_or(0, |g| g.phrase);
    let pk = |i: usize| grid.get(i).is_some_and(|g| g.pickup);
    for f in findings {
        let slice = usize::try_from(f.slice).unwrap_or(0);
        let from_slice = usize::try_from(f.from_slice).unwrap_or(0);
        let melodic = matches!(f.rule.basis(), Basis::MelodicMoves | Basis::LeadingTones);
        let vertical = free_vertical(f.rule);
        let across = !vertical && phr(from_slice) != phr(slice);
        let pickup = pk(slice) || (!vertical && pk(from_slice));
        let (interval, from_interval) = if melodic {
            (between(f.from[0], f.to[0]), None)
        } else {
            (between(f.to[1], f.to[0]), between(f.from[1], f.from[0]))
        };
        let dissonance = matches!(f.rule, FreeRule::StrongDissonanceUnprepared | FreeRule::StrongDissonancePrepared | FreeRule::WeakDissonance);
        let treat = dissonance.then(|| treatment(&p.c, grid, f));
        let (bucket, reason) = free_bucket(f.rule, across, pickup, treat);
        out.push(Hit {
            piece: pi,
            view,
            rule: RuleId::Free(f.rule),
            melodic,
            upper: f.upper,
            lower: f.lower,
            slice,
            from_slice,
            interval,
            from_interval,
            from: f.from,
            to: f.to,
            across,
            pickup,
            bucket,
            reason,
            treatment: treat,
            surface: None,
        });
    }
}

/// Run the unchanged checker on every voice pair over the beat grid.
fn strict_hits(pi: usize, p: &Piece, split: bool, out: &mut Vec<Hit>) -> StrictTally {
    let grid = &p.beat;
    let mut st = StrictTally::default();
    for (k, (u, l)) in PAIRS.iter().enumerate() {
        let (uu, ll) = (usize::from(*u), usize::from(*l));
        let pit = |i: usize, v: usize| grid.get(i).and_then(|g| g.slice.pitch.get(v).copied().flatten());
        let mut segs: Vec<Vec<usize>> = Vec::new();
        let mut seg: Vec<usize> = Vec::new();
        for i in 0..grid.len() {
            let both = pit(i, uu).is_some() && pit(i, ll).is_some();
            let seam = split && seg.last().is_some_and(|j| grid.get(*j).map(|g| g.phrase) != grid.get(i).map(|g| g.phrase));
            if (!both || seam) && !seg.is_empty() {
                segs.push(std::mem::take(&mut seg));
            }
            if both {
                seg.push(i);
            }
        }
        if !seg.is_empty() {
            segs.push(seg);
        }
        for seg in segs {
            if seg.len() < 2 {
                st.singletons += 1;
                continue;
            }
            st.segments += 1;
            if let Some(x) = st.slots.get_mut(k) {
                *x += u64s(seg.len());
            }
            if let Some(x) = st.transitions.get_mut(k) {
                *x += u64s(seg.len() - 1);
            }
            for w in seg.windows(2) {
                if let [a, b] = w {
                    if grid.get(*a).map(|g| g.phrase) != grid.get(*b).map(|g| g.phrase) {
                        if let Some(x) = st.across.get_mut(k) {
                            *x += 1;
                        }
                    }
                }
            }
            let lower: Vec<Pitch> = seg.iter().filter_map(|i| pit(*i, ll)).collect();
            let upper: Vec<Pitch> = seg.iter().filter_map(|i| pit(*i, uu)).collect();
            let ex = Exercise {
                id: String::new(),
                figure: String::new(),
                species: Species::First,
                mode: Mode::Ionian,
                cf_part: CfPart::Lower,
                lead_rest: false,
                cf: Voice::new(lower),
                solution: None,
            };
            let upper = Voice::new(upper);
            let Err(refusals) = check(&ex, &upper) else { continue };
            for r in refusals {
                // A chorale has no single Fux mode: out_of_mode means outside the
                // whole Fux gamut, not outside the placeholder mode's own ficta.
                if r.rule == Rule::OutOfMode && upper.get(usize::from(r.at)).is_some_and(Mode::any_allows) {
                    continue;
                }
                let slot = usize::from(r.at);
                let Some(&slice) = seg.get(slot) else { continue };
                let prev = slot.checked_sub(1).and_then(|s| seg.get(s)).copied();
                let from_slice = if strict_transition(r.rule) { prev.unwrap_or(slice) } else { slice };
                let g = grid.get(slice);
                let gf = grid.get(from_slice);
                let across = g.map(|x| x.phrase) != gf.map(|x| x.phrase);
                let pickup = g.is_some_and(|x| x.pickup) || gf.is_some_and(|x| x.pickup);
                let to = [pit(slice, uu), pit(slice, ll)];
                let from = prev.map_or([None, None], |j| [pit(j, uu), pit(j, ll)]);
                let same_phrase = prev.is_some_and(|j| grid.get(j).map(|x| x.phrase) == g.map(|x| x.phrase));
                let att = |v: usize| g.is_some_and(|x| x.slice.attack.get(v).copied().unwrap_or(false));
                let prep_u = same_phrase && from[0].is_some() && from[0] == to[0];
                let prep_l = same_phrase && from[1].is_some() && from[1] == to[1];
                let tied = (prep_u && !att(uu)) || (prep_l && !att(ll));
                let ctx = StrictCtx { across, pickup, upper_pair: *l != 3, prep: (prep_u || prep_l, tied) };
                let (bucket, reason) = strict_bucket(r.rule, r.found, &ctx);
                let surface = strict_transition(r.rule).then(|| {
                    let (t0, t1) = (gf.map_or(0, |x| x.tick), g.map_or(0, |x| x.tick));
                    // No attack (and no rest) in this voice strictly between the beats:
                    // it either holds one note, or its note at t0 lasts until t1 and
                    // the next note is struck exactly on t1.
                    let direct = |v: usize| match (p.c.note_at(v, t0), p.c.note_at(v, t1)) {
                        (Some((a, na)), Some((b, nb))) => a == b || (b == a + 1 && nb.start == t1 && na.start + na.dur == t1),
                        _ => false,
                    };
                    direct(uu) && direct(ll)
                });
                out.push(Hit {
                    piece: pi,
                    view: View::Strict,
                    rule: RuleId::Strict(r.rule),
                    melodic: false,
                    upper: *u,
                    lower: *l,
                    slice,
                    from_slice,
                    interval: r.found,
                    from_interval: between(from[1], from[0]),
                    from,
                    to,
                    across,
                    pickup,
                    bucket,
                    reason,
                    treatment: None,
                    surface,
                });
            }
        }
    }
    st
}

// ------------------------------------------------------------ duplicates

/// Transposition-invariant keys: the whole harmonisation, and the soprano.
fn dup_keys(c: &Chorale) -> (String, String) {
    let anchor = c.voices.first().and_then(|v| v.first()).map(|n| n.pitch);
    let rel = |p: Pitch| anchor.map_or((0, 0), |a| (i16::from(p.dia) - i16::from(a.dia), p.semis() - a.semis()));
    let mut harm = String::new();
    let mut tune = String::new();
    for (v, notes) in c.voices.iter().enumerate() {
        for n in notes {
            let (d, s) = rel(n.pitch);
            let _ = write!(harm, "{v}:{}:{}:{d}:{s};", n.start, n.dur);
            if v == 0 {
                let _ = write!(tune, "{}:{}:{d}:{s};", n.start, n.dur);
            }
        }
    }
    (harm, tune)
}

// ------------------------------------------------------------ aggregation

#[derive(Default, Clone)]
struct Row {
    total: u64,
    within: u64,
    across: u64,
    pickup: u64,
    chorales: BTreeSet<usize>,
    by_pair: [u64; 6],
    by_voice: [u64; 4],
    in_dups: u64,
    buckets: [u64; 3],
}

fn rules_of(view: View) -> Vec<RuleId> {
    match view {
        View::Attack | View::Beat => FreeRule::ALL.iter().map(|r| RuleId::Free(*r)).collect(),
        View::Strict => Rule::ALL_HARD.iter().map(|r| RuleId::Strict(*r)).collect(),
    }
}

fn rows(hits: &[&Hit], pieces: &[Piece], view: View) -> Vec<(RuleId, Row)> {
    let mut out: Vec<(RuleId, Row)> = rules_of(view).into_iter().map(|r| (r, Row::default())).collect();
    for h in hits.iter().filter(|h| h.view == view) {
        let Some((_, row)) = out.iter_mut().find(|(r, _)| *r == h.rule) else { continue };
        row.total += 1;
        if h.across {
            row.across += 1;
        } else {
            row.within += 1;
        }
        if h.pickup {
            row.pickup += 1;
        }
        row.chorales.insert(h.piece);
        if h.melodic {
            if let Some(x) = row.by_voice.get_mut(usize::from(h.upper)) {
                *x += 1;
            }
        } else if let Some(x) = row.by_pair.get_mut(pidx(h.upper, h.lower)) {
            *x += 1;
        }
        if pieces.get(h.piece).is_some_and(|p| p.dup_of.is_some()) {
            row.in_dups += 1;
        }
        if let Some(x) = row.buckets.get_mut(h.bucket.idx()) {
            *x += 1;
        }
    }
    out
}

/// (all, across) denominator for a free rule.
fn free_den(t: &Tally, r: FreeRule) -> (u64, u64) {
    let s = |a: &[u32]| a.iter().map(|x| u64::from(*x)).sum::<u64>();
    match r.basis() {
        Basis::PairTransitions => (s(&t.transitions), s(&t.transitions_across)),
        Basis::OnBeatPairSlices => (s(&t.on_beat_slices), 0),
        Basis::OffBeatPairSlices => (s(&t.off_beat_slices), 0),
        Basis::MelodicMoves => (s(&t.melodic_moves), s(&t.melodic_moves_across)),
        Basis::LeadingTones => (s(&t.leading_tones), s(&t.leading_tones_across)),
    }
}

fn basis_name(r: RuleId) -> &'static str {
    match r {
        RuleId::Free(f) => match f.basis() {
            Basis::PairTransitions => "pair transitions",
            Basis::OnBeatPairSlices => "on-beat pair slices",
            Basis::OffBeatPairSlices => "off-beat pair slices",
            Basis::MelodicMoves => "melodic moves",
            Basis::LeadingTones => "leading tones over tonic bass",
        },
        RuleId::Strict(s) => {
            if strict_transition(s) {
                "pair-beat transitions"
            } else {
                "pair beats"
            }
        }
    }
}

fn strict_den(t: &StrictTally, r: Rule) -> (u64, u64) {
    if strict_transition(r) {
        (t.transitions.iter().sum(), t.across.iter().sum())
    } else {
        (t.slots.iter().sum(), 0)
    }
}

fn den(view: View, r: RuleId, ta: &Tally, tb: &Tally, ts: &StrictTally) -> (u64, u64) {
    match (view, r) {
        (View::Attack, RuleId::Free(f)) => free_den(ta, f),
        (View::Beat, RuleId::Free(f)) => free_den(tb, f),
        (_, RuleId::Strict(s)) => strict_den(ts, s),
        _ => (0, 0),
    }
}

fn matches_pair(h: &Hit, want: &str) -> bool {
    if h.melodic {
        voice_name(h.upper).eq_ignore_ascii_case(want)
    } else {
        pair_name(h.upper, h.lower).eq_ignore_ascii_case(want)
    }
}

// ------------------------------------------------------------ rendering

fn describe(p: &Piece, h: &Hit) -> String {
    let grid = p.grid(h.view);
    let at = place(grid.get(h.slice));
    let mut flags = String::new();
    if h.across {
        flags.push_str(" across_fermata");
    }
    if h.pickup {
        flags.push_str(" pickup");
    }
    if let Some(t) = h.treatment {
        let _ = write!(flags, " treatment={t}");
    }
    if h.surface == Some(false) {
        flags.push_str(" through_passing_notes");
    }
    let head = format!("[{} {} {}] chor{:03} ({}) {}", h.view.code(), h.bucket.code(), h.reason, p.num, p.c.bwv, at);
    if h.melodic {
        let from_at = place(grid.get(h.from_slice));
        format!("{head}: {} {} -> {} ({}) from {}{}", voice_name(h.upper), pn(h.from[0]), pn(h.to[0]), oname(h.interval), from_at, flags)
    } else {
        format!(
            "{head}: {} {} {}->{} / {} {}->{} ({} -> {}){}",
            pair_name(h.upper, h.lower),
            voice_name(h.upper),
            pn(h.from[0]),
            pn(h.to[0]),
            voice_name(h.lower),
            pn(h.from[1]),
            pn(h.to[1]),
            oname(h.from_interval),
            oname(h.interval),
            flags
        )
    }
}

fn jstr(p: Option<Pitch>) -> String {
    p.map_or_else(|| "null".into(), |p| format!("\"{}\"", name(&p)))
}

fn receipt(p: &Piece, h: &Hit) -> String {
    let grid = p.grid(h.view);
    let g = grid.get(h.slice);
    let (num, den) = g.map_or((0, 1), Placed::beat_fraction);
    let bar = g.map_or(0, |x| x.bar);
    let dup = p.dup_num.map_or_else(|| "null".into(), |n| n.to_string());
    let mut s = format!(
        "{{\"chorale\":{},\"bwv\":\"{}\",\"view\":\"{}\",\"bucket\":\"{}\",\"reason\":\"{}\",\"rule\":\"{}\",\"bar\":{},\"beat_num\":{},\"beat_den\":{},",
        p.num,
        esc(&p.c.bwv),
        h.view.code(),
        h.bucket.code(),
        h.reason,
        h.rule.code(),
        bar,
        num,
        den
    );
    if h.melodic {
        let _ = write!(s, "\"kind\":\"melodic\",\"voice\":\"{}\",\"interval\":\"{}\",\"from\":{},\"to\":{},", voice_name(h.upper), oname(h.interval), jstr(h.from[0]), jstr(h.to[0]));
    } else {
        let _ = write!(
            s,
            "\"kind\":\"pair\",\"pair\":\"{}\",\"interval\":\"{}\",\"from_interval\":\"{}\",\"lower\":{},\"upper\":{},\"lower_from\":{},\"upper_from\":{},",
            pair_name(h.upper, h.lower),
            oname(h.interval),
            oname(h.from_interval),
            jstr(h.to[1]),
            jstr(h.to[0]),
            jstr(h.from[1]),
            jstr(h.from[0])
        );
    }
    let treat = h.treatment.map_or_else(|| "null".into(), |t| format!("\"{t}\""));
    let surf = h.surface.map_or_else(|| "null".into(), |b| b.to_string());
    let _ = write!(s, "\"treatment\":{},\"surface_consecutive\":{},\"across_fermata\":{},\"pickup\":{},\"duplicate_of\":{}}}", treat, surf, h.across, h.pickup, dup);
    s
}

// ------------------------------------------------------------ entry point

pub fn run(root: &Path, o: &Options) -> Result<String, String> {
    let dir = root.join("kern");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|_| format!("no corpus under {} (run data/fetch-bach.sh)", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "krn"))
        .collect();
    files.sort();
    let mut failed: Vec<(String, ChoraleError)> = Vec::new();
    let mut pieces: Vec<Piece> = Vec::new();
    for f in &files {
        let id = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let Ok(text) = std::fs::read_to_string(f) else {
            failed.push((id, ChoraleError::SpineCount(0)));
            continue;
        };
        match parse_chorale(&id, &text) {
            Ok(c) => {
                let attack = c.grid(Reduction::Attacks);
                let beat = c.grid(Reduction::Beats);
                let num = chorale_num(&c.id);
                pieces.push(Piece { c, num, attack, beat, ta: Tally::default(), tb: Tally::default(), dup_of: None, dup_num: None });
            }
            Err(e) => failed.push((id, e)),
        }
    }

    // Duplicate harmonisations (transposition-invariant, exact).
    let mut harm_groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut tune_groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, p) in pieces.iter().enumerate() {
        let (h, t) = dup_keys(&p.c);
        harm_groups.entry(h).or_default().push(i);
        tune_groups.entry(t).or_default().push(i);
    }
    let mut dup_lists: Vec<Vec<usize>> = harm_groups.values().filter(|g| g.len() > 1).cloned().collect();
    dup_lists.sort();
    for g in &dup_lists {
        if let Some((&first, rest)) = g.split_first() {
            let num = pieces.get(first).map(|p| p.num);
            for &i in rest {
                if let Some(p) = pieces.get_mut(i) {
                    p.dup_of = Some(first);
                    p.dup_num = num;
                }
            }
        }
    }
    let same_tune_groups = tune_groups.values().filter(|g| g.len() > 1).count();
    let same_tune_chorales: usize = tune_groups.values().filter(|g| g.len() > 1).map(Vec::len).sum();

    // Analyse.
    let mut hits: Vec<Hit> = Vec::new();
    let mut ts = StrictTally::default();
    for pi in 0..pieces.len() {
        let Some(p) = pieces.get(pi) else { continue };
        let pa: Vec<u32> = p.attack.iter().map(|g| g.phrase).collect();
        let sa: Vec<_> = p.attack.iter().map(|g| g.slice).collect();
        let (fa, ta) = analyse(&sa, p.c.tonic, &pa);
        let pb: Vec<u32> = p.beat.iter().map(|g| g.phrase).collect();
        let sb: Vec<_> = p.beat.iter().map(|g| g.slice).collect();
        let (fb, tb) = analyse(&sb, p.c.tonic, &pb);
        free_hits(pi, p, View::Attack, &fa, &mut hits);
        free_hits(pi, p, View::Beat, &fb, &mut hits);
        let st = strict_hits(pi, p, o.split, &mut hits);
        ts.add(&st);
        if let Some(pm) = pieces.get_mut(pi) {
            pm.ta = ta;
            pm.tb = tb;
        }
    }

    // Every hit has exactly one bucket: assert A + B + C == total, per view.
    for v in View::ALL {
        let n = hits.iter().filter(|h| h.view == v).count();
        let by: usize = Bucket::ALL.iter().map(|b| hits.iter().filter(|h| h.view == v && h.bucket == *b).count()).sum();
        if n != by {
            return Err(format!("bucket accounting failed for view {}: {} != {}", v.code(), by, n));
        }
    }

    // --split-fermatas: transitions across a seam are not evaluated.
    let kept: Vec<&Hit> = hits.iter().filter(|h| !(o.split && h.across)).collect();
    let mut ta = Tally::default();
    let mut tb = Tally::default();
    for p in &pieces {
        ta.add(&p.ta);
        tb.add(&p.tb);
    }
    if o.split {
        strip_across(&mut ta);
        strip_across(&mut tb);
        for (a, b) in ts.transitions.iter_mut().zip(ts.across) {
            *a = a.saturating_sub(b);
        }
        ts.across = [0; 6];
    }

    // Filtered outputs.
    let filt = |h: &&&Hit| {
        o.view.is_none_or_eq(h.view)
            && o.bucket.is_none_or_eq(h.bucket)
            && o.pair.as_deref().is_none_or_with(|w| matches_pair(h, w))
            && o.list.as_deref().is_none_or_with(|r| h.rule.code() == r)
    };
    if o.receipts {
        let mut s = String::new();
        for h in kept.iter().filter(filt) {
            if let Some(p) = pieces.get(h.piece) {
                let _ = writeln!(s, "{}", receipt(p, h));
            }
        }
        return Ok(s);
    }
    if o.list.is_some() {
        let mut s = String::new();
        for h in kept.iter().filter(filt) {
            if let Some(p) = pieces.get(h.piece) {
                let _ = writeln!(s, "{}", describe(p, h));
            }
        }
        return Ok(s);
    }
    if o.bucket.is_some() || o.pair.is_some() {
        let mut s = String::new();
        let _ = writeln!(s, "filtered: view={} bucket={} pair={}", o.view.map_or("all", View::code), o.bucket.map_or("all", Bucket::code), o.pair.as_deref().unwrap_or("all"));
        for v in View::ALL.into_iter().filter(|v| o.view.is_none_or_eq(*v)) {
            let sel: Vec<&Hit> = kept.iter().filter(filt).filter(|h| h.view == v).copied().collect();
            let _ = writeln!(s, "\n{} view: {} hits", v.code(), sel.len());
            for (r, row) in rows(&sel, &pieces, v).iter().filter(|(_, row)| row.total > 0) {
                let _ = writeln!(s, "  {:<36} {:>6}  (A {} B {} C {})", r.code(), row.total, row.buckets[0], row.buckets[1], row.buckets[2]);
            }
        }
        return Ok(s);
    }

    let rep = Report { o, files: files.len(), failed: &failed, pieces: &pieces, kept: &kept, ta: &ta, tb: &tb, ts: &ts, dup_lists: &dup_lists, same_tune_groups, same_tune_chorales };
    Ok(if o.json { rep.json() } else { rep.text() })
}

fn strip_across(t: &mut Tally) {
    for (a, b) in t.transitions.iter_mut().zip(t.transitions_across) {
        *a = a.saturating_sub(b);
    }
    for (a, b) in t.melodic_moves.iter_mut().zip(t.melodic_moves_across) {
        *a = a.saturating_sub(b);
    }
    for (a, b) in t.leading_tones.iter_mut().zip(t.leading_tones_across) {
        *a = a.saturating_sub(b);
    }
    t.transitions_across = [0; 6];
    t.melodic_moves_across = [0; 4];
    t.leading_tones_across = [0; 4];
}

/// Small Option helpers (MSRV 1.75: no `is_none_or`).
trait OptEq<T> {
    fn is_none_or_eq(&self, v: T) -> bool;
}
impl<T: PartialEq + Copy> OptEq<T> for Option<T> {
    fn is_none_or_eq(&self, v: T) -> bool {
        match self {
            None => true,
            Some(x) => *x == v,
        }
    }
}
trait OptWith {
    fn is_none_or_with(&self, f: impl Fn(&str) -> bool) -> bool;
}
impl OptWith for Option<&str> {
    fn is_none_or_with(&self, f: impl Fn(&str) -> bool) -> bool {
        match self {
            None => true,
            Some(x) => f(x),
        }
    }
}

struct Report<'a> {
    o: &'a Options,
    files: usize,
    failed: &'a [(String, ChoraleError)],
    pieces: &'a [Piece],
    kept: &'a [&'a Hit],
    ta: &'a Tally,
    tb: &'a Tally,
    ts: &'a StrictTally,
    dup_lists: &'a [Vec<usize>],
    same_tune_groups: usize,
    same_tune_chorales: usize,
}

struct SeamStats {
    chorales_with: usize,
    seams: usize,
    clusters: usize,
    partial: usize,
    disagree: usize,
}

/// Melodic aug/dim per key family.
#[derive(Default)]
struct MelStat {
    moves: u64,
    tritone: u64,
    aug: u64,
    dim: u64,
    by_interval: BTreeMap<String, u64>,
}

struct Extras {
    crossing_by_pair: [u64; 6],
    unequal_p5_d5: [u64; 6],
    unequal_d5_p5: [u64; 6],
    melodic_by_key: BTreeMap<KeyMode, MelStat>,
    keys: BTreeMap<KeyMode, usize>,
    /// rule -> treatment -> count (attack view, within phrase)
    treat: BTreeMap<&'static str, BTreeMap<&'static str, u64>>,
    strict_b: BTreeMap<&'static str, u64>,
    strict_a_pairs: BTreeMap<&'static str, [u64; 6]>,
    /// Strict bucket-A transitions: reason -> (surface consecutive, through notes).
    strict_surface: BTreeMap<&'static str, (u64, u64)>,
    dups_hits: [u64; 3],
}

impl Report<'_> {
    fn seam_stats(&self) -> SeamStats {
        let mut s = SeamStats { chorales_with: 0, seams: 0, clusters: 0, partial: 0, disagree: 0 };
        for p in self.pieces {
            if !p.c.seams.is_empty() {
                s.chorales_with += 1;
            }
            s.seams += p.c.seams.len();
            s.clusters += p.c.fermatas.len();
            s.partial += p.c.fermatas.iter().filter(|f| f.voices < 4).count();
            s.disagree += p.c.fermatas.iter().filter(|f| !f.ends_agree).count();
        }
        s
    }

    fn extras(&self) -> Extras {
        let mut e = Extras {
            crossing_by_pair: [0; 6],
            unequal_p5_d5: [0; 6],
            unequal_d5_p5: [0; 6],
            melodic_by_key: BTreeMap::new(),
            keys: BTreeMap::new(),
            treat: BTreeMap::new(),
            strict_b: BTreeMap::new(),
            strict_a_pairs: BTreeMap::new(),
            strict_surface: BTreeMap::new(),
            dups_hits: [0; 3],
        };
        for p in self.pieces {
            let k = p.c.key_mode.unwrap_or(KeyMode::Modal);
            *e.keys.entry(k).or_default() += 1;
            let ent = e.melodic_by_key.entry(k).or_default();
            ent.moves += p.ta.melodic_moves.iter().map(|x| u64::from(*x)).sum::<u64>();
            if self.o.split {
                ent.moves = ent.moves.saturating_sub(p.ta.melodic_moves_across.iter().map(|x| u64::from(*x)).sum::<u64>());
            }
        }
        for h in self.kept {
            let Some(p) = self.pieces.get(h.piece) else { continue };
            if p.dup_of.is_some() {
                if let Some(x) = e.dups_hits.get_mut(match h.view {
                    View::Attack => 0,
                    View::Beat => 1,
                    View::Strict => 2,
                }) {
                    *x += 1;
                }
            }
            match (h.view, h.rule) {
                (View::Attack, RuleId::Free(r)) => {
                    let k = pidx(h.upper, h.lower);
                    match r {
                        FreeRule::VoiceCrossing => {
                            if let Some(x) = e.crossing_by_pair.get_mut(k) {
                                *x += 1;
                            }
                        }
                        FreeRule::UnequalFifths => {
                            let from_perfect = h.from_interval.is_some_and(|i| i.abs().quality() == Quality::Perfect);
                            let arr = if from_perfect { &mut e.unequal_p5_d5 } else { &mut e.unequal_d5_p5 };
                            if let Some(x) = arr.get_mut(k) {
                                *x += 1;
                            }
                        }
                        FreeRule::MelodicTritone | FreeRule::MelodicAugmented | FreeRule::MelodicDiminished if !h.across => {
                            let km = p.c.key_mode.unwrap_or(KeyMode::Modal);
                            let ent = e.melodic_by_key.entry(km).or_default();
                            match r {
                                FreeRule::MelodicTritone => ent.tritone += 1,
                                FreeRule::MelodicAugmented => ent.aug += 1,
                                _ => ent.dim += 1,
                            }
                            *ent.by_interval.entry(oname(h.interval)).or_default() += 1;
                        }
                        _ => {}
                    }
                    if let Some(t) = h.treatment {
                        if !h.pickup {
                            *e.treat.entry(r.code()).or_default().entry(t).or_default() += 1;
                        }
                    }
                }
                (View::Strict, RuleId::Strict(_)) => match h.bucket {
                    Bucket::B => *e.strict_b.entry(h.reason).or_default() += 1,
                    Bucket::A => {
                        if let Some(x) = e.strict_a_pairs.entry(h.reason).or_insert([0; 6]).get_mut(pidx(h.upper, h.lower)) {
                            *x += 1;
                        }
                        if let Some(sf) = h.surface {
                            let ent = e.strict_surface.entry(h.reason).or_default();
                            if sf {
                                ent.0 += 1;
                            } else {
                                ent.1 += 1;
                            }
                        }
                    }
                    Bucket::C => {}
                },
                _ => {}
            }
        }
        e
    }

    /// Top 10 chorales by core density (attack view, within phrase).
    fn top10(&self) -> Vec<(u64, u64, usize)> {
        let mut core = vec![0u64; self.pieces.len()];
        for h in self.kept.iter().filter(|h| h.view == View::Attack && !h.across) {
            if let (RuleId::Free(r), Some(x)) = (h.rule, core.get_mut(h.piece)) {
                if r.core() {
                    *x += 1;
                }
            }
        }
        let mut d: Vec<(u64, u64, usize)> = self
            .pieces
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let n = core.get(i).copied().unwrap_or(0);
                let t: u64 = p.ta.transitions.iter().zip(p.ta.transitions_across).map(|(a, b)| u64::from(a.saturating_sub(b))).sum();
                (per1000_x100(n, t), n, i)
            })
            .collect();
        d.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)));
        d.truncate(10);
        d
    }

    /// Cited examples: the three most frequent core attack-view rules (within
    /// phrase, canonical chorales only), spread across chorales, then every
    /// soprano-bass parallel fifth.
    fn examples(&self) -> Vec<&Hit> {
        let attack_rows = rows(self.kept, self.pieces, View::Attack);
        let mut rank: Vec<(u64, usize, FreeRule)> = attack_rows
            .iter()
            .enumerate()
            .filter_map(|(i, (r, row))| match r {
                RuleId::Free(f) if f.core() => Some((row.within, i, *f)),
                _ => None,
            })
            .collect();
        rank.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut out: Vec<&Hit> = Vec::new();
        for (k, (_, _, r)) in rank.iter().take(3).enumerate() {
            let want = if k == 0 { 4 } else { 3 };
            let mut firsts: Vec<&Hit> = Vec::new();
            let mut seen = BTreeSet::new();
            for h in self.kept.iter().filter(|h| h.view == View::Attack && h.rule == RuleId::Free(*r) && h.bucket == Bucket::A) {
                if self.pieces.get(h.piece).is_some_and(|p| p.dup_of.is_none()) && seen.insert(h.piece) {
                    firsts.push(h);
                }
            }
            let n = firsts.len();
            let take = want.min(n);
            for j in 0..take {
                if let Some(h) = firsts.get(j * n / take.max(1)) {
                    out.push(h);
                }
            }
        }
        for h in self.kept.iter().filter(|h| h.view == View::Attack && h.rule == RuleId::Free(FreeRule::ParallelFifths) && pidx(h.upper, h.lower) == 2) {
            out.push(h);
        }
        out
    }

    fn rate_cols(&self, v: View, r: RuleId, row: &Row) -> (String, String) {
        let (all, across) = den(v, r, self.ta, self.tb, self.ts);
        let within_den = all.saturating_sub(across);
        (per1000(row.total, all), per1000(row.within, within_den))
    }

    fn text(&self) -> String {
        let o = self.o;
        let mut s = String::new();
        let _ = writeln!(s, "fux-harness {} bach  (craigsapp/bach-370-chorales @ {}, CC BY-NC-SA 4.0, (c) Craig Stuart Sapp)", env!("CARGO_PKG_VERSION"), COMMIT.trim());
        let _ = writeln!(s, "files {}  parsed {}  failed {}{}", self.files, self.pieces.len(), self.failed.len(), if o.split { "   MODE: --split-fermatas (transitions across a seam are not evaluated)" } else { "" });
        for (i, e) in self.failed {
            let _ = writeln!(s, "  failed {i}: {e:?}");
        }
        let ss = self.seam_stats();
        let _ = writeln!(s, "phrase seams: {} in {} chorales, from {} fermata clusters ({} with fewer than 4 voices marked, {} whose fermata notes end on different ticks)", ss.seams, ss.chorales_with, ss.clusters, ss.partial, ss.disagree);
        let e = self.extras();
        let _ = writeln!(s, "keys: {}", e.keys.iter().map(|(k, n)| format!("{} {}", k.code(), n)).collect::<Vec<_>>().join(", "));
        let dup_n: usize = self.dup_lists.iter().map(|g| g.len().saturating_sub(1)).sum();
        let _ = writeln!(s, "duplicates: {} identical harmonisations (transposition-invariant) in {} groups; {} chorales share a soprano line with another ({} tune groups)", dup_n, self.dup_lists.len(), self.same_tune_chorales, self.same_tune_groups);
        for g in self.dup_lists {
            let ids: Vec<String> = g.iter().filter_map(|i| self.pieces.get(*i)).map(|p| format!("chor{:03} ({})", p.num, p.c.bwv)).collect();
            let _ = writeln!(s, "  {}", ids.join(" = "));
        }
        let at_slices: usize = self.pieces.iter().map(|p| p.attack.len()).sum();
        let bt_slices: usize = self.pieces.iter().map(|p| p.beat.len()).sum();
        let tr: u64 = self.ta.transitions.iter().map(|x| u64::from(*x)).sum();
        let tra: u64 = self.ta.transitions_across.iter().map(|x| u64::from(*x)).sum();
        let _ = writeln!(s, "attack grid: {} slices, {} pair transitions ({} across a seam). beat grid: {} slices. strict: {} pair segments, {} pair beats, {} pair-beat transitions ({} across), {} single-beat segments skipped", at_slices, tr, tra, bt_slices, self.ts.segments, self.ts.slots.iter().sum::<u64>(), self.ts.transitions.iter().sum::<u64>(), self.ts.across.iter().sum::<u64>(), self.ts.singletons);

        for v in [View::Attack, View::Beat] {
            let _ = writeln!(s, "\n== {} view: free-texture rules (all = within + across; per 1000 of the rule's basis) ==", v.code());
            let _ = writeln!(s, "{:<34}{:>7}{:>8}{:>8}{:>7}  {:>9}{:>9}  {:>5}  {:>6}{:>7}  A/B/C              basis", "rule", "all", "within", "across", "pickup", "/1000all", "/1000in", "chor", "S-B", "inner");
            for (r, row) in rows(self.kept, self.pieces, v) {
                let (ra, rw) = self.rate_cols(v, r, &row);
                let (sb, inner) = if row.by_voice.iter().sum::<u64>() > 0 {
                    (row.by_voice[0] + row.by_voice[3], row.by_voice[1] + row.by_voice[2])
                } else {
                    (row.by_pair[2], row.by_pair.iter().sum::<u64>() - row.by_pair[2])
                };
                let _ = writeln!(s, "{:<34}{:>7}{:>8}{:>8}{:>7}  {:>9}{:>9}  {:>5}  {:>6}{:>7}  {:<18} {}", r.code(), row.total, row.within, row.across, row.pickup, ra, rw, row.chorales.len(), sb, inner, format!("{}/{}/{}", row.buckets[0], row.buckets[1], row.buckets[2]), basis_name(r));
            }
            let _ = writeln!(s, "  (melodic rows: S-B column = soprano+bass lines, inner = alto+tenor)");
        }

        let _ = writeln!(s, "\n== strict view: unchanged species-1 checker on all 6 pairs, beat grid ==");
        let _ = writeln!(s, "{:<20}{:>8}{:>8}{:>8}{:>8}   {:>9}  basis", "rule", "A", "B", "C", "total", "/1000");
        let srows = rows(self.kept, self.pieces, View::Strict);
        let mut bt = [0u64; 3];
        let mut tot = 0u64;
        for (r, row) in &srows {
            let (all, _) = den(View::Strict, *r, self.ta, self.tb, self.ts);
            for (a, b) in bt.iter_mut().zip(row.buckets) {
                *a += b;
            }
            tot += row.total;
            let _ = writeln!(s, "{:<20}{:>8}{:>8}{:>8}{:>8}   {:>9}  {}", r.code(), row.buckets[0], row.buckets[1], row.buckets[2], row.total, per1000(row.total, all), basis_name(*r));
        }
        let _ = writeln!(s, "{:<20}{:>8}{:>8}{:>8}{:>8}   (A+B+C == total: {})", "TOTAL", bt[0], bt[1], bt[2], tot, bt.iter().sum::<u64>() == tot);
        let _ = writeln!(s, "  B by reason: {}", B_REASONS_STRICT.iter().map(|r| format!("{}={}", r, e.strict_b.get(r).copied().unwrap_or(0))).collect::<Vec<_>>().join(" "));
        let _ = writeln!(s, "  A by pair (S-A S-T S-B A-T A-B T-B):");
        for (r, v) in &e.strict_a_pairs {
            let _ = writeln!(s, "    {:<24} {:?}  (S-B {}, inner {})", r, v, v[2], v.iter().sum::<u64>() - v[2]);
        }
        let _ = writeln!(s, "  A transitions straight from beat to beat on the surface vs through intervening notes: {}", e.strict_surface.iter().map(|(r, (a, b))| format!("{r} {a}/{b}")).collect::<Vec<_>>().join(", "));
        let _ = writeln!(s, "  note: the checker tests melodic rules on the upper voice of each pair only, so a soprano leap can be counted in up to 3 pairs; parallel_perfect includes contrary-motion (anti)parallels.");

        let _ = writeln!(s, "\n== attack view breakdowns ==");
        let _ = writeln!(s, "crossing by pair (S-A S-T S-B A-T A-B T-B): {:?}", e.crossing_by_pair);
        let _ = writeln!(s, "unequal fifths by pair: P5->d5 {:?} (total {}), d5->P5 {:?} (total {})", e.unequal_p5_d5, e.unequal_p5_d5.iter().sum::<u64>(), e.unequal_d5_p5, e.unequal_d5_p5.iter().sum::<u64>());
        let _ = writeln!(s, "melodic aug/dim by key (within phrase; per 1000 melodic moves in that key family):");
        for (k, m) in &e.melodic_by_key {
            let n = e.keys.get(k).copied().unwrap_or(0);
            let nm: Vec<String> = m.by_interval.iter().map(|(a, b)| format!("{a}={b}")).collect();
            let _ = writeln!(s, "  {:<6} {:>3} chorales  moves {:>6}  tritone {:>4} ({})  augmented {:>4} ({})  diminished {:>4} ({})   [{}]", k.code(), n, m.moves, m.tritone, per1000(m.tritone, m.moves), m.aug, per1000(m.aug, m.moves), m.dim, per1000(m.dim, m.moves), nm.join(" "));
        }
        let _ = writeln!(s, "dissonance treatment (attack view, pickup excluded):");
        for (r, m) in &e.treat {
            let cells: Vec<String> = TREATMENTS.iter().filter_map(|t| m.get(t).map(|n| format!("{t}={n}"))).collect();
            let _ = writeln!(s, "  {:<34} {}", r, cells.join(" "));
        }
        let _ = writeln!(s, "hits in duplicate chorales (non-canonical copies): attack {}, beat {}, strict {}", e.dups_hits[0], e.dups_hits[1], e.dups_hits[2]);

        let _ = writeln!(s, "\nTOP 10 chorales by core density (attack view, within phrase, per 1000 within-phrase pair transitions):");
        for (d, n, i) in self.top10() {
            if let Some(p) = self.pieces.get(i) {
                let _ = writeln!(s, "  chor{:03} {:<14} {:>3} hits  {}.{:02} per 1000{}", p.num, p.c.bwv, n, d / 100, d % 100, if p.dup_of.is_some() { "  (duplicate)" } else { "" });
            }
        }
        let _ = writeln!(s, "\nEXAMPLES:");
        for h in self.examples() {
            if let Some(p) = self.pieces.get(h.piece) {
                let _ = writeln!(s, "  {}", describe(p, h));
            }
        }
        s
    }

    fn json(&self) -> String {
        let mut s = String::new();
        let ss = self.seam_stats();
        let e = self.extras();
        let _ = write!(
            s,
            "{{\"version\":\"{}\",\"corpus\":\"craigsapp/bach-370-chorales\",\"commit\":\"{}\",\"license\":\"CC BY-NC-SA 4.0\",\"split_fermatas\":{},\"files\":{},\"parsed\":{},\"failed\":[{}],",
            env!("CARGO_PKG_VERSION"),
            COMMIT.trim(),
            self.o.split,
            self.files,
            self.pieces.len(),
            self.failed.iter().map(|(i, e)| format!("{{\"id\":\"{}\",\"error\":\"{}\"}}", i, esc(&format!("{e:?}")))).collect::<Vec<_>>().join(",")
        );
        let _ = write!(s, "\"seams\":{{\"seams\":{},\"chorales_with_seams\":{},\"fermata_clusters\":{},\"clusters_fewer_than_4_voices\":{},\"clusters_ends_disagree\":{}}},", ss.seams, ss.chorales_with, ss.clusters, ss.partial, ss.disagree);
        let _ = write!(s, "\"keys\":{{{}}},", e.keys.iter().map(|(k, n)| format!("\"{}\":{}", k.code(), n)).collect::<Vec<_>>().join(","));
        let groups: Vec<String> = self.dup_lists.iter().map(|g| format!("[{}]", g.iter().filter_map(|i| self.pieces.get(*i)).map(|p| p.num.to_string()).collect::<Vec<_>>().join(","))).collect();
        let _ = write!(s, "\"duplicates\":{{\"groups\":[{}],\"same_tune_groups\":{},\"same_tune_chorales\":{},\"hits_in_duplicates\":{{\"attack\":{},\"beat\":{},\"strict\":{}}}}},", groups.join(","), self.same_tune_groups, self.same_tune_chorales, e.dups_hits[0], e.dups_hits[1], e.dups_hits[2]);
        let _ = write!(s, "\"tallies\":{{\"attack\":{},\"beat\":{},\"strict\":{{\"segments\":{},\"singletons\":{},\"pair_beats\":{:?},\"transitions\":{:?},\"across\":{:?}}}}},", tally_json(self.ta), tally_json(self.tb), self.ts.segments, self.ts.singletons, self.ts.slots, self.ts.transitions, self.ts.across);
        let _ = write!(s, "\"views\":{{");
        for (vi, v) in View::ALL.iter().enumerate() {
            let rws: Vec<String> = rows(self.kept, self.pieces, *v)
                .iter()
                .map(|(r, row)| {
                    let (all, across) = den(*v, *r, self.ta, self.tb, self.ts);
                    format!(
                        "{{\"rule\":\"{}\",\"basis\":\"{}\",\"all\":{},\"within\":{},\"across\":{},\"pickup\":{},\"per1000_all_x100\":{},\"per1000_within_x100\":{},\"chorales\":{},\"by_pair\":{:?},\"by_voice\":{:?},\"in_duplicates\":{},\"buckets\":{{\"A\":{},\"B\":{},\"C\":{}}}}}",
                        r.code(),
                        basis_name(*r),
                        row.total,
                        row.within,
                        row.across,
                        row.pickup,
                        per1000_x100(row.total, all),
                        per1000_x100(row.within, all.saturating_sub(across)),
                        row.chorales.len(),
                        row.by_pair,
                        row.by_voice,
                        row.in_dups,
                        row.buckets[0],
                        row.buckets[1],
                        row.buckets[2]
                    )
                })
                .collect();
            let _ = write!(s, "{}\"{}\":[{}]", if vi > 0 { "," } else { "" }, v.code(), rws.join(","));
        }
        let _ = write!(s, "}},");
        let _ = write!(s, "\"strict_b_reasons\":{{{}}},", B_REASONS_STRICT.iter().map(|r| format!("\"{}\":{}", r, e.strict_b.get(r).copied().unwrap_or(0))).collect::<Vec<_>>().join(","));
        let _ = write!(s, "\"strict_a_by_pair\":{{{}}},", e.strict_a_pairs.iter().map(|(r, v)| format!("\"{r}\":{v:?}")).collect::<Vec<_>>().join(","));
        let _ = write!(s, "\"strict_a_surface\":{{{}}},", e.strict_surface.iter().map(|(r, (a, b))| format!("\"{r}\":{{\"surface_consecutive\":{a},\"through_notes\":{b}}}")).collect::<Vec<_>>().join(","));
        let _ = write!(s, "\"crossing_by_pair\":{:?},\"unequal_fifths\":{{\"p5_to_d5\":{:?},\"d5_to_p5\":{:?}}},", e.crossing_by_pair, e.unequal_p5_d5, e.unequal_d5_p5);
        let mk: Vec<String> = e
            .melodic_by_key
            .iter()
            .map(|(k, m)| format!("\"{}\":{{\"moves\":{},\"tritone\":{},\"augmented\":{},\"diminished\":{},\"by_interval\":{{{}}}}}", k.code(), m.moves, m.tritone, m.aug, m.dim, m.by_interval.iter().map(|(n, c)| format!("\"{n}\":{c}")).collect::<Vec<_>>().join(",")))
            .collect();
        let _ = write!(s, "\"melodic_by_key\":{{{}}},", mk.join(","));
        let tr: Vec<String> = e.treat.iter().map(|(r, m)| format!("\"{}\":{{{}}}", r, TREATMENTS.iter().filter_map(|t| m.get(t).map(|n| format!("\"{t}\":{n}"))).collect::<Vec<_>>().join(","))).collect();
        let _ = write!(s, "\"dissonance_treatment\":{{{}}},", tr.join(","));
        let top: Vec<String> = self.top10().iter().filter_map(|(d, n, i)| self.pieces.get(*i).map(|p| format!("{{\"chorale\":{},\"bwv\":\"{}\",\"core\":{},\"per1000_x100\":{}}}", p.num, esc(&p.c.bwv), n, d))).collect();
        let _ = write!(s, "\"top10_core_density\":[{}],", top.join(","));
        let ex: Vec<String> = self.examples().iter().filter_map(|h| self.pieces.get(h.piece).map(|p| receipt(p, h))).collect();
        let _ = writeln!(s, "\"examples\":[{}]}}", ex.join(","));
        s
    }
}

fn tally_json(t: &Tally) -> String {
    format!(
        "{{\"transitions\":{:?},\"transitions_across\":{:?},\"on_beat_slices\":{:?},\"off_beat_slices\":{:?},\"melodic_moves\":{:?},\"melodic_moves_across\":{:?},\"leading_tones\":{:?},\"leading_tones_across\":{:?}}}",
        t.transitions, t.transitions_across, t.on_beat_slices, t.off_beat_slices, t.melodic_moves, t.melodic_moves_across, t.leading_tones, t.leading_tones_across
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(across: bool, pickup: bool, upper_pair: bool, prep: (bool, bool)) -> StrictCtx {
        StrictCtx { across, pickup, upper_pair, prep }
    }

    fn iv(steps: i8, semis: i16) -> Option<Interval> {
        Some(Interval { steps, semis })
    }

    #[test]
    fn seams_take_precedence_then_scope_then_breach() {
        // A parallel perfect across a fermata is a seam, not a breach.
        assert_eq!(strict_bucket(Rule::ParallelPerfect, iv(4, 7), &ctx(true, false, false, (false, false))).0, Bucket::C);
        assert_eq!(strict_bucket(Rule::ParallelPerfect, iv(4, 7), &ctx(false, true, false, (false, false))).0, Bucket::C);
        assert_eq!(strict_bucket(Rule::ParallelPerfect, iv(4, 7), &ctx(false, false, false, (false, false))), (Bucket::A, "parallel_perfect"));
        // P4 in an upper pair is a 4-voice artefact; against the bass it is not.
        assert_eq!(strict_bucket(Rule::Dissonance, iv(3, 5), &ctx(false, false, true, (false, false))), (Bucket::B, "upper_pair_p4"));
        assert_eq!(strict_bucket(Rule::Dissonance, iv(3, 5), &ctx(false, false, false, (false, false))), (Bucket::A, "unprepared_dissonance"));
        // Prepared dissonance: tied vs re-struck.
        assert_eq!(strict_bucket(Rule::Dissonance, iv(6, 10), &ctx(false, false, false, (true, true))), (Bucket::B, "tied_suspension"));
        assert_eq!(strict_bucket(Rule::Dissonance, iv(6, 10), &ctx(false, false, false, (true, false))), (Bucket::B, "restruck_preparation"));
        // Leaps: augmented/diminished are breaches, other species-1 limits are scope.
        assert_eq!(strict_bucket(Rule::ForbiddenLeap, iv(1, 3), &ctx(false, false, false, (false, false))).0, Bucket::A);
        assert_eq!(strict_bucket(Rule::ForbiddenLeap, iv(6, 10), &ctx(false, false, false, (false, false))).0, Bucket::B);
        assert_eq!(strict_bucket(Rule::Cadence, None, &ctx(false, false, false, (false, false))).0, Bucket::B);
    }

    #[test]
    fn free_buckets_cover_every_rule() {
        for r in FreeRule::ALL {
            let (b, _) = free_bucket(r, false, false, None);
            let expect_b = matches!(r, FreeRule::StrongDissonancePrepared | FreeRule::WeakDissonance | FreeRule::LeadingToneUnresolved);
            assert_eq!(b == Bucket::B, expect_b, "{}", r.code());
            assert_eq!(free_bucket(r, true, false, None).0, Bucket::C);
        }
    }

    #[test]
    fn beat_fraction_labels() {
        assert_eq!(per1000(1, 3), "333.33");
        assert_eq!(chorale_num("chor007"), 7);
    }
}
