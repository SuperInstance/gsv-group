//! Assemble lifted GSV fragments into one group.
//!
//! `nmea-gsv` lifts one sentence as one fragment and does not reassemble.
//! This crate takes those lifted facts and refuses an incomplete or
//! disagreeing group. Empty SNR stays absent. SNR `00` stays `0`.
//!
//! The caller lifts first. This crate does not parse NMEA and does not
//! open a serial port.
//!
//! ```
//! use gsv_group::{assemble, fragment_from_lifted, Arg, Fact};
//!
//! fn fact(pred: &str, args: Vec<Arg>, source: &str, sentence: &str) -> Fact {
//!     Fact {
//!         pred: pred.to_string(),
//!         args,
//!         source_id: source.to_string(),
//!         sentence: sentence.to_string(),
//!     }
//! }
//!
//! let line = "$GPGSV,1,1,01,03,03,111,00*49";
//! let facts = vec![
//!     fact("sentence", vec![Arg::Atom("nmea1".into()), Arg::Atom("gsv".into()), Arg::Atom("GP".into())], "nmea1", line),
//!     fact("gsv_total", vec![Arg::Atom("nmea1".into()), Arg::Int(1)], "nmea1", line),
//!     fact("gsv_index", vec![Arg::Atom("nmea1".into()), Arg::Int(1)], "nmea1", line),
//!     fact("gsv_in_view", vec![Arg::Atom("nmea1".into()), Arg::Int(1)], "nmea1", line),
//!     fact("gsv_sat", vec![Arg::Atom("nmea1".into()), Arg::Int(1), Arg::Int(3)], "nmea1", line),
//!     fact("gsv_snr", vec![Arg::Atom("nmea1".into()), Arg::Int(1), Arg::Int(0)], "nmea1", line),
//! ];
//! let fragment = fragment_from_lifted(&facts).unwrap();
//! let group = assemble(&[fragment]).unwrap();
//! assert_eq!(group.total, 1);
//! assert_eq!(group.sats[0].snr, Some(0));
//! ```

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

/// Fact argument copied from a GSV lifter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    Atom(String),
    Int(i64),
}

/// One lifted GSV fact. Predicates match `nmea-gsv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub pred: String,
    pub args: Vec<Arg>,
    pub source_id: String,
    pub sentence: String,
}

/// One satellite slot inside one fragment. Slot is 1-based in that fragment.
/// A missing elevation, azimuth, or SNR stays [`None`]. It is not zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SatSlot {
    pub slot: i64,
    pub sat_id: i64,
    pub elev: Option<i64>,
    pub az: Option<i64>,
    pub snr: Option<i64>,
}

/// One lifted GSV fragment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fragment {
    pub source_id: String,
    pub talker: String,
    pub total: i64,
    pub index: i64,
    pub in_view: i64,
    pub signal: Option<i64>,
    pub sats: Vec<SatSlot>,
    pub sentence: String,
}

/// One satellite in an assembled group. `fragment_index` names the fragment
/// that carried the slot. Empty SNR stays [`None`]. SNR `0` stays `Some(0)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupSat {
    pub fragment_index: i64,
    pub slot: i64,
    pub sat_id: i64,
    pub elev: Option<i64>,
    pub az: Option<i64>,
    pub snr: Option<i64>,
    pub source_id: String,
}

/// A complete GSV group. Talker, total, and fragment indexes agreed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub talker: String,
    pub total: i64,
    pub in_view: i64,
    pub signal: Option<i64>,
    pub sats: Vec<GroupSat>,
    pub source_ids: Vec<String>,
}

/// Why a group was refused. A refusal emits no group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupError {
    Empty,
    MissingHeader {
        source_id: String,
        field: String,
    },
    Incomplete {
        total: i64,
        missing: Vec<i64>,
    },
    DuplicateIndex {
        index: i64,
    },
    DisagreeingTalker {
        left: String,
        right: String,
    },
    DisagreeingTotal {
        left: i64,
        right: i64,
    },
    DisagreeingInView {
        left: i64,
        right: i64,
    },
    DisagreeingSignal {
        left: Option<i64>,
        right: Option<i64>,
    },
    IndexOutOfRange {
        index: i64,
        total: i64,
    },
    MalformedFact {
        detail: String,
    },
}

