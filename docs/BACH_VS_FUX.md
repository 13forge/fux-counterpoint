# Bach vs Fux: Fux's prohibitions measured on the 370 four-part chorales

Sean Everett Morin | 13forge | 2748684 Alberta LTD.
Study code: `fux-counterpoint`, release 0.2.0. The strict view uses the
`fux-core` checker as of 0.1.1, which also refuses similar motion between a fifth and an
octave (0.1.0 let it pass). That raises strict direct_perfect only; every
other number is as first published.

## 1. Question

How often do J. S. Bach's four-part chorales break the prohibitions of Fux's
*Gradus ad Parnassum*, and which of those breaks are real? Three kinds of
refusal look the same in a raw count and must be told apart:

- breaches Fux himself would call errors;
- refusals that only exist because the chorales are four-voice, florid music,
  not two-voice species exercises;
- seams, where a rule is measured across a fermata or from a pickup.

Every number below comes from one deterministic run (section 9) and every cited
example has a receipt that can be checked against the score (section 7).

## 2. Corpus

| Item | Value |
|---|---|
| Source | Craig Stuart Sapp, *bach-370-chorales* (Humdrum `**kern`), github.com/craigsapp/bach-370-chorales |
| Pin | commit `5010adee06e7ca977f25d1ab48d61e76e5065d29` (`data/BACH_COMMIT`) |
| Integrity | 370 files, sha256 per file in `data/BACH_MANIFEST.sha256`, checked by `data/fetch-bach.sh` |
| Licence | CC BY-NC-SA 4.0, (c) Craig Stuart Sapp. The files are **fetched, never vendored**. `data/bach-370/` is gitignored and no file content is redistributed here. |
| Parsed | 370 / 370, 0 failures |
| Keys (from `*k[]` and `*X:`) | major 184, minor 138, modal or unlabelled 48 |

Our thanks and full credit go to Craig Stuart Sapp for the encoding. All
musical data is his; this repository only adds the analysis code.

### Duplicate harmonisations

Some chorales appear twice in the collection. We key each harmonisation on all
four voices relative to the first soprano pitch, with onsets and durations, so
the key ignores transposition. On that key, **11 pairs are identical**:

- 053 = 178
- 093 = 257
- 120 = 349
- 131 = 328
- 144 = 318
- 156 = 308
- 195 = 305
- 198 = 307
- 199 = 302
- 201 = 306
- 254 = 282

A further **58 chorales in 29 groups share a soprano tune** but are harmonised
differently. Those are distinct works and are kept.

The headline tables count every file, as the collection does. Hits in the
non-canonical copy of each identical pair are tagged in the receipts
(`duplicate_of`). Removing them gives:

| View | Hits in duplicate copies | A | B | C | A after removing duplicates |
|---|---|---|---|---|---|
| attack | 1082 | 273 | 751 | 58 | 9888 |
| beat | 588 | 313 | 220 | 55 | 11094 |
| strict | 1455 | 305 | 1062 | 88 | 10982 |

None of the 18 within-phrase surface parallels (16 fifths and 2 octaves) falls
in a duplicate copy.

## 3. Reductions and views

The chorales are florid; Fux's rules are written for note-against-note
motion. We use three views.

| View | Grid | Rules | Purpose |
|---|---|---|---|
| **attack** | One slice at every attack in any voice and at every rest onset ("salami slicing") | free-texture rules (section 4.1) | What a listener hears at the surface |
| **beat** | One slice per notated beat, from the sounding pitches | free-texture rules | Beat-level motion (catches parallels hidden by passing notes) |
| **strict** | Beat grid, each of the 6 voice pairs as a separate two-voice exercise | the **unchanged species-1 checker** | Fux's own first species, applied literally |

Grid sizes:

- attack: 30263 slices, 149122 pair transitions;
- beat: 19753 slices;
- strict: 3321 pair segments, 117226 pair beats and 113905 pair-beat
  transitions (1 single-beat segment skipped).

