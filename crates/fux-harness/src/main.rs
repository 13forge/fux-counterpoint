//! `cargo run -p fux-harness -- prove [--oracle DIR] [--json]`
//!
//! Deterministic: files are visited in sorted order, all math is integer,
//! rates are printed as exact fractions plus basis points, nothing depends on
//! the clock, the thread count or a random seed.
#![forbid(unsafe_code)]

mod bach;
mod fit;
mod mutate;

use fit::{agreement, fit_with, held_out, mode_index, predict, Fitter, Item, Prediction};
use fux_core::{check, lattice, CompileSpec, Interval, Pitch, Refusal, Rule, Species, Voice, Weights, FEATURES};
use fux_oracle::{parse_kern, OracleError};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const PINNED: &str = include_str!("../../../data/ORACLE_COMMIT");

/// Fux solutions that trip a hard rule, listed with the exact (rule, bar) pairs
/// they trip (bars 1-based). An exercise is excused only if EVERY refusal is
/// in its list; anything else still counts as a failure. The corpus carries no
/// error annotations, so each reason is our own reading of the data.
struct Exception {
    id: &'static str,
    trips: &'static [(Rule, u16)],
    why: &'static str,
}

use Rule::{BadSuspension as BS, ForbiddenLeap as FL, MidUnison as MU, ParallelPerfect as PP, VoiceCrossing as VC, VoiceOverlap as VO};

/// Species 4: (unbroken-ligature lines, those with no fifths on successive
/// upbeats, times Fux breaks the ligature). Unbroken = every downbeat between
/// the first and last note is tied from the upbeat before it.
fn ligature_counts(it: &Item) -> Option<(u64, u64, usize)> {
    if it.ex.species != Species::Fourth {
        return None;
    }
    let lat = it.lat.as_ref()?;
    let first = usize::from(it.ex.lead_rest);
    let last = (2 * it.ex.cf.len()).saturating_sub(2);
    let inner_down = |s: usize| s % 2 == 0 && s != first && s != last;
    let fifth = |s: usize, p: Pitch| {
        it.ex.cf.get(s / 2).is_some_and(|cf| {
            let v = Interval::between(cf, p).abs();
            v.is_perfect_consonance() && !v.is_octave_class()
        })
    };
    let unbroken = |s: usize, _: Option<Pitch>, p1: Option<Pitch>, cur: Pitch| !inner_down(s) || p1 == Some(cur);
    let no_fifths = |s: usize, p2: Option<Pitch>, p1: Option<Pitch>, cur: Pitch| {
        unbroken(s, p2, p1, cur) && !(s % 2 == 1 && s >= 2 && fifth(s, cur) && p2.is_some_and(|q| fifth(s - 2, q)))
    };
    let breaks = (0..it.sol.len()).filter(|j| inner_down(j + first) && j.checked_sub(1).and_then(|k| it.sol.get(k)) != it.sol.get(*j)).count();
    Some((lat.count_lines_where(unbroken), lat.count_lines_where(no_fifths), breaks))
}

