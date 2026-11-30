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

// ---- Species 4 ----

fn ex4(cf: &str, part: CfPart, mode: Mode) -> Exercise {
    let mut e = ex(cf, part, mode);
    e.species = Species::Fourth;
    e
}

/// Fux fig. 73 (I/sp4/gap_073): a tie is the same pitch on an upbeat and the next downbeat.
const FIG73: &str = "a4 a4 d5 d5 c5 c5 b-4 b-4 g4 a4 c5 c5 f5 f5 e5 e5 d5 d5 c#5 d5";

#[test]
fn species4_fux_figs_73_and_74_are_accepted() {
    let e = ex4(D_CF, CfPart::Lower, Mode::Dorian);
    assert!(check(&e, &v(FIG73)).is_ok(), "{:?}", check(&e, &v(FIG73)));
    let e = ex4(D_CF, CfPart::Upper, Mode::Dorian);
    let fig74 = "d3 d3 d4 d4 c4 c4 b3 b3 e4 e4 d4 d4 f4 f4 e4 e4 d4 d4 c#4 d4";
    assert!(check(&e, &v(fig74)).is_ok(), "{:?}", check(&e, &v(fig74)));
}

#[test]
fn species4_untied_dissonance_refuses() {
    let e = ex4(D_CF, CfPart::Lower, Mode::Dorian);
    // Bar 3 downbeat: d5 over e4 (m7) is reached from c5, so it is not tied.
    let r = rules(check(&e, &v("a4 a4 c5 d5 c5 c5 b-4 b-4 g4 a4 c5 c5 f5 f5 e5 e5 d5 d5 c#5 d5")));
    assert!(r.contains(&Rule::Dissonance), "{r:?}");
}

#[test]
fn species4_suspension_must_step_down() {
    let e = ex4(D_CF, CfPart::Lower, Mode::Dorian);
    // Bar 3: d5 tied over e4 (m7) leaps down to b4 instead of stepping to c5.
    let r = rules(check(&e, &v("a4 a4 d5 d5 b4 b4 b-4 b-4 g4 a4 c5 c5 f5 f5 e5 e5 d5 d5 c#5 d5")));
    assert!(r.contains(&Rule::BadSuspension), "{r:?}");
    // Fig. 73 as written has five suspensions and none of them trips.
    assert!(!rules(check(&e, &v(FIG73))).contains(&Rule::BadSuspension));
}

#[test]
fn species4_octaves_through_a_ninth_refuse() {
    let e = ex4("c4 e4 d4 c4 d4 c4", CfPart::Lower, Mode::Ionian);
    // Upbeats e5/e4, d5/d4, c5/c4 are octaves; the ties between them are ninths.
    let r = check(&e, &v("g4 g4 e5 e5 d5 d5 c5 c5 b4 c5")).expect_err("8-9-8");
    let at: Vec<u16> = r.iter().filter(|x| x.rule == Rule::ParallelPerfect).map(|x| x.at).collect();
    assert_eq!(at, [2, 3], "{r:?}");
}

#[test]
fn species4_repeat_inside_a_bar_refuses() {
    let e = ex4(D_CF, CfPart::Lower, Mode::Dorian);
    // Bar 2: a4 on the downbeat and again on the upbeat.
    let r = rules(check(&e, &v("a4 a4 a4 d5 c5 c5 b-4 b-4 g4 a4 c5 c5 f5 f5 e5 e5 d5 d5 c#5 d5")));
    assert!(r.contains(&Rule::RepeatedNote), "{r:?}");
}

