//! Fux prohibitions applied to free four-voice texture (Bach chorales).
//!
//! Input is a note-against-note grid: one slice per time point, the sounding
//! pitch of each voice (0 = soprano, 1 = alto, 2 = tenor, 3 = bass) and
//! whether it was attacked there. Nothing here knows about ticks or files.
//! Integer-only; every lookup is `get()`.

use crate::pitch::{Interval, Letter, Motion, Pitch, Quality};
use alloc::vec::Vec;

pub const VOICES: usize = 4;
pub const PAIRS: [(u8, u8); 6] = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];
pub const PAIR_NAMES: [&str; 6] = ["S-A", "S-T", "S-B", "A-T", "A-B", "T-B"];
pub const VOICE_NAMES: [&str; 4] = ["S", "A", "T", "B"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct GridSlice {
    pub pitch: [Option<Pitch>; VOICES],
    pub attack: [bool; VOICES],
    pub on_beat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FreeRule {
    ParallelFifths,
    ParallelOctaves,
    /// P5 -> d5 or d5 -> P5 in similar motion (both voices move).
    UnequalFifths,
    AntiparallelFifths,
    AntiparallelOctaves,
    DirectFifth,
    DirectOctave,
    VoiceCrossing,
    VoiceOverlap,
    MelodicTritone,
    MelodicAugmented,
    MelodicDiminished,
    LeadingToneUnresolved,
    StrongDissonanceUnprepared,
    StrongDissonancePrepared,
    WeakDissonance,
}

/// What a rule is counted against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    PairTransitions,
    OnBeatPairSlices,
    OffBeatPairSlices,
    MelodicMoves,
    LeadingTones,
}

impl FreeRule {
    pub const ALL: [FreeRule; 16] = [
        FreeRule::ParallelFifths,
        FreeRule::ParallelOctaves,
        FreeRule::UnequalFifths,
        FreeRule::AntiparallelFifths,
        FreeRule::AntiparallelOctaves,
        FreeRule::DirectFifth,
        FreeRule::DirectOctave,
        FreeRule::VoiceCrossing,
        FreeRule::VoiceOverlap,
        FreeRule::MelodicTritone,
        FreeRule::MelodicAugmented,
        FreeRule::MelodicDiminished,
        FreeRule::LeadingToneUnresolved,
        FreeRule::StrongDissonanceUnprepared,
        FreeRule::StrongDissonancePrepared,
        FreeRule::WeakDissonance,
    ];
    pub const fn code(self) -> &'static str {
        match self {
            FreeRule::ParallelFifths => "parallel_fifths",
            FreeRule::ParallelOctaves => "parallel_octaves",
            FreeRule::UnequalFifths => "unequal_fifths",
            FreeRule::AntiparallelFifths => "antiparallel_fifths",
            FreeRule::AntiparallelOctaves => "antiparallel_octaves",
            FreeRule::DirectFifth => "direct_fifth",
            FreeRule::DirectOctave => "direct_octave",
            FreeRule::VoiceCrossing => "voice_crossing",
            FreeRule::VoiceOverlap => "voice_overlap",
            FreeRule::MelodicTritone => "melodic_tritone",
            FreeRule::MelodicAugmented => "melodic_augmented",
            FreeRule::MelodicDiminished => "melodic_diminished",
            FreeRule::LeadingToneUnresolved => "leading_tone_unresolved",
            FreeRule::StrongDissonanceUnprepared => "strong_beat_dissonance_unprepared",
            FreeRule::StrongDissonancePrepared => "strong_beat_dissonance_prepared",
            FreeRule::WeakDissonance => "weak_beat_dissonance",
        }
    }
    pub const fn basis(self) -> Basis {
        match self {
            FreeRule::MelodicTritone | FreeRule::MelodicAugmented | FreeRule::MelodicDiminished => Basis::MelodicMoves,
            FreeRule::LeadingToneUnresolved => Basis::LeadingTones,
            FreeRule::StrongDissonanceUnprepared | FreeRule::StrongDissonancePrepared => Basis::OnBeatPairSlices,
            FreeRule::WeakDissonance => Basis::OffBeatPairSlices,
            _ => Basis::PairTransitions,
        }
    }
    /// Counted in the "core prohibitions" density (dissonance and leading-tone
    /// counts are descriptive, not prohibitions in free texture).
    pub const fn core(self) -> bool {
        matches!(
            self,
            FreeRule::ParallelFifths
                | FreeRule::ParallelOctaves
                | FreeRule::UnequalFifths
                | FreeRule::AntiparallelFifths
                | FreeRule::AntiparallelOctaves
                | FreeRule::DirectFifth
                | FreeRule::DirectOctave
                | FreeRule::VoiceCrossing
                | FreeRule::VoiceOverlap
                | FreeRule::MelodicTritone
                | FreeRule::MelodicAugmented
                | FreeRule::MelodicDiminished
        )
    }
}