const EXCEPTIONS: &[Exception] = &[
    Exception { id: "I/sp1/gap_014", trips: &[(VC, 4), (VC, 5), (VC, 6), (VC, 7), (VO, 5), (VO, 6), (VO, 7)], why: "the lower-voice line rises above the cantus in bars 4-7 (voices cross)" },
    Exception { id: "I/sp1/gap_021", trips: &[(VO, 2)], why: "the lower-voice line leaps past the cantus's previous note in bar 2 (overlap)" },
    Exception { id: "I/sp2/gap_036", trips: &[(PP, 5), (MU, 6)], why: "octaves on successive downbeats (bars 4-5); a unison on a weak beat (bar 6)" },
    Exception { id: "I/sp2/gap_037", trips: &[(VC, 5), (VO, 5), (VO, 6)], why: "the counterpoint crosses the cantus in bar 5 (crossing, overlap)" },
    Exception { id: "I/sp2/gap_039", trips: &[(VC, 5), (VC, 6), (VC, 7), (VO, 5), (VO, 6), (VO, 7), (MU, 7)], why: "the counterpoint crosses the cantus in bars 5-7; a unison on a weak beat (bar 7)" },
    Exception { id: "I/sp2/gap_040", trips: &[(PP, 6)], why: "fifths on successive downbeats (bar 6)" },
    Exception { id: "I/sp2/gap_041", trips: &[(FL, 12)], why: "a falling minor sixth in bar 12 (sp1 allows only the rising one; sp2 practice unverified)" },
    Exception { id: "I/sp4/gap_075", trips: &[(FL, 4), (VC, 6), (VO, 6)], why: "a falling minor sixth in bar 4; the counterpoint sits under the cantus in bar 6 (crossing, overlap)" },
    Exception { id: "I/sp4/gap_078", trips: &[(VC, 6), (VC, 7), (VO, 6), (VO, 7), (BS, 7)], why: "the counterpoint rises above the cantus in bars 6-7 and its tied second falls to a unison (crossing, overlap, suspension)" },
    Exception { id: "I/sp2/gap_042", trips: &[(MU, 6), (PP, 9), (FL, 9)], why: "a unison on a weak beat (bar 6); octaves on successive downbeats and a falling minor sixth (bar 9)" },
];

fn rate(n: usize, d: usize) -> String {
    let bps = n.saturating_mul(10_000).checked_div(d).unwrap_or(0);
    format!("{n}/{d} ({}.{:02}%)", bps / 100, bps % 100)
}

fn bps(n: usize, d: usize) -> usize {
    n.saturating_mul(10_000).checked_div(d).unwrap_or(0)
}

fn krn_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for part in ["I", "II", "III"] {
        for sp in 1..=5 {
            let dir = root.join(part).join(format!("sp{sp}"));
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            let mut files: Vec<PathBuf> =
                rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "krn")).collect();
            files.sort();
            for f in files {
                let stem = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                out.push((format!("{part}/sp{sp}/{stem}"), f));
            }
        }
    }
    out
}

fn name(p: &Pitch) -> String {
    let l = ["C", "D", "E", "F", "G", "A", "B"].get(usize::try_from(p.letter().index()).unwrap_or(0)).copied().unwrap_or("?");
    let a = match p.alter {
        1 => "#",
        -1 => "b",
        2 => "##",
        -2 => "bb",
        _ => "",
    };
    format!("{l}{a}{}", p.octave())
}

fn line(v: &Voice) -> String {
    v.notes().iter().map(name).collect::<Vec<_>>().join(" ")
}

fn refusal_text(r: &Refusal) -> String {
    let found = r.found.map(|i| String::from_utf8_lossy(&i.name()).into_owned()).unwrap_or_default();
    format!("bar {} {} {}", u32::from(r.at) + 1, r.rule.code(), found)
}

fn exception_for(id: &str, rs: &[Refusal]) -> Option<&'static Exception> {
    EXCEPTIONS.iter().find(|e| e.id == id && rs.iter().all(|r| e.trips.contains(&(r.rule, r.at.saturating_add(1)))))
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Note index -> 1-based bar.
fn bar_of(ex: &fux_core::Exercise, j: usize) -> usize {
    if ex.species != Species::First {
        (j + usize::from(ex.lead_rest)) / 2 + 1
    } else {
        j + 1
    }
}

#[derive(Default, Clone, Copy)]
struct Agg {
    n: usize,
    exact: usize,
    matches: usize,
    notes: usize,
    produced: usize,
    clean: usize,
}

fn aggregate(items: &[Item], preds: &[Prediction]) -> Agg {
    let mut a = Agg::default();
    for (it, p) in items.iter().zip(preds) {
        let (m, t, _) = agreement(p.pred.as_ref(), &it.sol);
        a.n += 1;
        a.matches += m;
        a.notes += t;
        if let Some(v) = &p.pred {
            a.produced += 1;
            if check(&it.ex, v).is_ok() {
                a.clean += 1;
            }
            if m == t {
                a.exact += 1;
            }
        }
    }
    a
}