/// Counts for the Dorian cantus with the counterpoint above: (unbroken lines,
/// unbroken lines with no fifths on successive upbeats), optionally inside a range.
fn ligature_counts(range: Option<(Pitch, Pitch)>) -> (u64, u64) {
    let cf = v(D_CF);
    let spec = CompileSpec { species: Species::Fourth, mode: Mode::Dorian, cf_part: CfPart::Lower, lead_rest: true, weights: Weights::DEFAULT };
    let lat = lattice(&cf, &spec).expect("lattice");
    let last = 2 * cf.len() - 2;
    let fifth = |s: usize, q: Pitch| {
        let i = Interval::between(cf.get(s / 2).expect("cf"), q);
        i.is_perfect_consonance() && !i.is_octave_class()
    };
    let unbroken = |s: usize, q1: Option<Pitch>, cur: Pitch| {
        let tied = s % 2 == 1 || s == last || q1 == Some(cur);
        tied && range.map_or(true, |(lo, hi)| lo.semis() <= cur.semis() && cur.semis() <= hi.semis())
    };
    (
        lat.count_lines_where(|s, _, q1, cur| unbroken(s, q1, cur)),
        lat.count_lines_where(|s, q2, q1, cur| unbroken(s, q1, cur) && !(s % 2 == 1 && fifth(s, cur) && q2.is_some_and(|q| fifth(s - 2, q)))),
    )
}

#[test]
fn species4_unbroken_lines_on_the_dorian_cantus() {
    // Inside D4-F5 every unbroken line puts fifths on successive upbeats
    // (the 5-6-5 chain): there are 3 such lines and none without the chain.
    assert_eq!(ligature_counts(Some((p("d4"), p("f5")))), (3, 0));
    // With the full two-octave range the chain is no longer forced.
    assert_eq!(ligature_counts(None), (512, 158));
    // One of the 3 is the unbroken line both study reports arrive at.
    let e = ex4(D_CF, CfPart::Lower, Mode::Dorian);
    let chain = v("a4 a4 d5 d5 c5 c5 b4 b4 d5 d5 c5 c5 f5 f5 e5 e5 d5 d5 c#5 d5");
    assert!(check(&e, &chain).is_ok(), "{:?}", check(&e, &chain));
}

#[test]
fn species4_compile_passes_its_own_checker() {
    for part in [CfPart::Lower, CfPart::Upper] {
        let spec = CompileSpec { species: Species::Fourth, mode: Mode::Dorian, cf_part: part, lead_rest: true, weights: Weights::DEFAULT };
        let a = compile(&v(D_CF), &spec).expect("compiles");
        assert_eq!(a, compile(&v(D_CF), &spec).expect("compiles"));
        assert!(check(&ex4(D_CF, part, Mode::Dorian), &a).is_ok(), "{part:?} {:?}", check(&ex4(D_CF, part, Mode::Dorian), &a));
    }
}

#[test]
fn species2_weak_beat_unison_is_allowed_but_not_on_the_downbeat() {
    let mut e = ex("c4 d4 e4 d4 c4", CfPart::Lower, Mode::Ionian);
    e.species = Species::Second;
    e.lead_rest = false;
    // Bar 2 upbeat: d4 against d4.
    let r = rules(check(&e, &v("c5 a4 f4 d4 g4 c5 a4 b4 c5")));
    assert!(!r.contains(&Rule::MidUnison), "{r:?}");
    // Bar 2 downbeat: d4 against d4.
    let r = rules(check(&e, &v("c5 a4 d4 f4 g4 c5 a4 b4 c5")));
    assert!(r.contains(&Rule::MidUnison), "{r:?}");
}

#[test]
fn species2_downbeat_perfects_need_a_leap_over_a_third_between() {
    let mut e = ex("c4 d4 c4 d4 c4", CfPart::Lower, Mode::Ionian);
    e.species = Species::Second;
    // Downbeats d5/d4 and c5/c4 are octaves. A third in between (d5 b4 c5) does not save them.
    let r = rules(check(&e, &v("g4 d5 b4 c5 e5 f5 a4 c5")));
    assert!(r.contains(&Rule::ParallelPerfect), "{r:?}");
    // A fourth in between (d5 a4 c5) does: Fux figs 36, 40, 42.
    let r = rules(check(&e, &v("g4 d5 a4 c5 e5 f5 a4 c5")));
    assert!(!r.contains(&Rule::ParallelPerfect), "{r:?}");
}