/// One rule hit. For melodic and leading-tone rules `upper == lower` = the voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule: FreeRule,
    /// Slice where the violation lands (the second slice of a transition).
    pub slice: u32,
    /// Slice of the "from" state (previous slice / previous note).
    pub from_slice: u32,
    pub upper: u8,
    pub lower: u8,
    /// Upper/lower (or the voice's) pitches before and at the violation.
    pub from: [Option<Pitch>; 2],
    pub to: [Option<Pitch>; 2],
    /// Direct perfects: the upper voice arrives by leap (> a step).
    pub upper_leaps: bool,
}

/// Denominators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Tally {
    /// Consecutive slices where both voices sound and at least one attacks.
    pub transitions: [u32; 6],
    pub on_beat_slices: [u32; 6],
    pub off_beat_slices: [u32; 6],
    /// Melodic moves (pitch changes between consecutive notes, no rest between).
    pub melodic_moves: [u32; VOICES],
    /// Leading tones followed (at the voice's next note) by the tonic in the bass.
    pub leading_tones: [u32; VOICES],
    /// The subset of each count above that spans a phrase seam.
    pub transitions_across: [u32; 6],
    pub melodic_moves_across: [u32; VOICES],
    pub leading_tones_across: [u32; VOICES],
}

impl Tally {
    pub fn add(&mut self, o: &Tally) {
        for (a, b) in self.transitions.iter_mut().zip(o.transitions) {
            *a += b;
        }
        for (a, b) in self.on_beat_slices.iter_mut().zip(o.on_beat_slices) {
            *a += b;
        }
        for (a, b) in self.off_beat_slices.iter_mut().zip(o.off_beat_slices) {
            *a += b;
        }
        for (a, b) in self.melodic_moves.iter_mut().zip(o.melodic_moves) {
            *a += b;
        }
        for (a, b) in self.leading_tones.iter_mut().zip(o.leading_tones) {
            *a += b;
        }
        for (a, b) in self.transitions_across.iter_mut().zip(o.transitions_across) {
            *a += b;
        }
        for (a, b) in self.melodic_moves_across.iter_mut().zip(o.melodic_moves_across) {
            *a += b;
        }
        for (a, b) in self.leading_tones_across.iter_mut().zip(o.leading_tones_across) {
            *a += b;
        }
    }
}

fn u32i(i: usize) -> u32 {
    u32::try_from(i).unwrap_or(u32::MAX)
}

fn is_fifth(v: Interval) -> bool {
    v.quality() == Quality::Perfect && v.simple().steps == 4
}

fn is_dim_fifth(v: Interval) -> bool {
    v.quality() == Quality::Diminished && v.simple().steps == 4
}

fn bump(c: Option<&mut u32>) {
    if let Some(c) = c {
        *c += 1;
    }
}

/// Vertical dissonance in four voices: 2nds, 7ths, augmented/diminished
/// intervals; a perfect 4th only against the lowest sounding voice.
fn dissonant(v: Interval, lower_is_lowest: bool) -> bool {
    let s = v.simple();
    if s.steps == 3 && v.quality() == Quality::Perfect {
        return lower_is_lowest;
    }
    !v.is_consonant()
}