struct Fitted {
    loo: Vec<Prediction>,
    lomo: Vec<Prediction>,
    insample: Vec<Prediction>,
    full: Weights,
}

fn fitted(items: &[Item], f: Fitter) -> Fitted {
    let loo = held_out(items, f, |i| i);
    let lomo = held_out(items, f, |i| items.get(i).map_or(0, |it| mode_index(it.ex.mode)));
    let all: Vec<&Item> = items.iter().collect();
    let full = fit_with(f, &all);
    let insample = items.iter().map(|it| Prediction { pred: predict(it, &full), weights: full }).collect();
    Fitted { loo, lomo, insample, full }
}

struct Report {
    label: &'static str,
    items: Vec<Item>,
    oracle: Vec<Result<(), Vec<Refusal>>>,
    base: Vec<Prediction>,
    coord: Fitted,
    perc: Fitted,
    mutation: mutate::MutStats,
}

fn weights_text(w: &Weights) -> String {
    FEATURES.iter().zip(w.0.iter()).map(|(f, v)| format!("{f}={v}")).collect::<Vec<_>>().join(" ")
}

fn build(label: &'static str, items: Vec<Item>) -> Report {
    let oracle = items.iter().map(|it| check(&it.ex, &it.sol).map(|_| ())).collect();
    let base = items.iter().map(|it| Prediction { pred: predict(it, &Weights::DEFAULT), weights: Weights::DEFAULT }).collect();
    let coord = fitted(&items, Fitter::Coord);
    let perc = fitted(&items, Fitter::Perceptron);
    let mutation = mutate::run(&items);
    Report { label, items, oracle, base, coord, perc, mutation }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("bach") {
        let mut root = PathBuf::from("data/bach-370");
        let mut o = bach::Options::default();
        let mut it = args.iter().skip(1);
        while let Some(a) = it.next() {
            match a.as_str() {
                "--json" => o.json = true,
                "--split-fermatas" => o.split = true,
                "--receipts" => o.receipts = true,
                "--corpus" => root = it.next().map(PathBuf::from).unwrap_or(root),
                "--list" => o.list = it.next().cloned(),
                "--pair" => o.pair = it.next().cloned(),
                "--bucket" => match it.next().and_then(|b| bach::Bucket::parse(b)) {
                    Some(b) => o.bucket = Some(b),
                    None => {
                        eprintln!("--bucket takes A, B or C");
                        return ExitCode::from(2);
                    }
                },
                "--view" => match it.next().and_then(|v| bach::View::parse(v)) {
                    Some(v) => o.view = Some(v),
                    None => {
                        eprintln!("--view takes attack, beat or strict");
                        return ExitCode::from(2);
                    }
                },
                other => {
                    eprintln!("unknown option {other}");
                    return ExitCode::from(2);
                }
            }
        }
        return match bach::run(&root, &o) {
            Ok(out) => {
                print!("{out}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::from(2)
            }
        };
    }
    if args.first().map(String::as_str) != Some("prove") {
        eprintln!("usage: fux-harness prove [--oracle DIR] [--json] | fux-harness bach [--corpus DIR] [--json] [--split-fermatas] [--view attack|beat|strict] [--bucket A|B|C] [--pair S-B] [--list RULE] [--receipts]");
        return ExitCode::from(2);
    }
    let mut root = PathBuf::from(std::env::var("FUX_ORACLE").unwrap_or_else(|_| "data/species".into()));
    let mut json = false;
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json = true,
            "--oracle" => root = it.next().map(PathBuf::from).unwrap_or(root),
            _ => {}
        }
    }
    let files = krn_files(&root);
    if files.is_empty() {
        eprintln!("no oracle files under {} (run data/fetch.sh first)", root.display());
        return ExitCode::from(2);
    }
    let (mut parsed, mut out_of_scope) = (0usize, 0usize);
    let mut parse_errors: Vec<(String, OracleError)> = Vec::new();
    let (mut s1, mut s2, mut s4): (Vec<Item>, Vec<Item>, Vec<Item>) = (Vec::new(), Vec::new(), Vec::new());
    for (id, path) in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            parse_errors.push((id.clone(), OracleError::MissingHeader("unreadable")));
            continue;
        };
        let k = match parse_kern(&text) {
            Ok(k) => k,
            Err(e) => {
                parse_errors.push((id.clone(), e));
                continue;
            }
        };
        parsed += 1;
        let Ok(ex) = k.to_exercise(id) else {
            out_of_scope += 1;
            continue;
        };
        let spec = CompileSpec { species: ex.species, mode: ex.mode, cf_part: ex.cf_part, lead_rest: ex.lead_rest, weights: Weights::DEFAULT };
        let lat = lattice(&ex.cf, &spec).ok();
        let sol = ex.solution.clone().unwrap_or_default();
        let item = Item { id: id.clone(), ex, sol, lat };
        match item.ex.species {
            Species::First => s1.push(item),
            Species::Second => s2.push(item),
            _ => s4.push(item),
        }
    }
    let reports = [build("species 1", s1), build("species 2", s2), build("species 4", s4)];
    let in_scope: usize = reports.iter().map(|r| r.items.len()).sum();
    let out = if json {
        render_json(&files, parsed, out_of_scope, in_scope, &parse_errors, &reports)
    } else {
        render_text(&files, parsed, out_of_scope, in_scope, &parse_errors, &reports)
    };
    print!("{out}");
    ExitCode::SUCCESS
}

