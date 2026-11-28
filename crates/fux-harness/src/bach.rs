//! `fux-harness bach`: Fux's prohibitions measured on the 370 Bach chorales.
//! Primary reduction: a slice at every attack in any voice. Secondary: a slice
//! at every notated beat (for parallels hidden behind passing notes).

use crate::{esc, name};
use fux_core::free::{analyse, Basis, Finding, FreeRule, Tally, PAIRS, PAIR_NAMES, VOICE_NAMES};
use fux_core::Interval;
use fux_oracle::chorale::{parse_chorale, Chorale, ChoraleError, Placed, Reduction};
use std::fmt::Write as _;
use std::path::Path;

const COMMIT: &str = include_str!("../../../data/BACH_COMMIT");
const NR: usize = FreeRule::ALL.len();

struct Piece {
    id: String,
    bwv: String,
    grid: Vec<Placed>,
    findings: Vec<Finding>,
    tally: Tally,
    beat_findings: Vec<Finding>,
}

fn ridx(r: FreeRule) -> usize {
    FreeRule::ALL.iter().position(|x| *x == r).unwrap_or(0)
}

fn pidx(u: u8, l: u8) -> usize {
    PAIRS.iter().position(|p| *p == (u, l)).unwrap_or(0)
}

/// "x.xx" per 1000, integer math.
fn per1000(n: u64, d: u64) -> String {
    let v = n.saturating_mul(100_000).checked_div(d).unwrap_or(0);
    format!("{}.{:02}", v / 100, v % 100)
}

fn per1000_x100(n: u64, d: u64) -> u64 {
    n.saturating_mul(100_000).checked_div(d).unwrap_or(0)
}

#[derive(Default, Clone)]
struct Agg {
    total: [u64; NR],
    pairs: [[u64; 6]; NR],
    voices: [[u64; 4]; NR],
    chorales: [u64; NR],
    upper_leap: [[u64; 6]; NR],
    tally: Tally,
}

fn aggregate<'a>(pieces: impl Iterator<Item = (&'a [Finding], &'a Tally)>) -> Agg {
    let mut a = Agg::default();
    for (fs, t) in pieces {
        a.tally.add(t);
        let mut seen = [false; NR];
        for f in fs {
            let r = ridx(f.rule);
            if let Some(x) = a.total.get_mut(r) {
                *x += 1;
            }
            if let Some(s) = seen.get_mut(r) {
                *s = true;
            }
            if f.rule.basis() == Basis::MelodicMoves || f.rule.basis() == Basis::LeadingTones {
                if let Some(x) = a.voices.get_mut(r).and_then(|v| v.get_mut(usize::from(f.upper))) {
                    *x += 1;
                }
            } else {
                let p = pidx(f.upper, f.lower);
                if let Some(x) = a.pairs.get_mut(r).and_then(|v| v.get_mut(p)) {
                    *x += 1;
                }
                if f.upper_leaps {
                    if let Some(x) = a.upper_leap.get_mut(r).and_then(|v| v.get_mut(p)) {
                        *x += 1;
                    }
                }
            }
        }
        for (c, s) in a.chorales.iter_mut().zip(seen) {
            if s {
                *c += 1;
            }
        }
    }
    a
}

fn pair_den(t: &Tally, b: Basis) -> [u64; 6] {
    let src = match b {
        Basis::OnBeatPairSlices => t.on_beat_slices,
        Basis::OffBeatPairSlices => t.off_beat_slices,
        _ => t.transitions,
    };
    src.map(u64::from)
}

fn basis_den(t: &Tally, b: Basis) -> u64 {
    match b {
        Basis::MelodicMoves => t.melodic_moves.iter().map(|x| u64::from(*x)).sum(),
        Basis::LeadingTones => t.leading_tones.iter().map(|x| u64::from(*x)).sum(),
        _ => pair_den(t, b).iter().sum(),
    }
}

fn basis_name(b: Basis) -> &'static str {
    match b {
        Basis::PairTransitions => "pair transitions",
        Basis::OnBeatPairSlices => "on-beat pair slices",
        Basis::OffBeatPairSlices => "off-beat pair slices",
        Basis::MelodicMoves => "melodic moves",
        Basis::LeadingTones => "leading tones over tonic bass",
    }
}