fn lowest(sl: &GridSlice) -> Option<usize> {
    let mut best: Option<(i16, usize)> = None;
    for (k, p) in sl.pitch.iter().enumerate() {
        if let Some(p) = p {
            let s = p.semis();
            let better = match best {
                None => true,
                Some((b, kb)) => s < b || (s == b && k > kb),
            };
            if better {
                best = Some((s, k));
            }
        }
    }
    best.map(|(_, k)| k)
}

/// Run every free-texture rule over one piece's grid.
/// `tonic` = (letter, alter) of the key, for the leading-tone rule.
fn same_class(a: Pitch, b: Pitch) -> bool {
    a.alter == b.alter && (i16::from(b.dia) - i16::from(a.dia)).rem_euclid(7) == 0
}

/// `phrase[i]` is slice i's phrase number (empty = one phrase). Preparation
/// and the start of a crossing are judged within a phrase; transitions and
/// melodic moves that span a seam are still evaluated but counted in the
/// `*_across` tallies so callers can report or exclude them.
pub fn analyse(grid: &[GridSlice], tonic: Option<(Letter, i8)>, phrase: &[u32]) -> (Vec<Finding>, Tally) {
    let mut out = Vec::new();
    let mut t = Tally::default();
    let get = |i: usize| grid.get(i);
    let ph = |i: usize| phrase.get(i).copied().unwrap_or(0);

    // Vertical and pairwise-motion rules.
    for (i, cur) in grid.iter().enumerate() {
        let low = lowest(cur);
        for (pi, (u, l)) in PAIRS.iter().enumerate() {
            let (uu, ll) = (usize::from(*u), usize::from(*l));
            let (Some(hu), Some(hl)) = (cur.pitch.get(uu).copied().flatten(), cur.pitch.get(ll).copied().flatten()) else { continue };
            let v = Interval::between(hl, hu);
            let va = v.abs();
            let prev = i.checked_sub(1).and_then(get);
            let same_phrase = i.checked_sub(1).is_some_and(|j| ph(j) == ph(i));
            let pu = prev.and_then(|p| p.pitch.get(uu).copied().flatten());
            let pl = prev.and_then(|p| p.pitch.get(ll).copied().flatten());
            let mk = |rule, leaps| Finding {
                rule,
                slice: u32i(i),
                from_slice: u32i(i.saturating_sub(1)),
                upper: *u,
                lower: *l,
                from: [pu, pl],
                to: [Some(hu), Some(hl)],
                upper_leaps: leaps,
            };
            // Vertical dissonance, split by metric position.
            let diss = dissonant(va, low == Some(ll));
            if cur.on_beat {
                if let Some(c) = t.on_beat_slices.get_mut(pi) {
                    *c += 1;
                }
                if diss {
                    let prepared = same_phrase && (pu == Some(hu) || pl == Some(hl));
                    out.push(mk(if prepared { FreeRule::StrongDissonancePrepared } else { FreeRule::StrongDissonanceUnprepared }, false));
                }
            } else {
                if let Some(c) = t.off_beat_slices.get_mut(pi) {
                    *c += 1;
                }
                if diss {
                    out.push(mk(FreeRule::WeakDissonance, false));
                }
            }
            // Crossing: count the slice where it begins.
            let crossed = v.semis < 0;
            let was_crossed = same_phrase && matches!((pu, pl), (Some(a), Some(b)) if a.semis() < b.semis());
            if crossed && !was_crossed {
                out.push(mk(FreeRule::VoiceCrossing, false));
            }
            let (Some(pu), Some(pl)) = (pu, pl) else { continue };
            let au = cur.attack.get(uu).copied().unwrap_or(false);
            let al = cur.attack.get(ll).copied().unwrap_or(false);
            if !(au || al) {
                continue;
            }
            bump(t.transitions.get_mut(pi));
            if !same_phrase {
                bump(t.transitions_across.get_mut(pi));
            }
            let mu = pu != hu;
            let ml = pl != hl;
            if (mu && hu.semis() < pl.semis()) || (ml && hl.semis() > pu.semis()) {
                out.push(mk(FreeRule::VoiceOverlap, false));
            }
            if !(mu && ml) {
                continue;
            }
            // Both voices only jump by octaves: same pitch classes, same
            // sonority re-voiced; not consecutive perfects in Fux's sense.
            if same_class(pu, hu) && same_class(pl, hl) {
                continue;
            }
            let v0 = Interval::between(pl, pu).abs();
            let motion = Motion::of(pl, hl, pu, hu);
            let similar = matches!(motion, Motion::Similar | Motion::Parallel);
            let contrary = motion == Motion::Contrary;
            let leaps = (i16::from(hu.dia) - i16::from(pu.dia)).abs() >= 2;
            if is_fifth(va) && is_fifth(v0) {
                if similar {
                    out.push(mk(FreeRule::ParallelFifths, leaps));
                } else if contrary {
                    out.push(mk(FreeRule::AntiparallelFifths, leaps));
                }
            } else if similar && ((is_fifth(v0) && is_dim_fifth(va)) || (is_dim_fifth(v0) && is_fifth(va))) {
                out.push(mk(FreeRule::UnequalFifths, leaps));
            } else if va.is_octave_class() && v0.is_octave_class() {
                if similar {
                    out.push(mk(FreeRule::ParallelOctaves, leaps));
                } else if contrary {
                    out.push(mk(FreeRule::AntiparallelOctaves, leaps));
                }
            } else if similar && is_fifth(va) {
                out.push(mk(FreeRule::DirectFifth, leaps));
            } else if similar && va.is_octave_class() {
                out.push(mk(FreeRule::DirectOctave, leaps));
            }
        }
    }

    // Melodic rules and the leading tone, per voice.
    let lt = tonic.map(|(l, a)| {
        let letter = Letter::from_index(l.index() - 1);
        let tonic_pc = (l.natural_semis() + i16::from(a)).rem_euclid(12);
        (letter, (tonic_pc - 1).rem_euclid(12), l, tonic_pc)
    });
    for v in 0..VOICES {
        let mut last: Option<(usize, Pitch)> = None;
        for (i, sl) in grid.iter().enumerate() {
            let p = sl.pitch.get(v).copied().flatten();
            let Some(p) = p else {
                last = None;
                continue;
            };
            if !sl.attack.get(v).copied().unwrap_or(false) {
                continue;
            }
            if let Some((j, q)) = last {
                let vv = u8::try_from(v).unwrap_or(0);
                let f = |rule| Finding {
                    rule,
                    slice: u32i(i),
                    from_slice: u32i(j),
                    upper: vv,
                    lower: vv,
                    from: [Some(q), None],
                    to: [Some(p), None],
                    upper_leaps: false,
                };
                let across = ph(j) != ph(i);
                if q != p {
                    bump(t.melodic_moves.get_mut(v));
                    if across {
                        bump(t.melodic_moves_across.get_mut(v));
                    }
                    let m = Interval::between(q, p).abs();
                    let s = m.simple().steps;
                    let qual = m.quality();
                    if m.steps < 7 && ((s == 3 && qual == Quality::Augmented) || (s == 4 && qual == Quality::Diminished)) {
                        out.push(f(FreeRule::MelodicTritone));
                    } else if qual == Quality::Augmented {
                        out.push(f(FreeRule::MelodicAugmented));
                    } else if qual == Quality::Diminished {
                        out.push(f(FreeRule::MelodicDiminished));
                    }
                }
                // Leading tone at q (slice j) resolved at p (slice i)?
                if let Some((lt_letter, lt_pc, t_letter, t_pc)) = lt {
                    let bass_tonic = sl.pitch.get(3).copied().flatten().is_some_and(|b| b.pc() == t_pc);
                    if v != 3 && q != p && q.letter() == lt_letter && q.pc() == lt_pc && bass_tonic {
                        bump(t.leading_tones.get_mut(v));
                        if across {
                            bump(t.leading_tones_across.get_mut(v));
                        }
                        let resolved = p.letter() == t_letter && p.pc() == t_pc && p.semis() - q.semis() == 1;
                        if !resolved {
                            out.push(f(FreeRule::LeadingToneUnresolved));
                        }
                    }
                }
            }
            last = Some((i, p));
        }
    }
    (out, t)
}
