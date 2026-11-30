extern crate std;
use crate::*;
use alloc::vec::Vec;

/// "c#4", "B-3", "f5": letter, optional # or -, octave.
fn p(s: &str) -> Pitch {
    let b = s.as_bytes();
    let letter = match b.first().map(|c| c.to_ascii_lowercase()) {
        Some(b'c') => Letter::C,
        Some(b'd') => Letter::D,
        Some(b'e') => Letter::E,
        Some(b'f') => Letter::F,
        Some(b'g') => Letter::G,
        Some(b'a') => Letter::A,
        _ => Letter::B,
    };
    let (alter, rest) = match b.get(1) {
        Some(b'#') => (1, s.get(2..)),
        Some(b'-') => (-1, s.get(2..)),
        _ => (0, s.get(1..)),
    };
    let oct: i8 = rest.and_then(|r| r.parse().ok()).expect("octave");
    Pitch::new(letter, oct, alter).expect("pitch")
}

fn v(s: &str) -> Voice {
    Voice::new(s.split_whitespace().map(p).collect())
}

fn ex(cf: &str, part: CfPart, mode: Mode) -> Exercise {
    Exercise {
        id: "t".into(),
        figure: "t".into(),
        species: Species::First,
        mode,
        cf_part: part,
        lead_rest: true,
        cf: v(cf),
        solution: None,
    }
}

fn rules(r: Result<Proof, Vec<Refusal>>) -> Vec<Rule> {
    match r {
        Ok(_) => Vec::new(),
        Err(e) => e.into_iter().map(|x| x.rule).collect(),
    }
}

const D_CF: &str = "d4 f4 e4 d4 g4 f4 a4 g4 f4 e4 d4";

#[test]
fn intervals_are_spelled() {
    assert_eq!(Interval::between(p("f4"), p("b4")).quality(), Quality::Augmented);
    assert_eq!(Interval::between(p("b4"), p("f5")).quality(), Quality::Diminished);
    assert!(Interval::between(p("d4"), p("a5")).is_perfect_consonance()); // P12
    assert!(!Interval::between(p("d4"), p("g4")).is_consonant()); // P4
    assert!(Interval::between(p("e4"), p("c#5")).is_consonant()); // M6
    assert_eq!(p("c4").midi(), Some(60));
}

#[test]
fn fux_fig5_is_accepted() {
    // I/sp1/gap_005.krn: CF lower, Fux's counterpoint above.
    let e = ex(D_CF, CfPart::Lower, Mode::Dorian);
    let cp = v("a4 a4 g4 a4 b4 c5 c5 b4 d5 c#5 d5");
    let proof = check(&e, &cp).expect("Fux fig. 5 must pass");
    assert_eq!(proof.bars, 11);
}

#[test]
fn parallel_fifths_refuse() {
    let e = ex("d4 e4 f4 e4 d4", CfPart::Lower, Mode::Dorian);
    let r = rules(check(&e, &v("a4 b4 a4 c#5 d5")));
    assert!(r.contains(&Rule::ParallelPerfect), "{r:?}");
}

#[test]
fn parallel_octaves_refuse() {
    let e = ex("d4 e4 f4 e4 d4", CfPart::Lower, Mode::Dorian);
    let r = rules(check(&e, &v("d5 e5 a4 c#5 d5")));
    assert!(r.contains(&Rule::ParallelPerfect), "{r:?}");
}

#[test]
fn direct_fifth_refuses_but_contrary_is_fine() {
    let e = ex("d4 f4 g4 e4 d4", CfPart::Lower, Mode::Dorian);
    // f4/a4 (M3) -> g4/d5 (P5), both rise: direct fifth.
    let r = rules(check(&e, &v("d5 a4 d5 c#5 d5")));
    assert!(r.contains(&Rule::DirectPerfect), "{r:?}");
    // f4/d5 (M6) -> g4/d5 is oblique, not direct.
    let r = rules(check(&e, &v("d5 d5 d5 c#5 d5")));
    assert!(!r.contains(&Rule::DirectPerfect), "{r:?}");
}

#[test]
fn melodic_tritone_refuses() {
    let e = ex("d4 c4 d4 f4 e4 d4", CfPart::Lower, Mode::Dorian);
    // f4 -> b4 in the counterpoint.
    let r = rules(check(&e, &v("d5 e4 f4 b4 c#5 d5")));
    assert!(r.contains(&Rule::MelodicTritone), "{r:?}");
}

