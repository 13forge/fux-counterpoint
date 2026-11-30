//! The hard rules. Breaking any of them is a refusal, never a score.

use crate::pitch::Interval;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rule {
    /// Input shape is wrong (voices of different length, empty, etc.).
    Shape,
    /// Species or voice count outside scope (species 1, 2 and 4, two voices).
    Unsupported,
    /// The compiler has no answer yet / found none.
    NotImplemented,
    StartNotPerfect,
    EndNotOctave,
    Dissonance,
    ParallelPerfect,
    DirectPerfect,
    MidUnison,
    VoiceCrossing,
    VoiceOverlap,
    MelodicTritone,
    ForbiddenLeap,
    OutOfMode,
    TooFarApart,
    Cadence,
    /// Species 2: an upbeat dissonance that is not a stepwise passing tone.
    BadPassing,
    /// Species 2: the same note twice in a row. Species 4: the same note
    /// twice inside one bar.
    RepeatedNote,
    /// Species 4: a tied dissonance that does not resolve down by step.
    BadSuspension,
}

impl Rule {
    pub const ALL_HARD: [Rule; 16] = [
        Rule::StartNotPerfect,
        Rule::EndNotOctave,
        Rule::Dissonance,
        Rule::ParallelPerfect,
        Rule::DirectPerfect,
        Rule::MidUnison,
        Rule::VoiceCrossing,
        Rule::VoiceOverlap,
        Rule::MelodicTritone,
        Rule::ForbiddenLeap,
        Rule::OutOfMode,
        Rule::TooFarApart,
        Rule::Cadence,
        Rule::BadPassing,
        Rule::RepeatedNote,
        Rule::BadSuspension,
    ];
    /// Stable machine code (used in JSON and by the demo DSL).
    pub const fn code(self) -> &'static str {
        match self {
            Rule::Shape => "shape",
            Rule::Unsupported => "unsupported",
            Rule::NotImplemented => "not_implemented",
            Rule::StartNotPerfect => "start_not_perfect",
            Rule::EndNotOctave => "end_not_octave",
            Rule::Dissonance => "dissonance",
            Rule::ParallelPerfect => "parallel_perfect",
            Rule::DirectPerfect => "direct_perfect",
            Rule::MidUnison => "mid_unison",
            Rule::VoiceCrossing => "voice_crossing",
            Rule::VoiceOverlap => "voice_overlap",
            Rule::MelodicTritone => "melodic_tritone",
            Rule::ForbiddenLeap => "forbidden_leap",
            Rule::OutOfMode => "out_of_mode",
            Rule::TooFarApart => "too_far_apart",
            Rule::Cadence => "cadence",
            Rule::BadPassing => "bad_passing",
            Rule::RepeatedNote => "repeated_note",
            Rule::BadSuspension => "bad_suspension",
        }
    }
    /// Plain-language label, shown first in any UI.
    pub const fn plain(self) -> &'static str {
        match self {
            Rule::Shape => "The two lines are not the same length",
            Rule::Unsupported => "Only first, second and fourth species, two voices, for now",
            Rule::NotImplemented => "No answer from the compiler yet",
            Rule::StartNotPerfect => "Must start on a unison, fifth or octave (no fifth below the cantus)",
            Rule::EndNotOctave => "Must end on a unison or octave",
            Rule::Dissonance => "Every note must sound consonant against the cantus",
            Rule::ParallelPerfect => "Two fifths or two octaves in a row",
            Rule::DirectPerfect => "Both voices move the same way into a fifth or octave",
            Rule::MidUnison => "A unison mid-line only on a weak beat",
            Rule::VoiceCrossing => "The voices cross",
            Rule::VoiceOverlap => "A voice jumps past where the other just was",
            Rule::MelodicTritone => "A melodic tritone leap",
            Rule::ForbiddenLeap => "A leap Fux forbids (7th, major 6th, falling 6th, augmented, over an octave)",
            Rule::OutOfMode => "A note outside the mode and its allowed sharps/flat",
            Rule::TooFarApart => "Voices more than two octaves apart",
            Rule::BadPassing => "A dissonant half note must be a passing note: stepwise in and out, same direction",
            Rule::RepeatedNote => "The same note twice in a row (fourth species: except as a tie over the barline)",
            Rule::BadSuspension => "A tied dissonance must step down to a consonance, not to a unison or (below the cantus) an octave",
            Rule::Cadence => "Cadence must be major 6th to octave or minor 3rd to unison, by contrary step",
        }
    }
}

/// A refusal: which rule, at which bar (0-based), between which voices
/// (0 = upper, 1 = lower), the interval found if relevant, and a detail.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Refusal {
    pub rule: Rule,
    pub at: u16,
    pub voices: [u8; 2],
    pub found: Option<Interval>,
    pub detail: &'static str,
}

impl Refusal {
    pub const fn new(rule: Rule, at: u16, found: Option<Interval>, detail: &'static str) -> Self {
        Refusal { rule, at, voices: [0, 1], found, detail }
    }
}