fn iv(a: Option<fux_core::Pitch>, b: Option<fux_core::Pitch>) -> String {
    match (a, b) {
        (Some(hi), Some(lo)) => {
            let i = Interval::between(lo, hi).abs();
            let n = String::from_utf8_lossy(&i.name()).into_owned();
            // name() is the simple interval; show compound octave-class as P8.
            if n == "P1" && i.steps >= 7 { "P8".into() } else { n }
        }
        _ => "-".into(),
    }
}

fn pn(p: Option<fux_core::Pitch>) -> String {
    p.map_or("rest".into(), |p| name(&p))
}

fn place(p: Option<&Placed>) -> String {
    match p {
        Some(p) if p.offset == 0 => format!("bar {} beat {}", p.bar, p.beat),
        Some(p) => format!("bar {} beat {}+{}/128", p.bar, p.beat, p.offset),
        None => "?".into(),
    }
}

fn describe(pc: &Piece, f: &Finding) -> String {
    let at = place(pc.grid.get(usize::try_from(f.slice).unwrap_or(0)));
    let from_at = place(pc.grid.get(usize::try_from(f.from_slice).unwrap_or(0)));
    if f.upper == f.lower {
        let v = VOICE_NAMES.get(usize::from(f.upper)).copied().unwrap_or("?");
        format!("{} ({}) {} -> {}: {} {} -> {} ({})", pc.id, pc.bwv, from_at, at, v, pn(f.from[0]), pn(f.to[0]), iv(f.to[0], f.from[0]))
    } else {
        let pair = PAIR_NAMES.get(pidx(f.upper, f.lower)).copied().unwrap_or("?");
        let (u, l) = (VOICE_NAMES.get(usize::from(f.upper)).copied().unwrap_or("?"), VOICE_NAMES.get(usize::from(f.lower)).copied().unwrap_or("?"));
        format!(
            "{} ({}) {}: {} {} {}->{} / {} {}->{} ({} -> {})",
            pc.id, pc.bwv, at, pair, u, pn(f.from[0]), pn(f.to[0]), l, pn(f.from[1]), pn(f.to[1]), iv(f.from[0], f.from[1]), iv(f.to[0], f.to[1])
        )
    }
}

