# Plan: refuse-first Fux counterpoint, v0

## 1. Oracle facts (MarkGotham/species @ 5c7cae4, 2026-10-07)
- Version of record: paired `.krn` (Humdrum **kern) + `.json` per figure at
  `{I,II,III}/sp{1..5}/gap_NNN.*`. `.mxl`, `.mscz`, `.pdf`, `.html` are derived.
- Licence: repo code MIT (`LICENSE`); scores CC0 1.0 (`corpus.json`, every
  `.krn` `!!!YEC:` line). Vendoring the kern files is allowed; we still fetch
  at a pinned commit and verify `data/MANIFEST.sha256` (123 files).
- 123 kern files counted: Part I (2 voices) 46, II (3 voices) 45, III (4 voices) 32.
  Part I by species: 10 / 12 / 6 / 6 / 12.
- Part I species 1 = 10 exercises: finals d e f g a, CF lower and upper
  (figs 5, 6, 11, 12, 13, 14, 15, 21, 22, 23). **No C (Ionian) CF in
  species 1**; C appears from species 2 (figs 44, 45) and 5 (88a/b).
- One solution per exercise (one CF x voice position): exact match is well defined.
- "Corrected version" (figs 6, 12, 15; fig 33 corrects 26): only the corrected
  line is in the corpus. There are **no error annotations**; "Annotations"
  files are interval labels only (derived `.mxl`).
- `III/sp5/gap_201.json` is invalid JSON (trailing comma). We read the kern
  `!!!OPR:` header instead, so it does not affect us.
- CF octave variants exist (README table); compare by exact spelled pitch.

## 2. v0 scope
In (0.2.0 adds species 4, section 7): species 1, two voices, CF in either voice, modes d e f g a (c accepted
as input, no oracle answer). Stretch: species 2 (12 Part I exercises).
Out: soft musicality, other species, 3-4 voices, other oracles, user DSL,
real-time generation beyond the demo, conductor integration.

Hard rules (each a refusal; `Rule` codes):
start_not_perfect (P1/P5/P8, no 5th below CF), end_not_octave, dissonance
(P4 counts as dissonant), parallel_perfect (two 5ths or two 8ves/unisons in
a row, both voices moving, any direction), direct_perfect (similar motion into
P5/P8, including from another perfect), mid_unison (downbeats only), voice_crossing, voice_overlap, melodic_tritone,
forbidden_leap (7th, M6, falling m6, augmented/diminished, > octave),
out_of_mode (white keys + the mode's own ficta: Dorian C# and B-flat,
Lydian B-flat, Mixolydian F#, Aeolian F# and G#), repeated_note (species 2 and 4), bad_suspension (species 4), too_far_apart (> P12,
editorial), cadence (M6 -> 8ve expanding or m3 -> unison contracting, both by step).

Metrics (integer fractions + basis points):
- oracle compliance = Fux solutions accepted / in-scope exercises
- generated compliance = compiler outputs with zero refusals / in-scope exercises
- exact match = compiler output == Fux solution, note for note / in-scope exercises
Tie-break: exact dynamic programming over the lines that pass all hard rules
(section 6); integer cost only orders them (repeat 4, step 0, 3rd 1, 4th 2, 5th 3, 6th 4,
8ve 5; +2 perfect mid-line, +3 accidental off the penultimate, +1 similar
motion); final order is (cost, pitch sequence by (dia, alter)).

Oracle trips are reported, not silently exempted. At 5c7cae4: fig 14 crosses
voices (bars 4-7) and fig 21 overlaps (bar 2). Decision needed: keep crossing/
overlap hard with a documented known-exceptions list, or demote them.

## 3. Layout
```
fux-counterpoint/
  Cargo.toml              workspace; lints: unsafe forbid, indexing/unwrap/float deny
  crates/fux-core/        no_std+alloc: pitch, check, compile, rules
  crates/fux-oracle/      kern reader -> Exercise
  crates/fux-harness/     `prove` binary, text + --json
  crates/fux-wasm/        (later) wasm-bindgen wrapper for the demo
  crates/fux-dsl/         (later) effects DSL parser + evaluator
  data/fetch.sh  ORACLE_COMMIT  MANIFEST.sha256   (data/species/ gitignored)
  demo/                   static page spec (later: index.html + wasm)
  docs/PLAN.md
```

## 4. Signatures (fux-core, as built)
See crates/fux-core/src. `check(&Exercise, &Voice) -> Result<Proof, Vec<Refusal>>`,
`compile(&Voice, &CompileSpec) -> Result<Voice, Refusal>`.

## 5. Dropped (Sean, t175u)
Demo page, fux-wasm, fux-dsl, site hosting and public-repo prep are out of
scope for now. Local proof only.