impl fmt::Display for GroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GroupError::Empty => write!(f, "no GSV fragment"),
            GroupError::MissingHeader { source_id, field } => {
                write!(f, "fragment {source_id} missing {field}")
            }
            GroupError::Incomplete { total, missing } => {
                write!(f, "incomplete GSV group total={total} missing={missing:?}")
            }
            GroupError::DuplicateIndex { index } => write!(f, "duplicate GSV index {index}"),
            GroupError::DisagreeingTalker { left, right } => {
                write!(f, "disagreeing GSV talker {left} and {right}")
            }
            GroupError::DisagreeingTotal { left, right } => {
                write!(f, "disagreeing GSV total {left} and {right}")
            }
            GroupError::DisagreeingInView { left, right } => {
                write!(f, "disagreeing GSV in-view {left} and {right}")
            }
            GroupError::DisagreeingSignal { left, right } => {
                write!(f, "disagreeing GSV signal {left:?} and {right:?}")
            }
            GroupError::IndexOutOfRange { index, total } => {
                write!(f, "GSV index {index} outside 1..={total}")
            }
            GroupError::MalformedFact { detail } => write!(f, "malformed GSV fact: {detail}"),
        }
    }
}

impl std::error::Error for GroupError {}

/// Build one fragment from lifted `nmea-gsv` facts.
///
/// Required header facts are `sentence`, `gsv_total`, `gsv_index`, and
/// `gsv_in_view`. Empty SNR emits no `gsv_snr` fact and stays absent.
/// SNR `0` stays `0`.
pub fn fragment_from_lifted(facts: &[Fact]) -> Result<Fragment, GroupError> {
    if facts.is_empty() {
        return Err(GroupError::Empty);
    }
    let source_id = facts[0].source_id.clone();
    let sentence = facts[0].sentence.clone();
    if facts
        .iter()
        .any(|fact| fact.source_id != source_id || fact.sentence != sentence)
    {
        return Err(GroupError::MalformedFact {
            detail: "mixed source identity".into(),
        });
    }

    let sentence_fact = facts
        .iter()
        .find(|fact| fact.pred == "sentence")
        .ok_or_else(|| GroupError::MissingHeader {
            source_id: source_id.clone(),
            field: "sentence".into(),
        })?;
    let talker = match sentence_fact.args.get(2) {
        Some(Arg::Atom(talker)) if !talker.is_empty() => talker.clone(),
        _ => {
            return Err(GroupError::MalformedFact {
                detail: "sentence talker".into(),
            })
        }
    };
    match sentence_fact.args.get(1) {
        Some(Arg::Atom(kind)) if kind == "gsv" => {}
        _ => {
            return Err(GroupError::MalformedFact {
                detail: "sentence kind".into(),
            })
        }
    }

    let total = required_int(facts, "gsv_total", &source_id)?;
    let index = required_int(facts, "gsv_index", &source_id)?;
    let in_view = required_int(facts, "gsv_in_view", &source_id)?;
    let signal = optional_int(facts, "gsv_signal")?;

    let mut slots: BTreeMap<i64, SatSlot> = BTreeMap::new();
    for fact in facts {
        match fact.pred.as_str() {
            "gsv_sat" => {
                let slot = slot_arg(fact)?;
                let sat_id = sat_value(fact)?;
                slots.entry(slot).or_insert(SatSlot {
                    slot,
                    sat_id,
                    elev: None,
                    az: None,
                    snr: None,
                });
                if let Some(existing) = slots.get_mut(&slot) {
                    existing.sat_id = sat_id;
                }
            }
            "gsv_elev" | "gsv_az" | "gsv_snr" => {}
            _ => {}
        }
    }
    for fact in facts {
        match fact.pred.as_str() {
            "gsv_elev" => {
                let slot = slot_arg(fact)?;
                let value = sat_value(fact)?;
                let sat = slots
                    .get_mut(&slot)
                    .ok_or_else(|| GroupError::MalformedFact {
                        detail: format!("elevation without sat slot {slot}"),
                    })?;
                sat.elev = Some(value);
            }
            "gsv_az" => {
                let slot = slot_arg(fact)?;
                let value = sat_value(fact)?;
                let sat = slots
                    .get_mut(&slot)
                    .ok_or_else(|| GroupError::MalformedFact {
                        detail: format!("azimuth without sat slot {slot}"),
                    })?;
                sat.az = Some(value);
            }
            "gsv_snr" => {
                let slot = slot_arg(fact)?;
                let value = sat_value(fact)?;
                let sat = slots
                    .get_mut(&slot)
                    .ok_or_else(|| GroupError::MalformedFact {
                        detail: format!("SNR without sat slot {slot}"),
                    })?;
                sat.snr = Some(value);
            }
            _ => {}
        }
    }

    Ok(Fragment {
        source_id,
        talker,
        total,
        index,
        in_view,
        signal,
        sats: slots.into_values().collect(),
        sentence,
    })
}

