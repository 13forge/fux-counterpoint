//! Reader for the MarkGotham/species corpus (Humdrum **kern, the corpus's
//! version of record). Two-voice species 1, 2 and 4 files become `Exercise`s;
//! other files are parsed for metadata and reported as out of scope.
#![forbid(unsafe_code)]

pub mod chorale;

use fux_core::{CfPart, Exercise, Letter, Mode, Pitch, Species, Voice};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OracleError {
    MissingHeader(&'static str),
    BadToken { line: usize, token: String },
    SpineCount(usize),
    Unsupported(&'static str),
}

/// Metadata from the `!!!OPR:` line, e.g.
/// `Gradus ad Parnassum Exercise; Fig. 5; Species: 1; Modal final: d; Cantus firmus: Lower`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernMeta {
    pub figure: String,
    pub species: Vec<u8>,
    pub mode: Mode,
    pub cf: String,
}

/// One `**kern` spine: its `*partN` number and its notes (duration, pitch).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Spine {
    pub part: u8,
    pub notes: Vec<(u16, Pitch)>,
    /// First event was a rest (species 2 opens with a half rest).
    pub lead_rest: bool,
    pub lead_rest_dur: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KernScore {
    pub meta: KernMeta,
    pub spines: Vec<Spine>,
}

fn field<'a>(opr: &'a str, key: &str) -> Option<&'a str> {
    opr.split(';').map(str::trim).find_map(|f| f.strip_prefix(key)).map(str::trim)
}

fn parse_meta(opr: &str) -> Result<KernMeta, OracleError> {
    let figure = field(opr, "Fig.").ok_or(OracleError::MissingHeader("Fig."))?.to_string();
    let species = field(opr, "Species:")
        .ok_or(OracleError::MissingHeader("Species:"))?
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|d| d.parse().ok())
        .collect();
    let mode = field(opr, "Modal final:")
        .and_then(|m| m.chars().next())
        .and_then(Mode::from_final)
        .ok_or(OracleError::MissingHeader("Modal final:"))?;
    let cf = field(opr, "Cantus firmus:").ok_or(OracleError::MissingHeader("Cantus firmus:"))?.to_string();
    Ok(KernMeta { figure, species, mode, cf })
}

/// Parse one kern note token (`1cc#X`, `2.D-`, `[4e`...). Rests return None.
pub fn parse_note(tok: &str) -> Option<Option<(u16, Pitch)>> {
    let t = tok.trim_matches(|c| matches!(c, '[' | ']' | '_' | '(' | ')' | '{' | '}'));
    if t.contains('r') {
        return Some(None);
    }
    let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
    let dur: u16 = digits.parse().ok()?;
    let rest = t.get(digits.len()..)?;
    let rest = rest.trim_start_matches('.');
    let first = rest.chars().next()?;
    let count = rest.chars().take_while(|c| *c == first).count();
    let letter = match first.to_ascii_lowercase() {
        'c' => Letter::C,
        'd' => Letter::D,
        'e' => Letter::E,
        'f' => Letter::F,
        'g' => Letter::G,
        'a' => Letter::A,
        'b' => Letter::B,
        _ => return None,
    };
    let count = i8::try_from(count).ok()?;
    let octave = if first.is_ascii_lowercase() { 3 + count } else { 4 - count };
    let mut alter = 0i8;
    for c in rest.chars().skip(usize::try_from(count).ok()?) {
        match c {
            '#' => alter += 1,
            '-' => alter -= 1,
            'n' | 'X' | 'x' | 'y' | 'L' | 'J' | ';' | '\'' => {}
            _ => return None,
        }
    }
    Some(Some((dur, Pitch::new(letter, octave, alter)?)))
}