struct Counts {
    raw: usize,
    excused: usize,
}

fn counts(r: &Report) -> Counts {
    let mut c = Counts { raw: 0, excused: 0 };
    for (it, o) in r.items.iter().zip(&r.oracle) {
        match o {
            Ok(()) => c.raw += 1,
            Err(rs) => {
                if exception_for(&it.id, rs).is_some() {
                    c.excused += 1;
                }
            }
        }
    }
    c
}

fn render_text(files: &[(String, PathBuf)], parsed: usize, oos: usize, in_scope: usize, perr: &[(String, OracleError)], reports: &[Report]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "fux-harness {} prove  (oracle MarkGotham/species @ {})", env!("CARGO_PKG_VERSION"), PINNED.trim());
    let _ = writeln!(s, "files {}  parsed {}  parse errors {}  out of scope {}  in scope {} (species 1: {}, species 2: {}, species 4: {})", files.len(), parsed, perr.len(), oos, in_scope, reports.first().map_or(0, |r| r.items.len()), reports.get(1).map_or(0, |r| r.items.len()), reports.get(2).map_or(0, |r| r.items.len()));
    for (id, e) in perr {
        let _ = writeln!(s, "  parse error {id}: {e:?}");
    }
    let _ = writeln!(s, "\nHEADLINE  (held-out = weights fitted on the other exercises, tested on the one left out)");
    let _ = writeln!(s, "{:<58}{:<24}{:<24}species 4", "", "species 1", "species 2");
    let cells = |f: &dyn Fn(&Report) -> String| reports.iter().map(f).collect::<Vec<_>>();
    let mut row = |label: &str, f: &dyn Fn(&Report) -> String| {
        let c = cells(f);
        let _ = writeln!(s, "{:<58}{:<24}{:<24}{}", label, c.first().cloned().unwrap_or_default(), c.get(1).cloned().unwrap_or_default(), c.get(2).cloned().unwrap_or_default());
    };
    row("A. coordinate descent (weights 0..9), as specified", &|_| String::new());
    row("EXACT match, leave-one-out (headline)", &|r| { let a = aggregate(&r.items, &r.coord.loo); rate(a.exact, a.n) });
    row("  per-note agreement, leave-one-out", &|r| { let a = aggregate(&r.items, &r.coord.loo); rate(a.matches, a.notes) });
    row("EXACT match, leave-one-mode-out (stricter)", &|r| { let a = aggregate(&r.items, &r.coord.lomo); rate(a.exact, a.n) });
    row("  per-note agreement, leave-one-mode-out", &|r| { let a = aggregate(&r.items, &r.coord.lomo); rate(a.matches, a.notes) });
    row("exact match, in-sample (fit on all, test on all)", &|r| { let a = aggregate(&r.items, &r.coord.insample); rate(a.exact, a.n) });
    row("  per-note agreement, in-sample", &|r| { let a = aggregate(&r.items, &r.coord.insample); rate(a.matches, a.notes) });
    row("B. averaged integer perceptron (added after seeing A)", &|_| String::new());
    row("EXACT match, leave-one-out", &|r| { let a = aggregate(&r.items, &r.perc.loo); rate(a.exact, a.n) });
    row("  per-note agreement, leave-one-out", &|r| { let a = aggregate(&r.items, &r.perc.loo); rate(a.matches, a.notes) });
    row("EXACT match, leave-one-mode-out (stricter)", &|r| { let a = aggregate(&r.items, &r.perc.lomo); rate(a.exact, a.n) });
    row("  per-note agreement, leave-one-mode-out", &|r| { let a = aggregate(&r.items, &r.perc.lomo); rate(a.matches, a.notes) });
    row("exact match, in-sample (fit on all, test on all)", &|r| { let a = aggregate(&r.items, &r.perc.insample); rate(a.exact, a.n) });
    row("  per-note agreement, in-sample", &|r| { let a = aggregate(&r.items, &r.perc.insample); rate(a.matches, a.notes) });
    row("untuned default weights", &|_| String::new());
    row("exact match", &|r| { let a = aggregate(&r.items, &r.base); rate(a.exact, a.n) });
    row("  per-note agreement", &|r| { let a = aggregate(&r.items, &r.base); rate(a.matches, a.notes) });
    row("generated lines with zero refusals (A and B held-out)", &|r| { let a = aggregate(&r.items, &r.coord.loo); let b = aggregate(&r.items, &r.perc.loo); format!("{} / {}", rate(a.clean, a.n), rate(b.clean, b.n)) });
    row("Fux solutions accepted by the checker, raw", &|r| rate(counts(r).raw, r.items.len()));
    row("  ... plus listed known exceptions", &|r| { let c = counts(r); rate(c.raw + c.excused, r.items.len()) });
    row("mutants refused (single-note, +-1/+-2 diatonic)", &|r| rate(r.mutation.refused, r.mutation.mutants));

    for r in reports {
        let _ = writeln!(s, "\n== {} per exercise (held-out prediction) ==", r.label);
        for (i, it) in r.items.iter().enumerate() {
            let o = r.oracle.get(i);
            let status = match o {
                Some(Ok(())) => "PASS".to_string(),
                Some(Err(rs)) => if exception_for(&it.id, rs).is_some() { "LISTED-EXCEPTION".into() } else { "REFUSED".into() },
                None => "?".into(),
            };
            let p = r.coord.loo.get(i);
            let pb = r.perc.loo.get(i);
            let (mb, _, _) = agreement(pb.and_then(|x| x.pred.as_ref()), &it.sol);
            let (m, t, first) = agreement(p.and_then(|x| x.pred.as_ref()), &it.sol);
            let div = first.map_or("none".to_string(), |j| format!("bar {}", bar_of(&it.ex, j)));
            let _ = writeln!(s, "  {:<14} fig {:<24} {:<10} cf {:<5} oracle {:<16} exact {:<3} notes {:>2}/{:<2} ({:>5} bps) first divergence {}  | perceptron notes {:>2}/{:<2}",
                it.id.rsplit('/').next().unwrap_or(""), it.ex.figure, format!("{:?}", it.ex.mode),
                if it.ex.cf_part == fux_core::CfPart::Upper { "upper" } else { "lower" },
                status, if m == t { "yes" } else { "no" }, m, t, bps(m, t), div, mb, t);
            let space = it.lat.as_ref().map_or("none".to_string(), |l| l.count_lines().to_string());
            let reach = it.lat.as_ref().is_some_and(|l| l.line_features(&it.sol).is_some());
            let _ = writeln!(s, "      legal lines for this cantus: {space}; Fux's line is one of them: {}", if reach { "yes" } else { "no (it breaks a hard rule)" });
            if let Some((unbroken, no_fifths, breaks)) = ligature_counts(it) {
                let _ = writeln!(s, "      unbroken-ligature lines: {unbroken}; of those, with no fifths on successive upbeats: {no_fifths}; Fux breaks the ligature {breaks} time(s)");
            }
            if let Some(Err(rs)) = o {
                for f in rs { let _ = writeln!(s, "      oracle trips: {}", refusal_text(f)); }
            }
            if let Some(Pred { pred: Some(g), .. }) = p.map(|x| Pred { pred: x.pred.as_ref() }) {
                if m != t {
                    let _ = writeln!(s, "      A held-out: {}", line(g));
                    let _ = writeln!(s, "      fux     : {}", line(&it.sol));
                }
            }
        }
        let _ = writeln!(s, "  A weights fitted on all {}: {}", r.items.len(), weights_text(&r.coord.full));
        let _ = writeln!(s, "  B weights fitted on all {}: {}", r.items.len(), weights_text(&r.perc.full));
        let _ = writeln!(s, "  default weights          : {}", weights_text(&Weights::DEFAULT));
    }

    let _ = writeln!(s, "\nKNOWN EXCEPTIONS (oracle solutions that trip a hard rule; reported, never silently passed)");
    for e in EXCEPTIONS {
        let codes: Vec<String> = e.trips.iter().map(|(r, b)| format!("{}@{}", r.code(), b)).collect();
        let _ = writeln!(s, "  {}  [{}]  {}", e.id, codes.join(","), e.why);
    }

    for r in reports {
        let m = &r.mutation;
        let _ = writeln!(s, "\n== mutation test, {} (clean oracle solutions only: {}) ==", r.label, m.bases);
        let _ = writeln!(s, "  mutants {}  refused {}  accepted {}", m.mutants, rate(m.refused, m.mutants), m.accepted.len());
        let by: Vec<String> = m.by_rule.iter().map(|(k, n)| format!("{}={n}", k.code())).collect();
        let _ = writeln!(s, "  refused by rule (a mutant can trip several): {}", by.join(" "));
        let sole: Vec<String> = m.sole_rule.iter().map(|(k, n)| format!("{}={n}", k.code())).collect();
        let _ = writeln!(s, "  refused by exactly one rule: {}", sole.join(" "));
        let na = m.accepted.len();
        let take = na.min(6);
        for k in 0..take {
            let a = m.accepted.get(k * na / take.max(1));
            if let Some(a) = a {
                let _ = writeln!(s, "  accepted sample {}/{}: {} note {} {} -> {} ({:+})", k + 1, na, a.id, a.note + 1, name(&a.from), name(&a.to), a.delta);
                let _ = writeln!(s, "      {}", line(&a.line));
            }
        }
    }
    s
}

