# fux-counterpoint 0.2.1

A refuse-first compiler for Fux first-, second- and fourth-species counterpoint.
It either produces a line that passes every hard rule or it refuses and
names the rule, the bar and the interval. Prohibitions are never scored
softly.

- Integer-only core (`fux-core`): spelled pitches as small integers,
  `get()`-only access, `#![forbid(unsafe_code)]`, no floats, `no_std` + `alloc`.
- Oracle: Fux, *Gradus ad Parnassum* (1725), as transcribed in
  [MarkGotham/species](https://github.com/MarkGotham/species)
  (kern files CC0 1.0; corpus code MIT, not used here). Fetched at a
  pinned commit and sha256-checked; not vendored. See `NOTICE`.
- Proof: one command.

```sh
./data/fetch.sh
cargo run -p fux-harness -- prove          # text
cargo run -p fux-harness -- prove --json   # machine-readable
```

## Results

Against Fux's own two-voice exercises (species 1: 10, species 2: 12,
species 4: 6):

| | Species 1 | Species 2 | Species 4 |
|---|---|---|---|
| Generated lines with zero refusals | 10/10 | 12/12 | 6/6 |
| Fux's own solutions accepted as written | 8/10 | 8/12 | 4/6 |
| Accepted, counting listed exceptions | 10/10 | 12/12 | 6/6 |
| Single-note mutations of Fux refused | 322/368 | 657/692 | 292/320 |
| Exact match with Fux, held out | 0/10 | 0/12 | 0/6 |
| Note-for-note agreement, held out | 54% | 44% | 53% |

Exact match is zero and we do not hide it. Each cantus allows at least tens
of thousands of legal lines, and Fux picked one by taste, not by rule. What this
project shows is that it refuses what Fux prohibits, accepts what he wrote and
does so deterministically. Where one of Fux's own lines trips a rule, the
exception is listed by rule and bar, never silently allowed.

To check a change, rerun both studies and compare their output, byte for
byte, with the recorded receipts:

```sh
cargo run -q -p fux-harness -- prove --json | cmp - docs/last-prove.json
cargo run -q -p fux-harness -- bach --json | cmp - docs/last-bach.json
```

The crates are versioned together at 0.2.1 through the Cargo workspace.
`publish = false` is set so they cannot be uploaded to crates.io by
accident; a destination has not been chosen yet.

## Licence

Copyright (c) 2026 Sean Everett Morin | 13forge | 2748684 Alberta LTD. This work is licensed under
[CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/).
Creative Commons licences are not designed for software, and the
NonCommercial term means this work is not Open Source under the OSI
definition. See `LICENSE` and `NOTICE`.
