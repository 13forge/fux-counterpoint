# Corrections to the two study drafts

The two drafts are not in this repository:

- **Draft A:** "Counterpoint History and Rust Formalization" (crate `gradus_rs`).
- **Draft B:** "Fuxian Counterpoint and Rust Formalization" (crate `fux_baroque_cp`).

Each correction below gives the passage, what is wrong and the replacement
text. Everything marked "run" was executed on rustc 1.97.0 from the Rust source
printed in the drafts, or with `fux-harness prove` at release 0.2.1.

## 1. The Rust is no longer unexecuted (both drafts)

**Passage:** the toolchain notice at the top of each draft, every `UNEXECUTED`
label, and the "Rust Crate Status" column of Table 6.

**What was run:**

| | Draft A (`gradus_rs`) | Draft B (`fux_baroque_cp`) |
|---|---|---|
| `cargo test` | 15 of 15 pass | 6 of 6 pass |
| `cargo clippy --all-targets -- -D warnings` | fails: 16 pedantic style lints | clean |
| First species, Dorian cantus | cost 3, 1,100 nodes, 62 backtracks, 909 pruned, 9 feasible | cost 10, 1,322 nodes, 419 backtracks, 432 pruned, 8 complete |
| Fourth species, Dorian cantus | cost 28, 98 nodes, 26 backtracks, 22 pruned, 1 feasible | without the fifths rule: none, 137 nodes; with it: cost 29, 274 nodes, 210 backtracks, 2 pruned |

Every solver figure the drafts quote from the Python oracle is reproduced
exactly by the Rust.

**Replacement for the notice:**

> The Rust crate in Part II was compiled and run on rustc 1.97.0. All tests
> pass, and the solver metrics match the Python reference oracle node for node.

Draft A only: either fix the 16 lints or drop the claim that the clippy command
passes.

## 2. The 5-6-5 result (Draft B, section 7 and the species-4 summary in section 2)

**Passage:** "Empirical Solver Discovery: Fux's Syncopated 5–6–5 Rule as a
Satisfiability Threshold", and any sentence saying the solver shows why Fux
needed the exception.

**What is wrong:**

- The result depends on the D4–F5 range. It is not a property of the cantus alone.
- Fux's own solution on this cantus (fig. 73) does not use the chain. It breaks
  the ligature once, at bars 5–6.
- The line the solver returns (A4 D5 C5 B4 D5 C5 F5 E5 D5 C♯5 D5) is not Fux's line.
- That Fux's text grants a 5–6–5 permission in those terms is cited but has
  not been checked against a page.

**What was run** (`fux-core` 0.2.1, an independent rule set, exact count by
dynamic programming, counterpoint above the cantus):

| Range of the counterpoint | Unbroken-ligature lines | Of those, no fifths on successive upbeats |
|---|---|---|
| D4–F5 | 3 | 0 |
| two octaves above the cantus | 512 | 158 |

**Replacement heading:**

> Fifths on successive upbeats are forced in a narrow range

**Replacement paragraph:**

> On Fux's 11-bar Dorian cantus firmus, with the counterpoint above and
> confined to D4–F5, every unbroken fourth-species line places perfect fifths
> on two successive upbeats (a 5–6–5 chain at bars 5–6). Our solver finds no
> line once that pattern is banned (137 nodes) and one line once it is allowed
> (274 nodes). An independent exact count agrees: 3 unbroken lines exist in
> that range and all 3 contain the chain. The constraint comes from the range.
> With two octaves above the cantus there are 512 unbroken lines, and 158 of
> them avoid the chain. Fux's own solution (fig. 73) stays inside D4–F5 and
> takes the other way out: it breaks the ligature once, at bars 5–6.

Draft A contains no 5–6–5 discussion and no such switch in its solver. If the
drafts are merged, this section comes from Draft B only.

## 3. "8 solutions" (Draft B, Table 6) and "9 feasible" (Draft A, Table 6)

**What is wrong:** these read as the number of legal first-species lines. They
are the number of complete lines the branch-and-bound search reached before
pruning.

**Replacement wording:** "8 complete lines reached before the bound closed the
search" (Draft B), "9 feasible lines reached" (Draft A).

For scale: under the `fux-core` 0.2.1 rules the same cantus has 189,373 legal
first-species lines with the counterpoint above.

## 4. The two drafts' numbers cannot be combined

The drafts use different note ranges (A: G4–G5; B: D4–F5), different cost
tables and different rule sets, so their node counts and costs differ on the
same cantus (table in section 1). An abstract must quote one draft's figures
and name which crate produced them.

## 5. Unprepared fourths (Draft B, section 1)

**Passage:** "Fux forbids unprepared fourths unconditionally, aligning with
Pythagorean/Zarlinian superparticular ratio theory…"

**What is wrong:** "unconditionally" contradicts the draft's own rule engine,
which treats the fourth as dissonant against the bass and consonant between
upper voices.

**Replacement:**

> Unprepared Fourths and Theoretical Classification: Palestrina occasionally
> admits unprepared ascending fourths in three-part writing (e.g., *Missa ad
> fugam*, Sanctus, mm. 36–38). Fux forbids unprepared fourths in two-voice
> species and treats the fourth as dissonant whenever its lower pitch is the
> bass, while allowing it as a consonance between upper voices. This follows
> Pythagorean/Zarlinian superparticular-ratio theory: the 4:3 fourth is
> superparticular, but compounding it with an octave gives the
> non-superparticular 8:3.

## 6. Toolchain line (Draft A)

Draft A targets edition 2024 and Rust 1.85; Draft B targets edition 2021 and
Rust 1.75. Both build on 1.97.0. If one crate is kept, keep one toolchain line.

## Not checked

- The Fitsioris and Conklin counts (18 flagged, 15 retained) and the BWV 80
  edition discrepancy. This repository's Bach study uses one edition and finds
  16 within-phrase surface parallel fifths; the two counts use different
  corpora and definitions and are not directly comparable.
- Page references to *Gradus ad Parnassum* for any rule.