A pair transition is a pair of consecutive slices in which both voices sound
and at least one attacks.

How the views are built:

- **Rest onsets are slices,** so no transition is ever measured across a rest.
  Adding them removed 1021 pair transitions that bridged a rest. All of them
  also crossed a seam.
- **Strict segments** are the maximal runs of beats where both voices of a
  pair sound. Each run becomes:

  ```
  Exercise { species: First, mode: Ionian, cf_part: Lower, lead_rest: false }
  ```

  The lower voice of the pair is the cantus firmus. The mode is a
  placeholder: a chorale has no single Fux mode, so out_of_mode is counted
  only for a note outside the whole Fux gamut (white keys, B-flat, F-sharp,
  C-sharp, G-sharp), as in 0.1.0.
- **Pair order:** pairs are written upper-lower (S-A, S-T, S-B, A-T, A-B, T-B).
  "Inner" means any pair other than S-B.

### Phrase seams (fermatas)

Every note that carries `;` on any tied segment has a span [start, end). Spans
that overlap in time across voices form one cluster, and the cluster's seam is
its latest end tick. Taking the latest end handles voices whose fermata notes
end at different times. A seam at or after the end of the piece is not a
boundary.

The phrase of a tick is the number of seams at or before it. A transition or
melodic move is **across_fermata** when its two slices are in different
phrases. Vertical rules (dissonance, crossing) are never across.
Preparation of a dissonance and the onset of a crossing are judged only within
a phrase.

Corpus totals:

- 1910 seams from 2277 fermata clusters.
- Every cluster has all 4 voices marked.
- 12 clusters have fermata notes that end on different ticks.
- 10363 of the 149122 attack-grid pair transitions cross a seam.

A hit is **pickup** when it falls (or, for a transition, starts) before the
first numbered barline.

`--split-fermatas` evaluates no transition across a seam (138759 pair
transitions remain) and splits strict segments at seams (13680 segments). The
default report always shows all = within + across for every rule.

## 4. Rules

### 4.1 Free-texture rules (attack and beat views; `fux-core::free`)

| Rule | Definition | Basis |
|---|---|---|
| parallel_fifths / octaves | P5→P5 or P8/P1→P8/P1 with both voices moving the same way. Octave redistribution of the same sonority is excluded. | pair transitions |
| unequal_fifths | P5→d5 or d5→P5 in similar motion, both voices moving. Reported **separately**: Fux tolerates P5→d5. | pair transitions |
| antiparallel_fifths / octaves | the same perfect interval reached by contrary motion | pair transitions |
| direct_fifth / octave | a perfect interval reached by similar motion from another interval (all pairs) | pair transitions |
| voice_crossing | the upper voice below the lower voice, counted at the onset within a phrase | pair transitions |
| voice_overlap | a voice moves past the other voice's previous pitch | pair transitions |
| melodic_tritone / augmented / diminished | a melodic move by A4/d5, by any other augmented interval, or by any other diminished interval | melodic moves |
| leading_tone_unresolved | the leading tone over a tonic bass does not rise to the tonic (single home key) | leading tones over tonic bass |
| strong_beat_dissonance_(un)prepared | an on-beat 2nd, 7th or aug/dim interval, or a P4 against the lowest voice. "Prepared" means the dissonant note was sounding before, within the phrase. | on-beat pair slices |
| weak_beat_dissonance | the same, off the beat | off-beat pair slices |

**Not applied in the free views, and why:**

- **species-1 consonance-only:** the chorales are florid by design.
- **Start, end and cadence formulas:** these are defined for a two-voice
  exercise, not for an inner pair of a four-part chorale.
- **Unison ban, leap limits and spacing:** these depend on the species.
- **Modal gamut:** Bach writes tonal chromaticism.

The strict view applies all of them, to show their size.

Each dissonance is tagged with a **treatment**, judged from the notes on each
side of it:

- tied_suspension or restruck_preparation;
- accented_passing, accented_neighbour, appoggiatura or accented_other;
- passing_2to1 (see below), passing, neighbour, anticipation, escape or
  leap_in_step_out;