pub fn parse_kern(text: &str) -> Result<KernScore, OracleError> {
    let mut meta = None;
    let mut spines: Vec<Spine> = Vec::new();
    for (ln, line) in text.lines().enumerate() {
        if let Some(opr) = line.strip_prefix("!!!OPR:") {
            meta = Some(parse_meta(opr)?);
            continue;
        }
        if line.is_empty() || line.starts_with('!') || line.starts_with('=') {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if line.starts_with("**") {
            if cols.iter().any(|c| *c != "**kern") {
                return Err(OracleError::Unsupported("non-kern spine"));
            }
            spines = vec![Spine::default(); cols.len()];
            continue;
        }
        if cols.len() != spines.len() {
            return Err(OracleError::SpineCount(cols.len()));
        }
        if line.starts_with('*') {
            for (s, c) in spines.iter_mut().zip(&cols) {
                if let Some(n) = c.strip_prefix("*part").and_then(|n| n.parse().ok()) {
                    s.part = n;
                }
            }
            continue;
        }
        for (s, c) in spines.iter_mut().zip(&cols) {
            if *c == "." {
                continue;
            }
            match parse_note(c) {
                Some(Some(n)) => s.notes.push(n),
                Some(None) => {
                    if s.notes.is_empty() {
                        s.lead_rest = true;
                        s.lead_rest_dur = c.trim_start_matches(|ch: char| !ch.is_ascii_digit()).chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
                    }
                }
                None => return Err(OracleError::BadToken { line: ln + 1, token: (*c).to_string() }),
            }
        }
    }
    let meta = meta.ok_or(OracleError::MissingHeader("!!!OPR"))?;
    Ok(KernScore { meta, spines })
}

impl KernScore {
    /// Two-voice species 1 or 2: the cantus and Fux's counterpoint as `Voice`s.
    pub fn to_exercise(&self, id: &str) -> Result<Exercise, OracleError> {
        let species = match self.meta.species.as_slice() {
            [1] => Species::First,
            [2] => Species::Second,
            [4] => Species::Fourth,
            _ => return Err(OracleError::Unsupported("species other than 1, 2 or 4")),
        };
        if self.spines.len() != 2 {
            return Err(OracleError::Unsupported("more than two voices"));
        }
        let cf_part = match self.meta.cf.as_str() {
            "Upper" => CfPart::Upper,
            "Lower" => CfPart::Lower,
            _ => return Err(OracleError::MissingHeader("Cantus firmus: Upper|Lower")),
        };
        // In two voices, part 1 is the upper voice, part 2 the lower.
        let want_cf = if cf_part == CfPart::Upper { 1 } else { 2 };
        let find = |is_cf: bool| {
            self.spines.iter().find(|s| (s.part == want_cf) == is_cf).ok_or(OracleError::MissingHeader("*partN"))
        };
        let (cf_s, cp_s) = (find(true)?, find(false)?);
        if cf_s.notes.iter().any(|(d, _)| *d != 1) || cf_s.lead_rest {
            return Err(OracleError::Unsupported("cantus is not all whole notes"));
        }
        let n = cf_s.notes.len();
        match species {
            Species::First => {
                if cp_s.lead_rest || cp_s.notes.iter().any(|(d, _)| *d != 1) {
                    return Err(OracleError::Unsupported("non-whole notes in species 1"));
                }
            }
            _ => {
                // Half rest, then half notes, then one closing whole note. Each
                // half of a species-4 tie is its own token, so a tie reads as
                // the same pitch twice.
                let (body, tail) = cp_s.notes.split_at(cp_s.notes.len().saturating_sub(1));
                let rest_ok = !cp_s.lead_rest || cp_s.lead_rest_dur == 2;
                let ok = n >= 3
                    && rest_ok
                    && body.iter().all(|(d, _)| *d == 2)
                    && tail.first().is_some_and(|(d, _)| *d == 1)
                    && cp_s.notes.len() == 2 * n - 1 - usize::from(cp_s.lead_rest);
                if !ok {
                    return Err(OracleError::Unsupported("rhythm is not [rest] + halves + whole"));
                }
            }
        }
        Ok(Exercise {
            id: id.to_string(),
            figure: self.meta.figure.clone(),
            species,
            mode: self.meta.mode,
            cf_part,
            lead_rest: cp_s.lead_rest,
            cf: Voice::new(cf_s.notes.iter().map(|(_, p)| *p).collect()),
            solution: Some(Voice::new(cp_s.notes.iter().map(|(_, p)| *p).collect())),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIG5: &str = "!!!OPR: Gradus ad Parnassum Exercise; Fig. 5; Species: 1; Modal final: d; Cantus firmus: Lower\n**kern\t**kern\n*part2\t*part1\n=1\t=1\n1d\t1a\n=2\t=2\n1e\t1cc#X\n=3\t=3\n1D\t1dd\n==\t==\n*-\t*-\n";

    #[test]
    fn kern_octaves_and_accidentals() {
        let n = |t| parse_note(t).flatten().map(|(_, p)| p);
        assert_eq!(n("1c"), Pitch::new(Letter::C, 4, 0));
        assert_eq!(n("1cc#X"), Pitch::new(Letter::C, 5, 1));
        assert_eq!(n("1B-X"), Pitch::new(Letter::B, 3, -1));
        assert_eq!(n("1AA"), Pitch::new(Letter::A, 2, 0));
        assert_eq!(parse_note("1r"), Some(None));
        assert_eq!(parse_note("1q"), None);
    }

    #[test]
    fn fig5_header_maps_cf_to_part2() {
        let k = parse_kern(FIG5).expect("parses");
        let e = k.to_exercise("gap_005").expect("species 1");
        assert_eq!(e.cf_part, CfPart::Lower);
        assert_eq!(e.figure, "5");
        assert_eq!(e.cf.get(0), Pitch::new(Letter::D, 4, 0));
        assert_eq!(e.solution.and_then(|s| s.get(1)), Pitch::new(Letter::C, 5, 1));
    }
}