/// Assemble lifted fragments into one group.
///
/// Success requires every index `1..=total`, one talker, one total, and
/// one in-view count. A missing fragment refuses. Disagreeing talker,
/// total, in-view, or signal refuses. Empty SNR stays absent. SNR `0`
/// stays `0`.
pub fn assemble(fragments: &[Fragment]) -> Result<Group, GroupError> {
    let Some(first) = fragments.first() else {
        return Err(GroupError::Empty);
    };
    if first.total < 1 {
        return Err(GroupError::IndexOutOfRange {
            index: first.index,
            total: first.total,
        });
    }

    let mut by_index: BTreeMap<i64, &Fragment> = BTreeMap::new();
    for fragment in fragments {
        if fragment.talker != first.talker {
            return Err(GroupError::DisagreeingTalker {
                left: first.talker.clone(),
                right: fragment.talker.clone(),
            });
        }
        if fragment.total != first.total {
            return Err(GroupError::DisagreeingTotal {
                left: first.total,
                right: fragment.total,
            });
        }
        if fragment.in_view != first.in_view {
            return Err(GroupError::DisagreeingInView {
                left: first.in_view,
                right: fragment.in_view,
            });
        }
        if fragment.signal != first.signal {
            return Err(GroupError::DisagreeingSignal {
                left: first.signal,
                right: fragment.signal,
            });
        }
        if fragment.index < 1 || fragment.index > fragment.total {
            return Err(GroupError::IndexOutOfRange {
                index: fragment.index,
                total: fragment.total,
            });
        }
        if by_index.insert(fragment.index, fragment).is_some() {
            return Err(GroupError::DuplicateIndex {
                index: fragment.index,
            });
        }
    }

    let missing: Vec<i64> = (1..=first.total)
        .filter(|index| !by_index.contains_key(index))
        .collect();
    if !missing.is_empty() {
        return Err(GroupError::Incomplete {
            total: first.total,
            missing,
        });
    }

    let mut sats = Vec::new();
    let mut source_ids = Vec::new();
    for index in 1..=first.total {
        let fragment = by_index[&index];
        source_ids.push(fragment.source_id.clone());
        for sat in &fragment.sats {
            sats.push(GroupSat {
                fragment_index: fragment.index,
                slot: sat.slot,
                sat_id: sat.sat_id,
                elev: sat.elev,
                az: sat.az,
                snr: sat.snr,
                source_id: fragment.source_id.clone(),
            });
        }
    }

    Ok(Group {
        talker: first.talker.clone(),
        total: first.total,
        in_view: first.in_view,
        signal: first.signal,
        sats,
        source_ids,
    })
}

/// Assemble from lifted fact lists, one list per fragment.
pub fn assemble_lifted(fragments: &[Vec<Fact>]) -> Result<Group, GroupError> {
    let mut built = Vec::with_capacity(fragments.len());
    for facts in fragments {
        built.push(fragment_from_lifted(facts)?);
    }
    assemble(&built)
}

fn required_int(facts: &[Fact], pred: &str, source_id: &str) -> Result<i64, GroupError> {
    let fact =
        facts
            .iter()
            .find(|fact| fact.pred == pred)
            .ok_or_else(|| GroupError::MissingHeader {
                source_id: source_id.to_string(),
                field: pred.to_string(),
            })?;
    match fact.args.get(1) {
        Some(Arg::Int(value)) => Ok(*value),
        _ => Err(GroupError::MalformedFact {
            detail: pred.to_string(),
        }),
    }
}