- held_dissonance (the dissonant pair is held while a third voice moves);
- other.

A **2:1 window** means: the moving voice has two equal halves of the beat, the
other voice holds through the beat, and the dissonance falls at the midpoint.

### 4.2 Buckets

Each refusal falls in exactly one bucket. The precedence is: C (across, then
pickup), then B, else A. For every view the run asserts
**A + B + C = total** and fails otherwise.

| Bucket | Meaning | Free views | Strict view |
|---|---|---|---|
| **C** seam | measured across a fermata, or in the pickup | across_fermata, pickup | across_fermata, pickup |
| **B** four-voice / florid artefact | the refusal follows from the texture, not from bad voice leading | prepared dissonance, weak-beat dissonance, leading tone (cadential idiom) | start, end or cadence formula on an inner segment; mid-phrase unison; outside the modal gamut; spacing; a non-aug/dim leap over the species-1 limit; a P4 in an upper pair (lower voice ≠ bass); a tied or re-struck prepared dissonance |
| **A** breach | Fux would call it an error | the core rules (parallels, unequal, antiparallels, directs, crossing, overlap, melodic) and unprepared strong-beat dissonance | parallel_perfect, direct_perfect, crossing, overlap, melodic tritone, aug/dim leap, unprepared dissonance |

Bucket A is an upper bound: it still holds idioms that Fux's two-voice rules
cannot see. Section 7 shows two of them.

## 5. Results

### 5.1 Attack view (surface)

Rates are per 1000 of the rule's basis.

| Rule | All | Within | Across | Pickup | /1000 within | A/B/C | Chorales |
|---|---|---|---|---|---|---|---|
| parallel_fifths | 20 | 16 | 4 | 0 | 0.11 | 16/0/4 | 16 |
| parallel_octaves | 6 | 2 | 4 | 0 | 0.01 | 2/0/4 | 6 |
| unequal_fifths | 123 | 121 | 2 | 2 | 0.87 | 119/0/4 | 97 |
| antiparallel_fifths | 60 | 33 | 27 | 0 | 0.23 | 33/0/27 | 59 |
| antiparallel_octaves | 16 | 8 | 8 | 0 | 0.05 | 8/0/8 | 15 |
| direct_fifth | 3035 | 2365 | 670 | 55 | 17.04 | 2310/0/725 | 368 |
| direct_octave | 2491 | 1961 | 530 | 48 | 14.13 | 1913/0/578 | 368 |
| voice_crossing | 410 | 410 | 0 | 0 | 2.95 | 410/0/0 | 205 |
| voice_overlap | 1670 | 1333 | 337 | 11 | 9.60 | 1322/0/348 | 329 |
| melodic_tritone | 300 | 271 | 29 | 0 | 4.09 | 271/0/29 | 188 |
| melodic_augmented | 500 | 376 | 124 | 0 | 5.68 | 376/0/124 | 222 |
| melodic_diminished | 146 | 115 | 31 | 0 | 1.73 | 115/0/31 | 114 |
| leading_tone_unresolved | 721 | 682 | 39 | 1 | 489.59 | 0/681/40 | 315 |
| strong dissonance, unprepared | 3271 | 3271 | 0 | 5 | 30.32 | 3266/0/5 | 357 |
| strong dissonance, prepared | 6893 | 6893 | 0 | 0 | 63.90 | 0/6893/0 | 370 |
| weak_beat_dissonance | 18577 | 18577 | 0 | 256 | 256.49 | 0/18321/256 | 366 |
| **Total** | | | | | | **10161 / 25895 / 2183** | |

**Effect of the seams.** Half of the surface parallel octaves and a fifth of
the parallel fifths are seam phantoms:

- P5: 4 of 20 cross a seam;
- P8: 4 of 6;
- antiparallel P5: 27 of 60;
- direct fifths: 670;
- direct octaves: 530;
- melodic augmented: 124.

The other changes since the first run are:

