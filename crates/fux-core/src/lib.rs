//! fux-core: refuse-first species counterpoint.
//!
//! "Safe tensors" here means bounds-checked integer data: every pitch and
//! interval is a small integer, every lookup goes through `get()`, there is
//! no floating point and no `unsafe` anywhere in the crate.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod check;
pub mod compile;
pub mod free;
pub mod pitch;
pub mod rules;

pub use check::{check, Proof};
pub use compile::{compile, lattice, CompileSpec, Lattice, Weights, FEATURES, NF, WEIGHT_MAX};
pub use pitch::{Interval, Letter, Mode, Motion, Pitch, Quality};
pub use rules::{Refusal, Rule};

use alloc::string::String;
use alloc::vec::Vec;

/// One melodic line, one pitch per bar (species 1). Access is `get()` only.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Voice {
    notes: Vec<Pitch>,
}

impl Voice {
    pub fn new(notes: Vec<Pitch>) -> Self {
        Voice { notes }
    }
    pub fn get(&self, bar: usize) -> Option<Pitch> {
        self.notes.get(bar).copied()
    }
    pub fn len(&self) -> usize {
        self.notes.len()
    }
    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }
    pub fn notes(&self) -> &[Pitch] {
        &self.notes
    }
}

/// Which voice carries the cantus firmus.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CfPart {
    Upper,
    Lower,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Species {
    First,
    Second,
    Third,
    Fourth,
    Fifth,
}

impl Species {
    pub fn from_number(n: u8) -> Option<Species> {
        match n {
            1 => Some(Species::First),
            2 => Some(Species::Second),
            3 => Some(Species::Third),
            4 => Some(Species::Fourth),
            5 => Some(Species::Fifth),
            _ => None,
        }
    }
}

/// One oracle exercise: the cantus firmus plus (optionally) Fux's solution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exercise {
    pub id: String,
    pub figure: String,
    pub species: Species,
    pub mode: Mode,
    pub cf_part: CfPart,
    /// Species 2 only: counterpoint opens with a half rest (else on the downbeat).
    pub lead_rest: bool,
    pub cf: Voice,
    pub solution: Option<Voice>,
}

#[cfg(test)]
mod tests;