fn optional_int(facts: &[Fact], pred: &str) -> Result<Option<i64>, GroupError> {
    let Some(fact) = facts.iter().find(|fact| fact.pred == pred) else {
        return Ok(None);
    };
    match fact.args.get(1) {
        Some(Arg::Int(value)) => Ok(Some(*value)),
        _ => Err(GroupError::MalformedFact {
            detail: pred.to_string(),
        }),
    }
}

fn slot_arg(fact: &Fact) -> Result<i64, GroupError> {
    match fact.args.get(1) {
        Some(Arg::Int(slot)) if *slot >= 1 => Ok(*slot),
        _ => Err(GroupError::MalformedFact {
            detail: format!("{} slot", fact.pred),
        }),
    }
}

fn sat_value(fact: &Fact) -> Result<i64, GroupError> {
    match fact.args.get(2) {
        Some(Arg::Int(value)) => Ok(*value),
        _ => Err(GroupError::MalformedFact {
            detail: format!("{} value", fact.pred),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atom(text: &str) -> Arg {
        Arg::Atom(text.to_string())
    }

    fn fact(pred: &str, args: Vec<Arg>, source: &str, sentence: &str) -> Fact {
        Fact {
            pred: pred.to_string(),
            args,
            source_id: source.to_string(),
            sentence: sentence.to_string(),
        }
    }

    fn one_sat_fragment(snr: Option<i64>) -> Vec<Fact> {
        let line = "$GPGSV,1,1,01,03,03,111,00*49";
        let mut facts = vec![
            fact(
                "sentence",
                vec![atom("nmea1"), atom("gsv"), atom("GP")],
                "nmea1",
                line,
            ),
            fact("gsv_total", vec![atom("nmea1"), Arg::Int(1)], "nmea1", line),
            fact("gsv_index", vec![atom("nmea1"), Arg::Int(1)], "nmea1", line),
            fact(
                "gsv_in_view",
                vec![atom("nmea1"), Arg::Int(1)],
                "nmea1",
                line,
            ),
            fact(
                "gsv_sat",
                vec![atom("nmea1"), Arg::Int(1), Arg::Int(3)],
                "nmea1",
                line,
            ),
            fact(
                "gsv_elev",
                vec![atom("nmea1"), Arg::Int(1), Arg::Int(3)],
                "nmea1",
                line,
            ),
            fact(
                "gsv_az",
                vec![atom("nmea1"), Arg::Int(1), Arg::Int(111)],
                "nmea1",
                line,
            ),
        ];
        if let Some(value) = snr {
            facts.push(fact(
                "gsv_snr",
                vec![atom("nmea1"), Arg::Int(1), Arg::Int(value)],
                "nmea1",
                line,
            ));
        }
        facts
    }

    #[test]
    fn one_fragment_group_keeps_snr_zero() {
        let fragment = fragment_from_lifted(&one_sat_fragment(Some(0))).unwrap();
        let group = assemble(&[fragment]).unwrap();
        assert_eq!(group.sats[0].snr, Some(0));
        assert_eq!(group.sats[0].sat_id, 3);
    }

    #[test]
    fn empty_snr_stays_absent() {
        let fragment = fragment_from_lifted(&one_sat_fragment(None)).unwrap();
        assert_eq!(fragment.sats[0].snr, None);
        let group = assemble(&[fragment]).unwrap();
        assert_eq!(group.sats[0].snr, None);
        assert_ne!(group.sats[0].snr, Some(0));
    }

    #[test]
    fn missing_fragment_refuses() {
        let mut facts = one_sat_fragment(Some(0));
        for fact in &mut facts {
            if fact.pred == "gsv_total" {
                fact.args[1] = Arg::Int(3);
            }
        }
        let fragment = fragment_from_lifted(&facts).unwrap();
        assert_eq!(
            assemble(&[fragment]),
            Err(GroupError::Incomplete {
                total: 3,
                missing: vec![2, 3],
            })
        );
    }

    #[test]
    fn empty_input_refuses() {
        assert_eq!(assemble(&[]), Err(GroupError::Empty));
    }

    #[test]
    fn disagreeing_talker_refuses() {
        let left = fragment_from_lifted(&one_sat_fragment(Some(0))).unwrap();
        let mut right = left.clone();
        right.talker = "GL".into();
        right.index = 1;
        assert_eq!(
            assemble(&[left, right]),
            Err(GroupError::DisagreeingTalker {
                left: "GP".into(),
                right: "GL".into(),
            })
        );
    }
}
