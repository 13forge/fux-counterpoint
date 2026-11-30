//! Integer pitch and interval arithmetic. Diatonic spelling is kept so that
//! an augmented fourth and a diminished fifth stay different things.

/// Letter name, C = 0 .. B = 6.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Letter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl Letter {
    pub const fn index(self) -> i8 {
        self as i8
    }
    pub const fn from_index(i: i8) -> Letter {
        match i.rem_euclid(7) {
            0 => Letter::C,
            1 => Letter::D,
            2 => Letter::E,
            3 => Letter::F,
            4 => Letter::G,
            5 => Letter::A,
            _ => Letter::B,
        }
    }
    /// Semitones above C of the natural letter.
    pub const fn natural_semis(self) -> i16 {
        match self {
            Letter::C => 0,
            Letter::D => 2,
            Letter::E => 4,
            Letter::F => 5,
            Letter::G => 7,
            Letter::A => 9,
            Letter::B => 11,
        }
    }
}

/// A spelled pitch. `dia` = octave * 7 + letter (C4 = 28); `alter` in
/// semitones (-2..=2). Ordering is (dia, alter), used as the tie-break.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Pitch {
    pub dia: i8,
    pub alter: i8,
}

impl Pitch {
    /// Checked constructor: octave 0..=8, alter -2..=2.
    pub fn new(letter: Letter, octave: i8, alter: i8) -> Option<Pitch> {
        if !(0..=8).contains(&octave) || !(-2..=2).contains(&alter) {
            return None;
        }
        Some(Pitch { dia: octave * 7 + letter.index(), alter })
    }
    pub const fn letter(self) -> Letter {
        Letter::from_index(self.dia)
    }
    pub const fn octave(self) -> i8 {
        self.dia.div_euclid(7)
    }
    /// Semitones above C0.
    pub const fn semis(self) -> i16 {
        self.octave() as i16 * 12 + self.letter().natural_semis() + self.alter as i16
    }
    /// MIDI note number (C4 = 60), if in range.
    pub fn midi(self) -> Option<u8> {
        u8::try_from(self.semis() + 12).ok().filter(|m| *m <= 127)
    }
    /// Pitch class 0..12.
    pub const fn pc(self) -> i16 {
        self.semis().rem_euclid(12)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Quality {
    Perfect,
    Major,
    Minor,
    Augmented,
    Diminished,
}

/// Signed spelled interval from `lo` to `hi`: diatonic steps (0 = unison) and semitones.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Interval {
    pub steps: i8,
    pub semis: i16,
}

impl Interval {
    pub const fn between(from: Pitch, to: Pitch) -> Interval {
        Interval { steps: to.dia - from.dia, semis: to.semis() - from.semis() }
    }
    /// Size ignoring direction.
    pub const fn abs(self) -> Interval {
        if self.steps < 0 || (self.steps == 0 && self.semis < 0) {
            Interval { steps: -self.steps, semis: -self.semis }
        } else {
            self
        }
    }
    /// Octave-reduced (expects a non-negative interval; applies abs first).
    pub const fn simple(self) -> Interval {
        let a = self.abs();
        let oct = a.steps / 7;
        Interval { steps: a.steps - oct * 7, semis: a.semis - oct as i16 * 12 }
    }
    pub const fn quality(self) -> Quality {
        let s = self.simple();
        // Reference size of the perfect or major interval for each step.
        let (base, perfect) = match s.steps {
            0 => (0, true),
            1 => (2, false),
            2 => (4, false),
            3 => (5, true),
            4 => (7, true),
            5 => (9, false),
            _ => (11, false),
        };
        let d = s.semis - base;
        if perfect {
            if d == 0 {
                Quality::Perfect
            } else if d > 0 {
                Quality::Augmented
            } else {
                Quality::Diminished
            }
        } else if d == 0 {
            Quality::Major
        } else if d == -1 {
            Quality::Minor
        } else if d > 0 {
            Quality::Augmented
        } else {
            Quality::Diminished
        }
    }
    /// P1, P5, P8 and compounds.
    pub const fn is_perfect_consonance(self) -> bool {
        let s = self.simple().steps;
        matches!(self.quality(), Quality::Perfect) && (s == 0 || s == 4)
    }
    /// Unison/octave class (P1, P8, P15...).
    pub const fn is_octave_class(self) -> bool {
        matches!(self.quality(), Quality::Perfect) && self.simple().steps == 0
    }
    /// Two-voice consonance: P1 P5 P8, m3 M3 m6 M6 and compounds. P4 is dissonant.
    pub const fn is_consonant(self) -> bool {
        let s = self.simple().steps;
        self.is_perfect_consonance()
            || ((s == 2 || s == 5) && matches!(self.quality(), Quality::Major | Quality::Minor))
    }
    /// Short name like "P5", "M6", "A4" (simple interval).
    pub fn name(self) -> [u8; 2] {
        let q = match self.quality() {
            Quality::Perfect => b'P',
            Quality::Major => b'M',
            Quality::Minor => b'm',
            Quality::Augmented => b'A',
            Quality::Diminished => b'd',
        };
        let n = b'1'.saturating_add(u8::try_from(self.simple().steps).unwrap_or(0));
        [q, n]
    }
}

/// Relative motion of two voices between consecutive bars.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    Static,
    Oblique,
    Contrary,
    Similar,
    Parallel,
}