#[test]
fn dissonance_refuses() {
    let e = ex("d4 e4 d4", CfPart::Lower, Mode::Dorian);
    let r = rules(check(&e, &v("a4 a4 d5"))); // e4/a4 = P4
    assert!(r.contains(&Rule::Dissonance), "{r:?}");
}

#[test]
fn cadence_needs_m6_to_octave() {
    let e = ex("d4 f4 e4 d4", CfPart::Lower, Mode::Dorian);
    // penultimate e4/c5 is a minor 6th: no leading tone.
    let r = rules(check(&e, &v("a4 a4 c5 d5")));
    assert!(r.contains(&Rule::Cadence), "{r:?}");
    let r = rules(check(&e, &v("a4 a4 c#5 d5")));
    assert!(!r.contains(&Rule::Cadence), "{r:?}");
}

#[test]
fn no_fifth_below_at_start() {
    let e = ex("d4 e4 d4", CfPart::Upper, Mode::Dorian);
    let r = rules(check(&e, &v("g3 c#4 d4")));
    assert!(r.contains(&Rule::StartNotPerfect), "{r:?}");
}

#[test]
fn compile_is_deterministic_and_passes_its_own_checker() {
    for part in [CfPart::Lower, CfPart::Upper] {
        let spec = CompileSpec { species: Species::First, mode: Mode::Dorian, cf_part: part, lead_rest: true, weights: Weights::DEFAULT };
        let a = compile(&v(D_CF), &spec).expect("compiles");
        let b = compile(&v(D_CF), &spec).expect("compiles");
        assert_eq!(a, b);
        let e = ex(D_CF, part, Mode::Dorian);
        assert!(check(&e, &a).is_ok(), "{:?}", check(&e, &a));
    }
}

#[test]
fn other_species_refuse_not_score() {
    let mut e = ex(D_CF, CfPart::Lower, Mode::Dorian);
    e.species = Species::Third;
    assert_eq!(rules(check(&e, &v(D_CF))), [Rule::Unsupported]);
}

const C_CF: &str = "c4 e4 f4 g4 e4 a4 g4 e4 f4 e4 d4 c4";
const C_FUX2: &str = "g4 c5 b4 a4 d5 b4 a4 g4 b4 c5 d5 e5 d5 c5 b4 a4 b4 c5 g4 a4 b4 c5";

#[test]
fn species2_fux_fig44_is_accepted() {
    let mut e = ex(C_CF, CfPart::Lower, Mode::Ionian);
    e.species = Species::Second;
    assert!(check(&e, &v(C_FUX2)).is_ok(), "{:?}", check(&e, &v(C_FUX2)));
}

#[test]
fn species2_downbeat_dissonance_refuses() {
    let mut e = ex(C_CF, CfPart::Lower, Mode::Ionian);
    e.species = Species::Second;
    // bar 2 downbeat: d5 over e4 is a minor seventh.
    let r = rules(check(&e, &v("g4 d5 b4 a4 d5 b4 a4 g4 b4 c5 d5 e5 d5 c5 b4 a4 b4 c5 g4 a4 b4 c5")));
    assert!(r.contains(&Rule::Dissonance), "{r:?}");
}

#[test]
fn species2_upbeat_dissonance_must_pass_by_step() {
    let mut e = ex(C_CF, CfPart::Lower, Mode::Ionian);
    e.species = Species::Second;
    // a4 over g4 is a dissonant upbeat; it is left by a leap (a4 -> c5), not a step.
    let r = rules(check(&e, &v("g4 c5 b4 a4 d5 b4 a4 c5 b4 c5 d5 e5 d5 c5 b4 a4 b4 c5 g4 a4 b4 c5")));
    assert!(r.contains(&Rule::BadPassing), "{r:?}");
}

#[test]
fn species2_parallel_downbeat_octaves_refuse() {
    let mut e = ex("c4 d4 c4 d4 c4", CfPart::Lower, Mode::Ionian);
    e.species = Species::Second;
    // downbeats c5 (P8 over c4) then d5 (P8 over d4): octaves on successive downbeats.
    let r = rules(check(&e, &v("g4 d5 f5 c5 e5 f5 a4 c5")));
    assert!(r.contains(&Rule::ParallelPerfect), "{r:?}");
}