struct Pred<'a> {
    pred: Option<&'a Voice>,
}

fn render_json(files: &[(String, PathBuf)], parsed: usize, oos: usize, in_scope: usize, perr: &[(String, OracleError)], reports: &[Report]) -> String {
    let mut s = String::new();
    let _ = write!(s, "{{\"version\":\"{}\",\"oracle_commit\":\"{}\",\"files\":{},\"parsed\":{},\"parse_errors\":{},\"out_of_scope\":{},\"in_scope\":{},", env!("CARGO_PKG_VERSION"), PINNED.trim(), files.len(), parsed, perr.len(), oos, in_scope);
    let agg = |a: &Agg| format!("{{\"exact\":{},\"of\":{},\"exact_bps\":{},\"note_matches\":{},\"notes\":{},\"note_bps\":{},\"produced\":{},\"zero_refusals\":{}}}", a.exact, a.n, bps(a.exact, a.n), a.matches, a.notes, bps(a.matches, a.notes), a.produced, a.clean);
    let w = |w: &Weights| format!("[{}]", w.0.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
    let _ = write!(s, "\"known_exceptions\":[{}],", EXCEPTIONS.iter().map(|e| format!("{{\"id\":\"{}\",\"trips\":[{}],\"why\":\"{}\"}}", e.id, e.trips.iter().map(|(r, b)| format!("\"{}@{}\"", r.code(), b)).collect::<Vec<_>>().join(","), esc(e.why))).collect::<Vec<_>>().join(","));
    let _ = write!(s, "\"species\":[");
    for (ri, r) in reports.iter().enumerate() {
        let c = counts(r);
        let _ = write!(s, "{}{{\"name\":\"{}\",\"n\":{},", if ri > 0 { "," } else { "" }, r.label, r.items.len());
        let _ = write!(s, "\"oracle_raw\":{{\"pass\":{},\"of\":{},\"bps\":{}}},\"oracle_with_exceptions\":{{\"pass\":{},\"of\":{},\"bps\":{}}},", c.raw, r.items.len(), bps(c.raw, r.items.len()), c.raw + c.excused, r.items.len(), bps(c.raw + c.excused, r.items.len()));
        let fj = |f: &Fitted| format!("{{\"loo\":{},\"leave_one_mode_out\":{},\"in_sample\":{},\"weights_all\":{}}}", agg(&aggregate(&r.items, &f.loo)), agg(&aggregate(&r.items, &f.lomo)), agg(&aggregate(&r.items, &f.insample)), w(&f.full));
        let _ = write!(s, "\"coordinate_descent\":{},\"perceptron\":{},\"untuned\":{},\"weights_default\":{},", fj(&r.coord), fj(&r.perc), agg(&aggregate(&r.items, &r.base)), w(&Weights::DEFAULT));
        let m = &r.mutation;
        let rules = |v: &[(Rule, usize)]| v.iter().map(|(k, n)| format!("\"{}\":{}", k.code(), n)).collect::<Vec<_>>().join(",");
        let _ = write!(s, "\"mutation\":{{\"bases\":{},\"mutants\":{},\"refused\":{},\"accepted\":{},\"refused_bps\":{},\"by_rule\":{{{}}},\"sole_rule\":{{{}}}}},", m.bases, m.mutants, m.refused, m.accepted.len(), bps(m.refused, m.mutants), rules(&m.by_rule), rules(&m.sole_rule));
        let _ = write!(s, "\"exercises\":[");
        for (i, it) in r.items.iter().enumerate() {
            let refs = match r.oracle.get(i) {
                Some(Err(v)) => v.iter().map(|f| format!("{{\"rule\":\"{}\",\"bar\":{}}}", f.rule.code(), u32::from(f.at) + 1)).collect::<Vec<_>>().join(","),
                _ => String::new(),
            };
            let excused = matches!(r.oracle.get(i), Some(Err(v)) if exception_for(&it.id, v).is_some());
            let p = r.coord.loo.get(i);
            let pp = r.perc.loo.get(i);
            let (mp, _, _) = agreement(pp.and_then(|x| x.pred.as_ref()), &it.sol);
            let (mm, t, first) = agreement(p.and_then(|x| x.pred.as_ref()), &it.sol);
            let fd = first.map_or("null".to_string(), |j| bar_of(&it.ex, j).to_string());
            let pl = p.and_then(|x| x.pred.as_ref()).map(line).unwrap_or_default();
            let _ = write!(s, "{}{{\"id\":\"{}\",\"figure\":\"{}\",\"mode\":\"{:?}\",\"oracle_refusals\":[{}],\"listed_exception\":{},\"legal_lines\":{},\"fux_line_legal\":{},\"loo_exact\":{},\"loo_notes\":{},\"of_notes\":{},\"first_divergence_bar\":{},\"loo_line\":\"{}\",\"fux_line\":\"{}\",\"perceptron_loo_notes\":{},\"perceptron_loo_exact\":{},\"loo_weights\":{},\"ligatures\":{}}}",
                if i > 0 { "," } else { "" }, esc(&it.id), esc(&it.ex.figure), it.ex.mode, refs, excused, it.lat.as_ref().map_or(0, |l| l.count_lines()), it.lat.as_ref().is_some_and(|l| l.line_features(&it.sol).is_some()), mm == t, mm, t, fd, pl, line(&it.sol), mp, mp == t, p.map_or("[]".to_string(), |x| w(&x.weights)),
                ligature_counts(it).map_or("null".to_string(), |(u, n, b)| format!("{{\"unbroken_lines\":{u},\"unbroken_without_upbeat_fifths\":{n},\"fux_breaks\":{b}}}")));
        }
        s.push_str("]}");
    }
    s.push_str("]}\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use fux_core::{CfPart, Exercise, Letter, Mode};

    /// The fitter must be able to recover a target that the cost family can express.
    #[test]
    fn perceptron_recovers_an_expressible_target() {
        let cf = Voice::new(
            [(Letter::D, 4), (Letter::F, 4), (Letter::E, 4), (Letter::D, 4), (Letter::G, 4), (Letter::F, 4), (Letter::A, 4), (Letter::G, 4), (Letter::F, 4), (Letter::E, 4), (Letter::D, 4)]
                .iter()
                .filter_map(|(l, o)| Pitch::new(*l, *o, 0))
                .collect(),
        );
        let spec = CompileSpec { species: Species::First, mode: Mode::Dorian, cf_part: fux_core::CfPart::Lower, lead_rest: true, weights: Weights::DEFAULT };
        let lat = lattice(&cf, &spec).expect("lattice");
        // A target that is not the default optimum: the best line under other weights.
        let mut other = Weights::DEFAULT;
        other.0[0] = 0; // repeats free
        other.0[9] = 6; // stay close to the cantus
        let target = lat.solve(&other).expect("solve");
        let ex = Exercise { id: "t".into(), figure: "t".into(), species: Species::First, mode: Mode::Dorian, cf_part: CfPart::Lower, lead_rest: true, cf, solution: Some(target.clone()) };
        let it = Item { id: "t".into(), ex, sol: target.clone(), lat: Some(lat) };
        let w = fit::perceptron(&[&it]);
        assert_eq!(predict(&it, &w), Some(target.clone()), "perceptron must reproduce an expressible target");
        assert!(check(&it.ex, &target).is_ok());
    }

    #[test]
    fn mutation_test_refuses_most_and_accepts_only_legal_lines() {
        let n = |l: Letter, o: i8, a: i8| Pitch::new(l, o, a).expect("pitch");
        use Letter::*;
        let cf = Voice::new(vec![n(D, 4, 0), n(F, 4, 0), n(E, 4, 0), n(D, 4, 0), n(G, 4, 0), n(F, 4, 0), n(A, 4, 0), n(G, 4, 0), n(F, 4, 0), n(E, 4, 0), n(D, 4, 0)]);
        let sol = Voice::new(vec![n(A, 4, 0), n(A, 4, 0), n(G, 4, 0), n(A, 4, 0), n(B, 4, 0), n(C, 5, 0), n(C, 5, 0), n(B, 4, 0), n(D, 5, 0), n(C, 5, 1), n(D, 5, 0)]);
        let ex = Exercise { id: "fig5".into(), figure: "5".into(), species: Species::First, mode: Mode::Dorian, cf_part: CfPart::Lower, lead_rest: true, cf, solution: Some(sol.clone()) };
        assert!(check(&ex, &sol).is_ok());
        let it = Item { id: "fig5".into(), ex, sol, lat: None };
        let st = mutate::run(&[it]);
        assert_eq!(st.bases, 1);
        assert_eq!(st.mutants, 44);
        assert!(st.refused * 10 >= st.mutants * 7, "refused {}", st.refused);
        assert_eq!(st.refused + st.accepted.len(), st.mutants);
    }
}