- **direct fifths 3172 → 3035:** d5→P5 motions now count as unequal fifths, and
  transitions across rests are removed.
- **prepared/unprepared 7028/3136 → 6893/3271:** a note held over a fermata no
  longer "prepares" a dissonance.

**Within-phrase surface parallels.** There are 16 parallel fifths in 12
chorales and 2 parallel octaves. 12 of the fifths are soprano/tenor
(chor008 has 4, chor121 has 2). Only 1 is
between the outer voices: chor169, section 7.

### 5.2 Beat view

| Rule | All | Within | Across | A/B/C |
|---|---|---|---|---|
| parallel_fifths | 218 | 212 | 6 | 212/0/6 |
| parallel_octaves | 87 | 83 | 4 | 83/0/4 |
| unequal_fifths | 121 | 119 | 2 | 118/0/3 |
| antiparallel_fifths | 108 | 81 | 27 | 81/0/27 |
| direct_fifth | 3300 | 2632 | 668 | 2579/0/721 |
| direct_octave | 2381 | 1854 | 527 | 1806/0/575 |
| voice_crossing | 288 | 288 | 0 | 288/0/0 |
| strong dissonance, unprepared | 4407 | 4407 | 0 | 4402/0/5 |
| **Total** | | | | **11407 / 6376 / 1917** |

Beat-level parallel fifths (212 within a phrase) outnumber surface parallel
fifths (16) by about 13 to 1. Most beat-level fifths are separated on the
surface by passing or neighbour notes (section 5.4).

### 5.3 Strict view: unchanged species-1 checker, 6 pairs

| Rule | A | B | C | Total | /1000 |
|---|---|---|---|---|---|
| start_not_perfect | 0 | 1143 | 936 | 2079 | 17.73 |
| end_not_octave | 0 | 2748 | 0 | 2748 | 23.44 |
| dissonance | 4430 | 16800 | 178 | 21408 | 182.62 |
| parallel_perfect | 404 | 0 | 52 | 456 | 4.00 |
| direct_perfect | 4454 | 0 | 1296 | 5750 | 50.48 |
| mid_unison | 0 | 1646 | 0 | 1646 | 14.04 |
| voice_crossing | 415 | 0 | 0 | 415 | 3.54 |
| voice_overlap | 1146 | 0 | 351 | 1497 | 13.14 |
| melodic_tritone | 238 | 0 | 37 | 275 | 2.41 |
| forbidden_leap | 200 | 207 | 269 | 676 | 5.93 |
| out_of_mode | 0 | 4747 | 41 | 4788 | 40.84 |
| too_far_apart | 0 | 2754 | 13 | 2767 | 23.60 |
| cadence | 0 | 3312 | 3 | 3315 | 29.10 |
| repeated_note | 0 | 0 | 0 | 0 | 0.00 |
| bad_suspension | 0 | 0 | 0 | 0 | 0.00 |
| **TOTAL** | **11287** | **33357** | **3176** | **47820** | A+B+C = total ✔ |

Rates are per 1000 pair beats (for vertical rules) or per 1000 pair-beat
transitions (for transition rules). repeated_note and bad_suspension are
second- and fourth-species rules and cannot fire here. The strict-A and attack-A totals are summed from
different rules on different grids and are not comparable.

B by reason:

| Reason | Count |
|---|---|
| upper_pair_p4 | 10983 |
| start_end_cadence | 7203 |
| outside_modal_gamut | 4747 |
| tied_suspension | 2972 |
| restruck_preparation | 2845 |
| spacing | 2754 |
| unison | 1646 |
| leap_limit | 207 |

A by pair:

| A reason | S-A | S-T | S-B | A-T | A-B | T-B |
|---|---|---|---|---|---|---|
| direct_perfect | 260 | 484 | 1381 | 437 | 1052 | 840 |
| parallel_perfect | 15 | 74 | 8 | 85 | 106 | 116 |
| unprepared_dissonance | 863 | 567 | 643 | 597 | 931 | 829 |
| voice_crossing | 39 | 3 | 3 | 265 | 3 | 102 |
| voice_overlap | 157 | 5 | 2 | 520 | 7 | 455 |
| melodic_tritone | 9 | 9 | 9 | 37 | 37 | 137 |
| melodic_aug_dim | 5 | 5 | 5 | 61 | 61 | 63 |