#[test]
fn species2_compile_passes_its_own_checker() {
    for part in [CfPart::Lower, CfPart::Upper] {
        for lead_rest in [true, false] {
            let spec = CompileSpec { species: Species::Second, mode: Mode::Ionian, cf_part: part, lead_rest, weights: Weights::DEFAULT };
            let a = compile(&v(C_CF), &spec).expect("compiles");
            assert_eq!(a, compile(&v(C_CF), &spec).expect("compiles"));
            let mut e = ex(C_CF, part, Mode::Ionian);
            e.species = Species::Second;
            e.lead_rest = lead_rest;
            assert!(check(&e, &a).is_ok(), "{:?} {:?}", part, check(&e, &a));
        }
    }
}

fn sl(s: [&str; 4]) -> free::GridSlice {
    free::GridSlice { pitch: s.map(|x| Some(p(x))), attack: [true; 4], on_beat: true }
}

fn rules_of(grid: &[free::GridSlice]) -> Vec<(free::FreeRule, u8, u8)> {
    free::analyse(grid, None, &[]).0.iter().map(|f| (f.rule, f.upper, f.lower)).collect()
}

#[test]
fn free_parallel_and_antiparallel_fifths() {
    use free::FreeRule::*;
    // T-B: G3/C3 -> A3/D3 is parallel fifths; S-A / S-T etc. are sixths/thirds.
    let g = [sl(["e5", "c5", "g3", "c3"]), sl(["f5", "d5", "a3", "d3"])];
    let r = rules_of(&g);
    assert!(r.contains(&(ParallelFifths, 2, 3)), "{r:?}");
    // Contrary fifths: T up a fourth, B down a fifth, P5 -> P12.
    let g = [sl(["e5", "c5", "g3", "c3"]), sl(["e5", "c5", "c4", "f2"])];
    let r = rules_of(&g);
    assert!(r.contains(&(AntiparallelFifths, 2, 3)), "{r:?}");
    assert!(!r.iter().any(|x| x.0 == ParallelFifths));
}

#[test]
fn free_octave_redistribution_is_not_parallel() {
    // Both voices leap an octave: same pitch classes, not consecutive fifths.
    let g = [sl(["e5", "c5", "g3", "c3"]), sl(["e5", "c5", "g4", "c4"])];
    let r = rules_of(&g);
    assert!(!r.iter().any(|x| matches!(x.0, free::FreeRule::ParallelFifths | free::FreeRule::DirectFifth)), "{r:?}");
}

#[test]
fn free_unequal_fifths_are_not_parallel_fifths() {
    use free::FreeRule::*;
    // A-B: G4/C4 (P5) -> F4/B3 (d5), similar motion, both moving.
    let g = [sl(["e5", "g4", "e4", "c4"]), sl(["d5", "f4", "d4", "b3"])];
    let r = rules_of(&g);
    assert!(r.contains(&(UnequalFifths, 1, 3)), "{r:?}");
    assert!(!r.iter().any(|x| x.0 == ParallelFifths), "{r:?}");
}

#[test]
fn free_seam_counts_transitions_across_and_resets_preparation() {
    // Same chord re-struck across a seam: transitions counted as across.
    let g = [sl(["e5", "c5", "g3", "c3"]), sl(["f5", "d5", "a3", "d3"])];
    let (f, t) = free::analyse(&g, None, &[0, 1]);
    assert_eq!(t.transitions_across, t.transitions);
    assert!(f.iter().any(|x| x.rule == free::FreeRule::ParallelFifths));
    let (_, t0) = free::analyse(&g, None, &[]);
    assert_eq!(t0.transitions_across, [0; 6]);
}