impl Motion {
    pub fn of(lo0: Pitch, lo1: Pitch, hi0: Pitch, hi1: Pitch) -> Motion {
        let dl = lo1.semis() - lo0.semis();
        let dh = hi1.semis() - hi0.semis();
        match (dl.signum(), dh.signum()) {
            (0, 0) => Motion::Static,
            (0, _) | (_, 0) => Motion::Oblique,
            (a, b) if a != b => Motion::Contrary,
            _ if dl == dh => Motion::Parallel,
            _ => Motion::Similar,
        }
    }
}

/// The six Fux modes, named by final.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Aeolian,
    Ionian,
}

impl Mode {
    pub fn from_final(c: char) -> Option<Mode> {
        match c.to_ascii_lowercase() {
            'd' => Some(Mode::Dorian),
            'e' => Some(Mode::Phrygian),
            'f' => Some(Mode::Lydian),
            'g' => Some(Mode::Mixolydian),
            'a' => Some(Mode::Aeolian),
            'c' => Some(Mode::Ionian),
            _ => None,
        }
    }
    pub const fn final_letter(self) -> Letter {
        match self {
            Mode::Dorian => Letter::D,
            Mode::Phrygian => Letter::E,
            Mode::Lydian => Letter::F,
            Mode::Mixolydian => Letter::G,
            Mode::Aeolian => Letter::A,
            Mode::Ionian => Letter::C,
        }
    }
    /// Allowed spellings: the white keys plus this mode's own musica ficta,
    /// as Fux uses it in the Part I exercises. Sharps are the raised degrees
    /// under the final (Dorian C-sharp, Mixolydian F-sharp, Aeolian F-sharp
    /// and G-sharp); B-flat belongs to Dorian and Lydian. Anything else refuses.
    pub const fn allows(self, p: Pitch) -> bool {
        match (p.letter(), p.alter) {
            (_, 0) => true,
            (Letter::B, -1) => matches!(self, Mode::Dorian | Mode::Lydian),
            (Letter::C, 1) => matches!(self, Mode::Dorian),
            (Letter::F, 1) => matches!(self, Mode::Mixolydian | Mode::Aeolian),
            (Letter::G, 1) => matches!(self, Mode::Aeolian),
            _ => false,
        }
    }
    /// True if any of the six modes allows `p`: the whole Fux gamut (white
    /// keys, B-flat, F-sharp, C-sharp, G-sharp). For music with no single mode.
    pub const fn any_allows(p: Pitch) -> bool {
        matches!(
            (p.letter(), p.alter),
            (_, 0) | (Letter::B, -1) | (Letter::F | Letter::C | Letter::G, 1)
        )
    }
}