The checker tests melodic rules on the upper voice of each pair only. The
soprano is the upper voice in 3 pairs, the alto in 2 and the tenor in 1, so
one soprano leap appears in all three S- columns.

### 5.4 Surface check of strict bucket A

A strict-A transition is **surface consecutive** when neither voice of the
pair attacks or rests strictly between the two beats. The receipt field is
`surface_consecutive`.

| A reason | Surface consecutive | Through intervening notes |
|---|---|---|
| parallel_perfect | 29 | 375 |
| direct_perfect | 2834 | 1620 |
| voice_overlap | 509 | 637 |
| melodic_tritone | 84 | 154 |
| melodic_aug_dim | 112 | 88 |

93% of the strict "parallels" (375 of 404) exist only on the beat grid: the
voices pass through other notes between the beats. Only 29 are note-to-note,
and strict parallel_perfect also counts contrary-motion (antiparallel)
perfects.

### 5.5 Breakdowns (attack view)

**Voice crossing by pair** (S-A, S-T, S-B, A-T, A-B, T-B): 37, 1, 1, 203,
2, 166. Crossing is almost entirely alto/tenor and tenor/bass.

**Unequal fifths** (123 hits: 119 in bucket A, 2 across a seam, 2 in a pickup):

| Direction | S-A | S-T | S-B | A-T | A-B | T-B | Total |
|---|---|---|---|---|---|---|---|
| P5 → d5 | 15 | 7 | 5 | 27 | 3 | 1 | 58 |
| d5 → P5 | 45 | 9 | 0 | 11 | 0 | 0 | 65 |

The d5→P5 kind, which Fux forbids, never occurs against the bass. It appears
only between upper voices, mostly soprano/alto.

**Melodic aug/dim by key family** (within phrase; per 1000 melodic moves):

| Key | Chorales | Moves | Tritone | Augmented | Diminished |
|---|---|---|---|---|---|
| major | 184 | 34811 | 81 (2.32) | 149 (4.28) | 27 (0.77) |
| minor | 138 | 25873 | 152 (5.87) | 170 (6.57) | 63 (2.43) |
| modal | 48 | 10507 | 38 (3.61) | 57 (5.42) | 25 (2.37) |

By interval:

- **Major:** A1 149, A4 1, d3 1, d4 20, d5 80, d7 6.
- **Minor:** A1 168, A4 5, A5 2, d3 2, d4 50, d5 147, d7 11.
- **Modal:** A1 57, d4 21, d5 38, d7 4.

Minor keys have 2.5 times the tritone rate of major keys, and 3.2 times the
diminished rate (d4, d7: the raised leading tone). There are **no augmented
2nds**. "Augmented" is almost all chromatic semitones (A1).

**Dissonance treatment** (attack view, pickup excluded):

| Class | Treatments |
|---|---|
| strong, prepared (6893) | tied_suspension 3995, restruck_preparation 2898 |
| strong, unprepared (3266) | accented_passing 1993, accented_neighbour 949, appoggiatura 105, accented_other 91, anticipation 72, escape 56 |
| weak (18321) | passing_2to1 9977, passing 2679, neighbour 2533, held_dissonance 1483, anticipation 570, leap_in_step_out 525, escape 184, other 370 |

54% of weak-beat dissonances (9977) fit Fux's second-species 2:1 passing
figure exactly. Among on-beat dissonances, prepared ones (6893) outnumber
unprepared ones (3266) by 2.1 to 1. Of the unprepared ones, 90% are accented
passing or neighbour notes.

**Densest chorales** (attack view, core rules within a phrase, per 1000
within-phrase pair transitions):