#[test]
fn enharmonic_pair_is_told_apart() {
    // Same sounding pitch (MIDI 68), different spelling, different interval.
    let (f, a_flat, g_sharp) = (p("f4"), p("a-4"), p("g#4"));
    assert_eq!(a_flat.midi(), g_sharp.midi());
    assert_ne!(a_flat, g_sharp);
    let m3 = Interval::between(f, a_flat);
    let a2 = Interval::between(f, g_sharp);
    assert_eq!((m3.steps, m3.semis, m3.quality()), (2, 3, Quality::Minor));
    assert_eq!((a2.steps, a2.semis, a2.quality()), (1, 3, Quality::Augmented));
    assert!(m3.is_consonant());
    assert!(!a2.is_consonant());
    // The checker refuses the augmented second as a vertical dissonance.
    let e = ex("d4 f4 e4 d4", CfPart::Lower, Mode::Dorian);
    let r = rules(check(&e, &v("a4 g#4 c#5 d5")));
    assert!(r.contains(&Rule::Dissonance), "{r:?}");
}

#[test]
fn direct_perfect_from_another_perfect_refuses() {
    let e = ex("d4 c4 d4 f4 e4 d4", CfPart::Lower, Mode::Dorian);
    // d4/d5 (P8) -> c4/g4 (P5), both fall; c4/g4 (P5) -> d4/d5 (P8), both rise.
    let r = check(&e, &v("d5 g4 d5 a4 c#5 d5")).expect_err("direct perfects");
    let at: Vec<u16> = r.iter().filter(|x| x.rule == Rule::DirectPerfect).map(|x| x.at).collect();
    assert_eq!(at, [1, 2], "{r:?}");
    // d4/d5 (P8) -> e4/b4 (P5) in contrary motion stays legal.
    let e = ex("d4 e4 d4 f4 e4 d4", CfPart::Lower, Mode::Dorian);
    let r = rules(check(&e, &v("d5 b4 d5 a4 c#5 d5")));
    assert!(!r.contains(&Rule::DirectPerfect), "{r:?}");
}

#[test]
fn ficta_belongs_to_its_mode() {
    let g_sharp = p("g#4");
    assert!(Mode::Aeolian.allows(g_sharp));
    for m in [Mode::Dorian, Mode::Phrygian, Mode::Lydian, Mode::Mixolydian, Mode::Ionian] {
        assert!(!m.allows(g_sharp), "{m:?}");
    }
    assert!(Mode::Dorian.allows(p("c#5")) && !Mode::Mixolydian.allows(p("c#5")));
    assert!(Mode::Mixolydian.allows(p("f#4")) && Mode::Aeolian.allows(p("f#4")) && !Mode::Dorian.allows(p("f#4")));
    assert!(Mode::Dorian.allows(p("b-4")) && Mode::Lydian.allows(p("b-4")) && !Mode::Phrygian.allows(p("b-4")));
    assert!(!Mode::Dorian.allows(p("a-4")));
    // Fig. 5 with a G-sharp in bar 3 used to pass; it is outside the Dorian set.
    let e = ex(D_CF, CfPart::Lower, Mode::Dorian);
    let r = rules(check(&e, &v("a4 a4 g#4 a4 b4 c5 c5 b4 d5 c#5 d5")));
    assert!(r.contains(&Rule::OutOfMode), "{r:?}");
}

#[test]
fn species2_repeated_note_refuses() {
    let mut e = ex(C_CF, CfPart::Lower, Mode::Ionian);
    e.species = Species::Second;
    let r = check(&e, &v("g4 c5 c5 c5 d5 b4 a4 g4 b4 c5 d5 e5 d5 c5 b4 a4 b4 c5 g4 a4 b4 c5")).expect_err("repeats");
    assert_eq!(r.iter().filter(|x| x.rule == Rule::RepeatedNote).count(), 2, "{r:?}");
    // Species 1 may still repeat a note (Fux fig. 5 opens a4 a4).
    let e = ex(D_CF, CfPart::Lower, Mode::Dorian);
    assert!(check(&e, &v("a4 a4 g4 a4 b4 c5 c5 b4 d5 c#5 d5")).is_ok());
}

#[test]
fn whole_gamut_is_the_union_of_the_modes() {
    let modes = [Mode::Dorian, Mode::Phrygian, Mode::Lydian, Mode::Mixolydian, Mode::Aeolian, Mode::Ionian];
    for s in ["c4", "b-4", "f#4", "c#5", "g#4", "a-4", "d#4", "e-4", "a#4"] {
        assert_eq!(Mode::any_allows(p(s)), modes.iter().any(|m| m.allows(p(s))), "{s}");
    }
}
