# fux-counterpoint 0.2.0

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

The crates are versioned together at 0.2.0 through the Cargo workspace.
`publish = false` is set so they cannot be uploaded to crates.io by
accident; a destination has not been chosen yet.

## Licence

Copyright (c) 2026 Sean Everett Morin | 13forge | 2748684 Alberta LTD. This work is licensed under
[CC BY-NC-SA 4.0](https://creativecommons.org/licenses/by-nc-sa/4.0/).
Creative Commons licences are not designed for software, and the
NonCommercial term means this work is not Open Source under the OSI
definition. See `LICENSE` and `NOTICE`.