## 6. Proof status (see `cargo run -p fux-harness -- prove`)
- Species 1 and 2 (Part I: 10 + 12 exercises) are checked; both have compilers.
- Compiler = exact dynamic programming over the hard-rule lattice with integer
  feature weights (21 features, incl. register: dist, far, centre).
- Weights fitted two ways, both reported leave-one-out (held-out headline),
  leave-one-mode-out and in-sample: (A) coordinate descent over 0..=9,
  (B) averaged integer perceptron (added after seeing A).
- Known exceptions: Fux solutions that trip a hard rule are listed by exact
  (rule, bar); compliance is reported raw and with exceptions.
- Mutation test: every note of every clean oracle solution moved +-1/+-2 steps.
- 0.1.1: three holes closed, each with a test: similar motion between a fifth
  and an octave, accidentals outside the mode's own ficta, and a repeated
  half note in species 2. No Fux solution trips any of them.
- 0.2.0: species 4 (section 7).
- 0.2.1: two species-2 rules brought into line with Fux's own lines. A unison
  mid-line is refused on the downbeat only (he writes it on the upbeat in figs
  36, 39 and 42). Perfects on successive downbeats are refused unless the
  upbeat between them is reached by a leap larger than a third (figs 36, 40
  and 42, each with a fourth). Species 2 accepted as written: 6/12 -> 8/12.
  The leap allowance follows the usual reading of Fux's text; the text itself
  has not been checked against a page here.
- Editorial change: max vertical distance widened from a twelfth to two
  octaves because Fux's fig. 43 reaches a minor thirteenth.

## 7. Species 4 (0.2.0)

Scope: the 6 Part I exercises, figs 73-78. A counterpoint is half notes with an
opening half rest, as in species 2; a tie is the same pitch on an upbeat and
the next downbeat. The kern reader already yields that, one token per half.

Rules added to the shared checker:

- Every upbeat is consonant.
- A downbeat may be dissonant only if it is tied (a suspension). It must then
  step down, never into a unison and, below the cantus, never from a seventh
  into an octave (`bad_suspension`).
- A downbeat that is not tied is a broken ligature and must be consonant.
- Octaves on successive upbeats with a suspension between them (8-9-8) are
  `parallel_perfect`. Fifths in that pattern are allowed. Octaves joined by a
  consonant tie are allowed too, because Fux writes them (figs 75, 77).
- A unison is allowed on an upbeat (fig. 73, bar 5), not on a downbeat.
- A note repeats only as a tie; twice inside one bar is `repeated_note`.

Compiler: one new feature, `untied`, counts broken ligatures so the weights
can prefer syncopation. Ties do not count as `repeat`.

Oracle: 4 of 6 pass as written. Fig. 75 (falling minor sixth, a crossing) and
fig. 78 (a crossing with a second falling to a unison) are listed exceptions.

### The 5-6-5 question

Two earlier drafts of this study, each with its own solver, reported that an
unbroken fourth-species line on Fux's Dorian cantus (fig. 73, counterpoint
above) cannot avoid fifths on successive upbeats. `prove` now counts this
exactly, per exercise, and `fux-core` pins it in a test:

| Range of the counterpoint | Unbroken lines | Of those, no fifths on successive upbeats |
|---|---|---|
| D4-F5 (the drafts' range) | 3 | 0 |
| two octaves above the cantus (this checker) | 512 | 158 |

So the claim holds inside D4-F5 and only there: the chain is forced by the
narrow range, not by the cantus alone. Fux's own fig. 73 does neither; it
breaks the ligature once (bars 5-6) and stays inside D4-F5.

## Bach vs Fux

Full methods and results: `docs/BACH_VS_FUX.md`. `data/fetch-bach.sh` fetches
craigsapp/bach-370-chorales @ `data/BACH_COMMIT` and verifies
`data/BACH_MANIFEST.sha256`. The corpus is CC BY-NC-SA 4.0: fetched only,
gitignored, never vendored.

`cargo run -p fux-harness -- bach` reports three views:

- **attack:** every attack and every rest onset;
- **beat:** one slice per beat;
- **strict:** the unchanged species-1 checker on all 6 pairs.

Each view shows all / within / across counts at the fermata seams, the A/B/C
buckets (asserted to sum to the total), crossing by pair, unequal fifths, a
minor/major melodic split and dissonance treatments.

Flags:

- `--split-fermatas`
- `--receipts`
- `--list RULE`
- `--pair`
- `--bucket`
- `--view`
- `--json`

Output: `docs/last-bach.json`. Its sha256 is recorded in the study document.
