# fux-counterpoint

Refuse-first Fux species counterpoint in safe, integer-only Rust.

It checks and writes two-voice counterpoint by the rules of Johann Joseph Fux's
*Gradus ad Parnassum* (1725). A broken prohibition is a hard refusal with the
rule, bar and interval, never a soft score.

## Why refuse-first
- Parallel fifths and octaves, direct perfects, melodic tritones, dissonance,
  voice crossing and bad cadences are refused outright.
- The compiler only ever ranks lines that already pass every hard rule, so a
  tie-break weight can never override a refusal.
- Every refusal names the rule in plain language, plus the bar and the interval.

## Safe by construction
- `#![forbid(unsafe_code)]` across the workspace.
- No floats in `fux-core`: integer pitch and spelled intervals only.
- Bounds-checked access only. Clippy denies indexing, `unwrap` and float arithmetic.
- `fux-core` is `no_std` and builds for `wasm32-unknown-unknown`.
- Deterministic: the same input always gives byte-identical output.

## Prove it
```sh
./data/fetch.sh                 # fetches the oracle at a pinned commit, checks sha256
cargo run -p fux-harness -- prove          # text report
cargo run -p fux-harness -- prove --json   # integers and basis points
```

Results against the oracle (species 1: 10 exercises, species 2: 12):

| | Species 1 | Species 2 |
|---|---|---|
| Generated lines with zero refusals | 10/10 | 12/12 |
| Fux's own solutions accepted as written | 8/10 | 6/12 |
| Accepted, counting listed exceptions | 10/10 | 12/12 |
| Single-note mutations of Fux refused | 319/368 | 425/516 |
| Exact match with Fux, held out | 0/10 | 0/12 |
| Note-for-note agreement, held out | 54% | 53% |

Exact match is zero on purpose: we don't hide it. Each cantus allows thousands
to millions of legal lines, and Fux picked one by taste, not by rule. What this
project proves is that it refuses what Fux prohibits, accepts what he wrote and
does it deterministically. Where Fux's own lines trip a rule, the exception is
listed by rule and bar, never silently allowed.

## Layout
```
crates/fux-core/     pitch, intervals, rules, checker, compiler (no_std)
crates/fux-oracle/   Humdrum **kern reader
crates/fux-harness/  the `prove` command
data/                pinned fetch script and sha256 manifest (data not vendored)
docs/PLAN.md         scope, rules and design notes
```

## Scope (v0.1.0)
Species 1 and 2, two voices, cantus firmus in either voice. Soft
"musicality" rules, three or more voices and real-time generation are out of
scope.

## Oracle and credits
- J. J. Fux, *Gradus ad Parnassum* (1725).
- Oracle corpus: [MarkGotham/species](https://github.com/MarkGotham/species),
  initial transcriptions by Jay Wilson, later annotation, analysis and code by
  Mark Gotham. Upstream licenses its code under MIT and its rendered scores
  under CC0. Fetched at a pinned commit, not copied into this repository.

## Licence
Copyright (c) 2026 Sean Everett Morin.

Licensed under [CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/);
the full text is in [LICENSE](LICENSE).
Free to share and adapt with credit, for non-commercial use, and derivatives
must use the same licence. Note that Creative Commons licences are not designed
for software, and the non-commercial term means this is not an OSI-approved
open-source licence.
