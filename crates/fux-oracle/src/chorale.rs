//! Four-voice Bach chorale reader (Humdrum **kern, craigsapp/bach-370-chorales)
//! and the note-against-note reductions used to test Fux's prohibitions.
//!
//! Handles: four **kern spines (any order, labelled *Isoprn/*Ialto/*Itenor/*Ibass),
//! durations 0 (breve), 1..32 with dots, rests, ties ([ _ ]), fermatas, beams,
//! slurs, editorial marks, meter (*M) and key (*G:, *a:, *g:dor ...).
//! Does NOT expand repeat/expansion lists (*>[A,A,B]): music is read once,
//! in file order. Accidentals in **kern are absolute, so key signatures are
//! not needed to spell pitches.

use fux_core::free::GridSlice;
use fux_core::{Letter, Pitch};

/// Ticks per whole note (32nd = 4, dotted 32nd = 6, breve = 256).
pub const WHOLE: u32 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChNote {
    pub start: u32,
    pub dur: u32,
    pub pitch: Pitch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChoraleError {
    SpineCount(usize),
    BadToken { line: usize, token: String },
    BadDuration { line: usize, token: String },
    Misaligned { line: usize },
    TieWithoutNote { line: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chorale {
    pub id: String,
    pub bwv: String,
    pub title: String,
    /// Voices in order soprano, alto, tenor, bass.
    pub voices: [Vec<ChNote>; 4],
    /// (tick, measure number) at each numbered barline (measure N starts there).
    pub bars: Vec<(u32, i32)>,
    /// (tick, numerator, denominator).
    pub meters: Vec<(u32, u32, u32)>,
    pub tonic: Option<(Letter, i8)>,
    pub end: u32,
}

fn letter_of(c: char) -> Option<Letter> {
    Some(match c.to_ascii_lowercase() {
        'c' => Letter::C,
        'd' => Letter::D,
        'e' => Letter::E,
        'f' => Letter::F,
        'g' => Letter::G,
        'a' => Letter::A,
        'b' => Letter::B,
        _ => return None,
    })
}

enum Tok {
    Rest(u32),
    Note { dur: u32, pitch: Pitch, tie_cont: bool },
}

fn duration(t: &str) -> Option<(u32, usize)> {
    let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    let n: u32 = digits.parse().ok()?;
    let base = if n == 0 { WHOLE * 2 } else if WHOLE % n == 0 { WHOLE / n } else { return None };
    let dots = t.get(digits.len()..)?.chars().take_while(|c| *c == '.').count();
    let mut dur = base;
    let mut add = base;
    for _ in 0..dots {
        if add % 2 != 0 {
            return None;
        }
        add /= 2;
        dur += add;
    }
    Some((dur, digits.len() + dots))
}

fn token(t: &str) -> Result<Tok, bool> {
    // Err(true) = bad duration, Err(false) = bad token.
    let tie_cont = t.contains('_') || t.contains(']');
    let clean: String = t.chars().filter(|c| !matches!(c, '[' | ']' | '_' | '(' | ')' | 'L' | 'J' | 'k' | 'K' | ';' | 'X' | 'x' | 'y' | '\'')).collect();
    let (dur, used) = duration(&clean).ok_or(true)?;
    let rest = clean.get(used..).ok_or(false)?;
    if rest.starts_with('r') {
        return Ok(Tok::Rest(dur));
    }
    let first = rest.chars().next().ok_or(false)?;
    let letter = letter_of(first).ok_or(false)?;
    let count = rest.chars().take_while(|c| *c == first).count();
    let count = i8::try_from(count).map_err(|_| false)?;
    let octave = if first.is_ascii_lowercase() { 3 + count } else { 4 - count };
    let mut alter = 0i8;
    for c in rest.chars().skip(usize::try_from(count).map_err(|_| false)?) {
        match c {
            '#' => alter += 1,
            '-' => alter -= 1,
            'n' => {}
            _ => return Err(false),
        }
    }
    let pitch = Pitch::new(letter, octave, alter).ok_or(false)?;
    Ok(Tok::Note { dur, pitch, tie_cont })
}

fn tonic_of(tok: &str) -> Option<(Letter, i8)> {
    let body = tok.strip_prefix('*')?;
    let (key, _) = body.split_once(':')?;
    let mut ch = key.chars();
    let letter = letter_of(ch.next()?)?;
    let mut alter = 0i8;
    for c in ch {
        match c {
            '#' => alter += 1,
            '-' => alter -= 1,
            _ => return None,
        }
    }
    Some((letter, alter))
}

pub fn parse_chorale(id: &str, text: &str) -> Result<Chorale, ChoraleError> {
    let mut bwv = String::new();
    let mut title = String::new();
    let mut order: Vec<usize> = Vec::new(); // spine -> voice index
    let mut voices: [Vec<ChNote>; 4] = Default::default();
    let mut cursor: Vec<u32> = Vec::new();
    let mut bars = Vec::new();
    let mut meters = Vec::new();
    let mut tonic = None;
    let mut spines = 0usize;
    for (ln0, line) in text.lines().enumerate() {
        let ln = ln0 + 1;
        if let Some(v) = line.strip_prefix("!!!SCT:") {
            bwv = v.trim().to_string();
            continue;
        }
        if let Some(v) = line.strip_prefix("!!!OTL@@DE:").or_else(|| line.strip_prefix("!!!OTL:")) {
            title = v.trim().to_string();
            continue;
        }
        if line.is_empty() || line.starts_with('!') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if line.starts_with("**") {
            spines = cols.len();
            if spines != 4 || cols.iter().any(|c| *c != "**kern") {
                return Err(ChoraleError::SpineCount(cols.len()));
            }
            order = vec![3, 2, 1, 0]; // default: bass, tenor, alto, soprano
            cursor = vec![0; 4];
            continue;
        }
        if cols.len() != spines {
            return Err(ChoraleError::SpineCount(cols.len()));
        }
        if line.starts_with('*') {
            for (k, c) in cols.iter().enumerate() {
                let v = match *c {
                    "*Isoprn" => Some(0),
                    "*Ialto" => Some(1),
                    "*Itenor" => Some(2),
                    "*Ibass" => Some(3),
                    _ => None,
                };
                if let (Some(v), Some(slot)) = (v, order.get_mut(k)) {
                    *slot = v;
                }
            }
            let t = cursor.iter().copied().max().unwrap_or(0);
            if let Some(m) = cols.first().and_then(|c| c.strip_prefix("*M")) {
                if let Some((a, b)) = m.split_once('/') {
                    if let (Ok(a), Ok(b)) = (a.parse(), b.parse()) {
                        meters.push((t, a, b));
                    }
                }
            }
            if let Some(k) = cols.first().and_then(|c| tonic_of(c)) {
                tonic.get_or_insert(k);
            }
            continue;
        }
        if line.starts_with('=') {
            let t = cursor.iter().copied().max().unwrap_or(0);
            let num: String = cols.first().map(|c| c.trim_start_matches('=').chars().take_while(char::is_ascii_digit).collect()).unwrap_or_default();
            if let Ok(n) = num.parse::<i32>() {
                bars.push((t, n));
            }
            continue;
        }
        // Data line: all non-null tokens must start at the same tick.
        let mut start: Option<u32> = None;
        for (k, c) in cols.iter().enumerate() {
            if *c == "." {
                continue;
            }
            let at = cursor.get(k).copied().unwrap_or(0);
            if start.is_some_and(|s| s != at) {
                return Err(ChoraleError::Misaligned { line: ln });
            }
            start = Some(at);
            let v = order.get(k).copied().unwrap_or(0);
            let voice = voices.get_mut(v).ok_or(ChoraleError::Misaligned { line: ln })?;
            let dur = match token(c) {
                Ok(Tok::Rest(d)) => d,
                Ok(Tok::Note { dur, pitch, tie_cont }) => {
                    if tie_cont {
                        match voice.last_mut() {
                            Some(n) if n.pitch == pitch && n.start + n.dur == at => n.dur += dur,
                            _ => return Err(ChoraleError::TieWithoutNote { line: ln }),
                        }
                    } else {
                        voice.push(ChNote { start: at, dur, pitch });
                    }
                    dur
                }
                Err(true) => return Err(ChoraleError::BadDuration { line: ln, token: (*c).to_string() }),
                Err(false) => return Err(ChoraleError::BadToken { line: ln, token: (*c).to_string() }),
            };
            if let Some(cur) = cursor.get_mut(k) {
                *cur = at + dur;
            }
        }
    }
    let end = cursor.iter().copied().max().unwrap_or(0);
    Ok(Chorale { id: id.to_string(), bwv, title, voices, bars, meters, tonic, end })
}

/// A grid slice plus where it sits in the score (for citations).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub tick: u32,
    pub bar: i32,
    /// 1-based beat, and ticks past that beat (0 = on the beat).
    pub beat: u32,
    pub offset: u32,
    pub slice: GridSlice,
}

/// Which time points become slices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reduction {
    /// Every attack in any voice ("salami slicing").
    Attacks,
    /// Every beat onset of the notated meter (quarter in 4/4 and 3/4, half in 3/2).
    Beats,
}

impl Chorale {
    fn meter_at(&self, tick: u32) -> (u32, u32) {
        let mut m = (4, 4);
        for (t, a, b) in &self.meters {
            if *t <= tick {
                m = (*a, *b);
            }
        }
        m
    }
    fn beat_ticks(&self, tick: u32) -> u32 {
        let (_, den) = self.meter_at(tick);
        (WHOLE / den.max(1)).max(1)
    }
    /// (bar number, measure start tick as i64).
    fn bar_at(&self, tick: u32) -> (i32, i64) {
        match self.bars.iter().rev().find(|(t, _)| *t <= tick) {
            Some((t, n)) => (*n, i64::from(*t)),
            None => {
                let (num, den) = self.meter_at(tick);
                let len = i64::from(num * (WHOLE / den.max(1)));
                let first = self.bars.first().map_or(0, |(t, _)| i64::from(*t));
                (self.bars.first().map_or(1, |(_, n)| n - 1), first - len)
            }
        }
    }
    fn sounding(&self, v: usize, tick: u32) -> Option<(Pitch, bool)> {
        let notes = self.voices.get(v)?;
        // notes are in start order; binary search for the last start <= tick.
        let idx = notes.partition_point(|n| n.start <= tick);
        let n = notes.get(idx.checked_sub(1)?)?;
        (tick < n.start + n.dur).then_some((n.pitch, n.start == tick))
    }
    pub fn grid(&self, r: Reduction) -> Vec<Placed> {
        let mut ticks: Vec<u32> = match r {
            Reduction::Attacks => self.voices.iter().flat_map(|v| v.iter().map(|n| n.start)).collect(),
            Reduction::Beats => {
                let mut out = Vec::new();
                let mut t = 0u32;
                while t < self.end {
                    let (_, ms) = self.bar_at(t);
                    let b = i64::from(self.beat_ticks(t));
                    let off = (i64::from(t) - ms).rem_euclid(b);
                    if off == 0 {
                        out.push(t);
                    }
                    t += 1;
                }
                out
            }
        };
        ticks.sort_unstable();
        ticks.dedup();
        ticks
            .into_iter()
            .map(|tick| {
                let (bar, ms) = self.bar_at(tick);
                let b = i64::from(self.beat_ticks(tick));
                let rel = i64::from(tick) - ms;
                let beat = u32::try_from(rel.div_euclid(b) + 1).unwrap_or(0);
                let offset = u32::try_from(rel.rem_euclid(b)).unwrap_or(0);
                let mut slice = GridSlice { on_beat: offset == 0, ..GridSlice::default() };
                for v in 0..4 {
                    if let Some((p, a)) = self.sounding(v, tick) {
                        if let Some(s) = slice.pitch.get_mut(v) {
                            *s = Some(p);
                        }
                        if let Some(s) = slice.attack.get_mut(v) {
                            *s = a;
                        }
                    }
                }
                Placed { tick, bar, beat, offset, slice }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINI: &str = "!!!SCT: BWV 0\n**kern\t**kern\t**kern\t**kern\n*Ibass\t*Itenor\t*Ialto\t*Isoprn\n*G:\t*G:\t*G:\t*G:\n*M4/4\t*M4/4\t*M4/4\t*M4/4\n4GG\t4B\t4d\t4g\n=1\t=1\t=1\t=1\n4G\t4B\t[4d\t2g\n4E\t8cL\t4d]\t.\n.\t8BJ\t.\t.\n2D;\t2r\t2f#;\t2a;\n==\t==\t==\t==\n*-\t*-\t*-\t*-\n";

    #[test]
    fn parses_ties_rests_and_pickup() {
        let c = parse_chorale("mini", MINI).expect("parses");
        assert_eq!(c.bwv, "BWV 0");
        assert_eq!(c.tonic, Some((Letter::G, 0)));
        // alto: d (pickup), d tied over two quarters, f#
        assert_eq!(c.voices[1].len(), 3);
        assert_eq!(c.voices[1].get(1).map(|n| n.dur), Some(WHOLE / 2));
        let g = c.grid(Reduction::Attacks);
        // pickup at tick 0 is bar 0 beat 4 of a 4/4 measure
        assert_eq!(g.first().map(|p| (p.bar, p.beat, p.offset)), Some((0, 4, 0)));
        // tenor's 8B is an offbeat slice
        assert!(g.iter().any(|p| p.bar == 1 && p.beat == 2 && p.offset == WHOLE / 8));
        // tenor rests in the last half bar
        assert_eq!(g.last().map(|p| p.slice.pitch[2]), Some(None));
        // alto tie: no attack on beat 2
        let b2 = g.iter().find(|p| p.bar == 1 && p.beat == 2 && p.offset == 0).expect("beat 2");
        assert!(!b2.slice.attack[1]);
    }
}