1. chor236 (BWV 335): 119.34
2. chor290 (BWV 917): 118.49
3. chor057 (BWV 404): 111.65
4. chor325 (BWV 83/5): 108.91
5. chor295 (BWV 335): 107.43
6. chor249 (BWV 260): 105.84
7. chor094 (BWV 47/5): 103.70
8. chor293 (BWV 12/7 & 69a/16): 102.36
9. chor273 (BWV 80/8): 101.78
10. chor270 (BWV 161/6): 101.12

## 6. Split mode

`--split-fermatas` evaluates nothing across a seam. In the free views, every
across column becomes 0 and the within numbers are unchanged; for example,
parallel_fifths falls to 16 and direct_fifth to 2365.

In the strict view, segments break at every seam, giving 13680 segments. The
totals become A 11287, B 58123, C 1281, for 70691 in all:

- **B grows:** every phrase is now judged as its own exercise, so the start,
  end and cadence refusals grow from 7203 to 32323.
- **C shrinks to pickup only.**
- **A is unchanged** (11287), because no breach is created or hidden by
  splitting.

## 7. Hand-checked examples

Each example was read against the pinned `**kern` file. Bars follow the score;
beat = beat in the bar. Pitches use C4 = middle C.

| # | Receipt | Score | Verdict |
|---|---|---|---|
| 1 | attack C, chor038 (BWV 115/6) bar 7 beat 1, A-T C4/F3 → F4/Bb3, P5→P5, across_fermata | The fermata chord (F, F, c, a) fills bar 6 beats 3-4; bar 7 opens the next phrase | **Phantom.** The fifths join two phrases across a breath. |
| 2 | attack C, chor078 (BWV 244/3) bar 6 beat 4, T-B D4/D3 → B3/B2, P8→P8, across_fermata | Fermata chord (D, d, f#, dd) on beat 3; beat 4 is the next phrase's upbeat | **Phantom.** |
| 3 | attack C, chor134 (BWV 301) bar 3 beat 3, T-B E3/A2 → A3/D3, P5→P5, across_fermata | Half-note fermata chord (AA, E, c#, a), then the new phrase begins on D | **Phantom.** |
| 3b | chor058 (BWV 174/5) bar 17 beat 4, A-T F#4/B3 → A4/D4, across_fermata | Fermata chord on beat 3 | **Phantom.** |
| 3c | chor006 bar 4: fermata chord, quarter rest, next phrase | The first run counted P8 A-B across the rest | **Removed** by rest slicing (no longer a hit). |
| 4 | strict A, chor049 (BWV 382) bar 3 beats 2→3, T-B C4/F3 → A3/D3, surface_consecutive = false | Tenor c-B (16ths)-A (8th, tied over the beat); bass F-E-D (8ths). Surface intervals: P5, A4, P4, P5 | **Beat-level fifths only**, filled in by passing motion. Breaches species 1 only if passing notes are ignored. |
| 5 | strict A, chor228 (BWV 286) bar 1 beats 3→4, A-T B4/E4 → A4/D4, surface_consecutive = false | The alto's held b moves to a on beat 3.5 (a 4th with tenor e); the tenor moves to d on beat 4 | **Staggered fifths** (beat grid only). The motion is offset by an eighth. |
| 6 | strict A, chor114 (BWV 419) bar 3 beat 4 → bar 4 beat 1, S-B B4/E3 → E4/A3, surface_consecutive = true | Outer voices move in contrary motion P12 → P5 | **Real** contrary-motion fifths (antiparallel). They are counted because species 1 forbids them. |
| 7 | attack A, chor169 (BWV 355) bar 15 beat 2, **S-B** B4/E3 → A4/D3 | The soprano B4 is held while the bass moves D-E (8th, beat 1.5) to D on beat 2, as the soprano falls to A4 | **Real surface consecutive fifths** between the outer voices. A bass eighth makes them; this is the only within-phrase S-B parallel fifth in the corpus. |
| 8 | attack A, chor083 (BWV 245/14) bar 1 beat 2, S-B C#5/F#3 (P5) → B4/E#3 (d5) | Both voices step down | **Real P5→d5**, the unequal fifth Fux allows. |
| 9 | attack A, chor001 (BWV 269) bar 8 beat 3, S-A C5/F#4 (d5, alto eighth on beat 2.5) → D5/G4 (P5) | Both voices step up | **Real d5→P5**, the kind Fux forbids, between upper voices. |

To see one receipt:

```
fux-harness bach --receipts --list parallel_fifths --pair S-B
```

## 8. Limitations

- **No repeat expansion.** Repeated sections are analysed once, as written.
- **Beat-grid sampling.** The beat and strict views see only the pitch
  sounding on each beat. This creates parallels that do not exist on the
  surface (examples 4 and 5; 375 of 404 strict-A parallels). The attack view
  and `surface_consecutive` are the controls.
- **Rests.** Rest onsets are slices, so no transition crosses a rest. Melodic
  moves are not measured across a rest.
- **Strict melodic rules are counted per pair.** A melodic leap is tested on
  the upper voice of each pair, so a soprano leap counts in up to 3 pairs.
  Strict parallel_perfect includes contrary-motion perfects.
- **One home key per chorale** (from `*k[]` and `*X:`). The leading-tone rule
  and the modal-gamut test do not follow modulation. Key-family splits use the
  labelled key; 48 chorales are modal or unlabelled.
- **Bucket A is an upper bound** (see section 4.2). The bucket rules are fixed
  and written in code (`strict_bucket`, `free_bucket`, with unit tests), not
  judged case by case.
- **Duplicate detection is exact.** Near-duplicates (one note changed) are not
  merged. Shared tunes are treated as distinct works.
- **Phrase seams come from fermatas only.** Phrase ends without a fermata are
  not seams.

## 9. Reproduction

```
data/fetch-bach.sh                      # fetch the pinned corpus, verify 370 sha256s
cargo run -p fux-harness -- bach        # text report (all/within/across, buckets, breakdowns)
cargo run -p fux-harness -- bach --json > docs/last-bach.json
cargo run -p fux-harness -- bach --split-fermatas
cargo run -p fux-harness -- bach --receipts [--view attack|beat|strict] [--bucket A|B|C] [--pair S-B] [--list RULE]
```

**Determinism.** Two runs of `bach --json` are byte-identical. The output
contains no timestamps, no map with unstable order and no floats in
`fux-core`. Hashes:

| Output | sha256 |
|---|---|
| `docs/last-bach.json` | `d204e503ab5eab6589be5efd558f95f29442bbe7bcc82cadbed326f75706e82b` |
| `bach --receipts` (105759 lines) | `320cb93c4479b708981eac647c74c58d45b969d4b88f224b2b768dd0f8e50a16` |
| `bach --split-fermatas --json` | `14dbf6c41f76df6624e0ec5f71effbe0924230211c301250471999eb1f652711` |

All three hashes were taken with rustc 1.100.1 on the pinned corpus.

### Receipt schema (`--receipts`, one JSON object per line)

| Field | Meaning |
|---|---|
| `chorale` | chorale number |
| `bwv` | BWV catalogue number |
| `view` | attack \| beat \| strict |
| `bucket` | A \| B \| C |
| `reason` | the bucket reason |
| `rule` | the rule that fired |
| `bar` | bar number |
| `beat_num`, `beat_den` | beat in the bar, as a reduced fraction |
| `kind` | pair \| melodic |
| `pair` | S-A … T-B, or the voice for melodic rules |
| `interval`, `from_interval` | intervals at and before the hit |
| `lower`, `upper` | pitches at the hit |
| `lower_from`, `upper_from` | pitches before the hit |
| `treatment` | dissonance treatment, or null |
| `surface_consecutive` | strict transitions only, else null |
| `across_fermata` | bool |
| `pickup` | bool |
| `duplicate_of` | canonical chorale number when this file is an identical copy, else null |