pub fn run(root: &Path, json: bool, list: Option<&str>) -> Result<String, String> {
    let dir = root.join("kern");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|_| format!("no corpus under {} (run data/fetch-bach.sh)", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "krn"))
        .collect();
    files.sort();
    let mut failed: Vec<(String, ChoraleError)> = Vec::new();
    let mut pieces: Vec<Piece> = Vec::new();
    for f in &files {
        let id = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let Ok(text) = std::fs::read_to_string(f) else {
            failed.push((id, ChoraleError::SpineCount(0)));
            continue;
        };
        let c: Chorale = match parse_chorale(&id, &text) {
            Ok(c) => c,
            Err(e) => {
                failed.push((id, e));
                continue;
            }
        };
        let grid = c.grid(Reduction::Attacks);
        let slices: Vec<_> = grid.iter().map(|p| p.slice).collect();
        let (findings, tally) = analyse(&slices, c.tonic);
        let bslices: Vec<_> = c.grid(Reduction::Beats).iter().map(|p| p.slice).collect();
        let (beat_findings, _) = analyse(&bslices, c.tonic);
        pieces.push(Piece { id: c.id, bwv: c.bwv, grid, findings, tally, beat_findings });
    }
    let agg = aggregate(pieces.iter().map(|p| (p.findings.as_slice(), &p.tally)));
    let beat_agg = aggregate(pieces.iter().map(|p| (p.beat_findings.as_slice(), &p.tally)));
    let slices: usize = pieces.iter().map(|p| p.grid.len()).sum();

    // Density of core prohibitions per chorale.
    let mut dens: Vec<(u64, u64, usize)> = pieces
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let n = p.findings.iter().filter(|f| f.rule.core()).count() as u64;
            let d: u64 = p.tally.transitions.iter().map(|x| u64::from(*x)).sum();
            (per1000_x100(n, d), n, i)
        })
        .collect();
    dens.sort_by(|a, b| b.0.cmp(&a.0).then(a.2.cmp(&b.2)));

    // Examples: the three most frequent core rules, spread over distinct chorales.
    let mut core_rank: Vec<(u64, FreeRule)> = FreeRule::ALL.iter().filter(|r| r.core()).map(|r| (agg.total.get(ridx(*r)).copied().unwrap_or(0), *r)).collect();
    core_rank.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut examples: Vec<(FreeRule, String)> = Vec::new();
    for (k, (_, r)) in core_rank.iter().take(3).enumerate() {
        let want = if k == 0 { 4 } else { 3 };
        let firsts: Vec<(usize, &Finding)> = pieces.iter().enumerate().filter_map(|(i, p)| p.findings.iter().find(|f| f.rule == *r).map(|f| (i, f))).collect();
        let n = firsts.len();
        for j in 0..want.min(n) {
            if let Some((i, f)) = firsts.get(j * n / want.min(n).max(1)) {
                if let Some(p) = pieces.get(*i) {
                    examples.push((*r, describe(p, f)));
                }
            }
        }
    }

    if let Some(code) = list {
        let mut s = String::new();
        for p in &pieces {
            for f in p.findings.iter().filter(|f| f.rule.code() == code) {
                let _ = writeln!(s, "{}", describe(p, f));
            }
        }
        return Ok(s);
    }
    let t = &agg.tally;
    let total_trans: u64 = t.transitions.iter().map(|x| u64::from(*x)).sum();
    let mut s = String::new();
    if json {
        let _ = write!(s, "{{\"corpus\":\"craigsapp/bach-370-chorales\",\"commit\":\"{}\",\"license\":\"CC BY-NC-SA 4.0\",\"files\":{},\"parsed\":{},\"failed\":[{}],", COMMIT.trim(), files.len(), pieces.len(), failed.iter().map(|(i, e)| format!("{{\"id\":\"{}\",\"error\":\"{}\"}}", i, esc(&format!("{e:?}")))).collect::<Vec<_>>().join(","));
        let _ = write!(s, "\"reduction\":\"attacks\",\"slices\":{},\"pair_transitions\":{:?},\"on_beat_pair_slices\":{:?},\"off_beat_pair_slices\":{:?},\"melodic_moves\":{:?},\"leading_tones\":{:?},", slices, t.transitions, t.on_beat_slices, t.off_beat_slices, t.melodic_moves, t.leading_tones);
        let _ = write!(s, "\"rules\":[");
        for (k, r) in FreeRule::ALL.iter().enumerate() {
            let i = ridx(*r);
            let tot = agg.total.get(i).copied().unwrap_or(0);
            let _ = write!(s, "{}{{\"rule\":\"{}\",\"basis\":\"{}\",\"total\":{},\"per1000_x100\":{},\"chorales\":{},\"by_pair\":{:?},\"by_voice\":{:?},\"upper_leaps_by_pair\":{:?},\"beat_grid_total\":{}}}",
                if k > 0 { "," } else { "" }, r.code(), basis_name(r.basis()), tot, per1000_x100(tot, basis_den(t, r.basis())), agg.chorales.get(i).copied().unwrap_or(0),
                agg.pairs.get(i).copied().unwrap_or_default(), agg.voices.get(i).copied().unwrap_or_default(), agg.upper_leap.get(i).copied().unwrap_or_default(), beat_agg.total.get(i).copied().unwrap_or(0));
        }
        let _ = write!(s, "],\"top10_core_density\":[{}],", dens.iter().take(10).filter_map(|(d, n, i)| pieces.get(*i).map(|p| format!("{{\"id\":\"{}\",\"bwv\":\"{}\",\"core\":{},\"per1000_x100\":{}}}", p.id, esc(&p.bwv), n, d))).collect::<Vec<_>>().join(","));
        let _ = writeln!(s, "\"examples\":[{}]}}", examples.iter().map(|(r, e)| format!("{{\"rule\":\"{}\",\"where\":\"{}\"}}", r.code(), esc(e))).collect::<Vec<_>>().join(","));
        return Ok(s);
    }
    let _ = writeln!(s, "fux-harness bach  (craigsapp/bach-370-chorales @ {}, CC BY-NC-SA 4.0)", COMMIT.trim());
    let _ = writeln!(s, "files {}  parsed {}  failed {}", files.len(), pieces.len(), failed.len());
    for (i, e) in &failed {
        let _ = writeln!(s, "  failed {i}: {e:?}");
    }
    let _ = writeln!(s, "reduction: a slice at every attack in any voice; each voice's sounding pitch there. {} slices, {} voice-pair transitions", slices, total_trans);
    let _ = writeln!(s, "  (transition = consecutive slices where both voices sound and at least one attacks; 'moves' = pitch changes)");
    let _ = writeln!(s, "\nRULE                                  total  per 1000 (basis)                      chorales>=1   S-B   inner   S-B/1000  inner/1000  beat-grid");
    for r in FreeRule::ALL {
        let i = ridx(r);
        let tot = agg.total.get(i).copied().unwrap_or(0);
        let b = r.basis();
        let (sb, inner, sbr, inr) = if matches!(b, Basis::MelodicMoves | Basis::LeadingTones) {
            let v = agg.voices.get(i).copied().unwrap_or_default();
            let outer = v[0] + v[3];
            (outer, v[1] + v[2], String::new(), String::new())
        } else {
            let pv = agg.pairs.get(i).copied().unwrap_or_default();
            let den = pair_den(t, b);
            let inner: u64 = pv.iter().enumerate().filter(|(k, _)| *k != 2).map(|(_, x)| *x).sum();
            let inner_den: u64 = den.iter().enumerate().filter(|(k, _)| *k != 2).map(|(_, x)| *x).sum();
            (pv[2], inner, per1000(pv[2], den[2]), per1000(inner, inner_den))
        };
        let _ = writeln!(s, "{:<36}{:>7}  {:>7} per 1000 {:<26}{:>6}    {:>6}  {:>6}   {:>8}  {:>9}  {:>8}",
            r.code(), tot, per1000(tot, basis_den(t, b)), basis_name(b), agg.chorales.get(i).copied().unwrap_or(0), sb, inner, sbr, inr, beat_agg.total.get(i).copied().unwrap_or(0));
    }
    let _ = writeln!(s, "  (melodic and leading-tone rows: 'S-B' column = soprano+bass lines, 'inner' = alto+tenor)");
    let _ = writeln!(s, "\nby pair (S-A S-T S-B A-T A-B T-B):");
    for r in FreeRule::ALL.iter().filter(|r| !matches!(r.basis(), Basis::MelodicMoves | Basis::LeadingTones)) {
        let i = ridx(*r);
        let _ = writeln!(s, "  {:<36} {:?}", r.code(), agg.pairs.get(i).copied().unwrap_or_default());
    }
    for r in [FreeRule::DirectFifth, FreeRule::DirectOctave] {
        let i = ridx(r);
        let ul = agg.upper_leap.get(i).copied().unwrap_or_default();
        let pv = agg.pairs.get(i).copied().unwrap_or_default();
        let _ = writeln!(s, "  {} with the upper voice leaping: all pairs {} of {}, outer S-B {} of {}", r.code(), ul.iter().sum::<u64>(), pv.iter().sum::<u64>(), ul[2], pv[2]);
    }
    let _ = writeln!(s, "by voice (S A T B) for melodic rules:");
    for r in FreeRule::ALL.iter().filter(|r| matches!(r.basis(), Basis::MelodicMoves | Basis::LeadingTones)) {
        let i = ridx(*r);
        let _ = writeln!(s, "  {:<36} {:?}", r.code(), agg.voices.get(i).copied().unwrap_or_default());
    }
    let _ = writeln!(s, "  melodic moves per voice {:?}; leading tones over a tonic bass per voice {:?}", t.melodic_moves, t.leading_tones);
    let _ = writeln!(s, "\nTOP 10 chorales by core-prohibition density (parallels, antiparallels, directs, crossing, overlap, melodic tritone/aug/dim per 1000 pair transitions):");
    for (d, n, i) in dens.iter().take(10) {
        if let Some(p) = pieces.get(*i) {
            let _ = writeln!(s, "  {:<8} {:<14} {:>3} hits  {}.{:02} per 1000", p.id, p.bwv, n, d / 100, d % 100);
        }
    }
    let _ = writeln!(s, "\nEXAMPLES (three most frequent core rules, spread across chorales):");
    for (r, e) in &examples {
        let _ = writeln!(s, "  [{}] {}", r.code(), e);
    }
    let _ = writeln!(s, "\nNEAR-ZERO (core rules under 0.10 per 1000 of their basis):");
    for r in FreeRule::ALL.iter().filter(|r| r.core()) {
        let i = ridx(*r);
        let tot = agg.total.get(i).copied().unwrap_or(0);
        if per1000_x100(tot, basis_den(t, r.basis())) < 10 {
            let _ = writeln!(s, "  {:<28} {} total ({} per 1000 {})", r.code(), tot, per1000(tot, basis_den(t, r.basis())), basis_name(r.basis()));
        }
    }
    Ok(s)
}
