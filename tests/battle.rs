use gsv_group::{assemble, assemble_lifted, fragment_from_lifted, Arg, Fact, GroupError};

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

fn header(
    source: &str,
    sentence: &str,
    talker: &str,
    total: i64,
    index: i64,
    in_view: i64,
) -> Vec<Fact> {
    vec![
        fact(
            "sentence",
            vec![atom(source), atom("gsv"), atom(talker)],
            source,
            sentence,
        ),
        fact(
            "gsv_total",
            vec![atom(source), Arg::Int(total)],
            source,
            sentence,
        ),
        fact(
            "gsv_index",
            vec![atom(source), Arg::Int(index)],
            source,
            sentence,
        ),
        fact(
            "gsv_in_view",
            vec![atom(source), Arg::Int(in_view)],
            source,
            sentence,
        ),
    ]
}

// A satellite fixture has five fields; grouping them into a struct would
// only move the same five values, so the helper keeps them as arguments.
#[allow(clippy::too_many_arguments)]
fn sat(
    facts: &mut Vec<Fact>,
    source: &str,
    sentence: &str,
    slot: i64,
    sat_id: i64,
    elev: Option<i64>,
    az: Option<i64>,
    snr: Option<i64>,
) {
    facts.push(fact(
        "gsv_sat",
        vec![atom(source), Arg::Int(slot), Arg::Int(sat_id)],
        source,
        sentence,
    ));
    if let Some(value) = elev {
        facts.push(fact(
            "gsv_elev",
            vec![atom(source), Arg::Int(slot), Arg::Int(value)],
            source,
            sentence,
        ));
    }
    if let Some(value) = az {
        facts.push(fact(
            "gsv_az",
            vec![atom(source), Arg::Int(slot), Arg::Int(value)],
            source,
            sentence,
        ));
    }
    if let Some(value) = snr {
        facts.push(fact(
            "gsv_snr",
            vec![atom(source), Arg::Int(slot), Arg::Int(value)],
            source,
            sentence,
        ));
    }
}

const FRAG1: &str = "$GPGSV,3,1,11,03,03,111,00,04,15,270,00,06,01,010,00,13,06,292,00*74";
const FRAG2: &str = "$GPGSV,3,2,11,14,25,170,00,16,57,208,39,18,67,296,40,19,40,246,00*74";
const FRAG3: &str = "$GPGSV,3,3,11,22,42,067,42,24,14,311,43,27,05,244,00,,,,*4D";

fn sitting_fragment_1() -> Vec<Fact> {
    let mut facts = header("nmea1", FRAG1, "GP", 3, 1, 11);
    sat(
        &mut facts,
        "nmea1",
        FRAG1,
        1,
        3,
        Some(3),
        Some(111),
        Some(0),
    );
    sat(
        &mut facts,
        "nmea1",
        FRAG1,
        2,
        4,
        Some(15),
        Some(270),
        Some(0),
    );
    sat(&mut facts, "nmea1", FRAG1, 3, 6, Some(1), Some(10), Some(0));
    sat(
        &mut facts,
        "nmea1",
        FRAG1,
        4,
        13,
        Some(6),
        Some(292),
        Some(0),
    );
    facts
}

fn sitting_fragment_2() -> Vec<Fact> {
    let mut facts = header("nmea2", FRAG2, "GP", 3, 2, 11);
    sat(
        &mut facts,
        "nmea2",
        FRAG2,
        1,
        14,
        Some(25),
        Some(170),
        Some(0),
    );
    sat(
        &mut facts,
        "nmea2",
        FRAG2,
        2,
        16,
        Some(57),
        Some(208),
        Some(39),
    );
    sat(
        &mut facts,
        "nmea2",
        FRAG2,
        3,
        18,
        Some(67),
        Some(296),
        Some(40),
    );
    sat(
        &mut facts,
        "nmea2",
        FRAG2,
        4,
        19,
        Some(40),
        Some(246),
        Some(0),
    );
    facts
}

fn sitting_fragment_3() -> Vec<Fact> {
    let mut facts = header("nmea3", FRAG3, "GP", 3, 3, 11);
    sat(
        &mut facts,
        "nmea3",
        FRAG3,
        1,
        22,
        Some(42),
        Some(67),
        Some(42),
    );
    sat(
        &mut facts,
        "nmea3",
        FRAG3,
        2,
        24,
        Some(14),
        Some(311),
        Some(43),
    );
    sat(
        &mut facts,
        "nmea3",
        FRAG3,
        3,
        27,
        Some(5),
        Some(244),
        Some(0),
    );
    facts
}

/// First falsifier: sitting group `$GPGSV,3,1,11,...*74` plus matching
/// fragments 2 and 3 succeeds only when `gsv_total`, talker, and fragment
/// indexes agree.
#[test]
fn sitting_group_succeeds_when_total_talker_and_indexes_agree() {
    let group = assemble_lifted(&[
        sitting_fragment_1(),
        sitting_fragment_2(),
        sitting_fragment_3(),
    ])
    .unwrap();
    assert_eq!(group.talker, "GP");
    assert_eq!(group.total, 3);
    assert_eq!(group.in_view, 11);
    assert_eq!(group.source_ids, vec!["nmea1", "nmea2", "nmea3"]);
    let ids: Vec<i64> = group.sats.iter().map(|sat| sat.sat_id).collect();
    assert_eq!(ids, vec![3, 4, 6, 13, 14, 16, 18, 19, 22, 24, 27]);
    assert_eq!(group.sats[0].snr, Some(0));
    assert_eq!(group.sats[5].snr, Some(39));
}

#[test]
fn sitting_first_fragment_alone_is_incomplete() {
    let err = assemble_lifted(&[sitting_fragment_1()]).unwrap_err();
    assert_eq!(
        err,
        GroupError::Incomplete {
            total: 3,
            missing: vec![2, 3],
        }
    );
}

#[test]
fn missing_middle_fragment_refuses() {
    let err = assemble_lifted(&[sitting_fragment_1(), sitting_fragment_3()]).unwrap_err();
    assert_eq!(
        err,
        GroupError::Incomplete {
            total: 3,
            missing: vec![2],
        }
    );
}

#[test]
fn disagreeing_total_refuses() {
    let mut third = sitting_fragment_3();
    for fact in &mut third {
        if fact.pred == "gsv_total" {
            fact.args[1] = Arg::Int(2);
        }
    }
    let err = assemble_lifted(&[sitting_fragment_1(), sitting_fragment_2(), third]).unwrap_err();
    assert_eq!(err, GroupError::DisagreeingTotal { left: 3, right: 2 });
}

#[test]
fn disagreeing_talker_refuses() {
    let mut second = sitting_fragment_2();
    for fact in &mut second {
        if fact.pred == "sentence" {
            fact.args[2] = atom("GL");
        }
    }
    let err = assemble_lifted(&[sitting_fragment_1(), second, sitting_fragment_3()]).unwrap_err();
    assert_eq!(
        err,
        GroupError::DisagreeingTalker {
            left: "GP".into(),
            right: "GL".into(),
        }
    );
}

#[test]
fn disagreeing_index_duplicate_refuses() {
    let mut second = sitting_fragment_2();
    for fact in &mut second {
        if fact.pred == "gsv_index" {
            fact.args[1] = Arg::Int(1);
        }
    }
    let err = assemble_lifted(&[sitting_fragment_1(), second, sitting_fragment_3()]).unwrap_err();
    assert_eq!(err, GroupError::DuplicateIndex { index: 1 });
}

#[test]
fn empty_snr_stays_absent_in_assembled_group() {
    let line = "$GPGSV,1,1,01,03,03,111,*49";
    let mut facts = header("nmea1", line, "GP", 1, 1, 1);
    sat(&mut facts, "nmea1", line, 1, 3, Some(3), Some(111), None);
    let group = assemble_lifted(&[facts]).unwrap();
    assert_eq!(group.sats[0].snr, None);
    assert_ne!(group.sats[0].snr, Some(0));
}

#[test]
fn snr_00_stays_zero() {
    let line = "$GPGSV,1,1,01,03,03,111,00*49";
    let mut facts = header("nmea1", line, "GP", 1, 1, 1);
    sat(&mut facts, "nmea1", line, 1, 3, Some(3), Some(111), Some(0));
    let group = assemble_lifted(&[facts]).unwrap();
    assert_eq!(group.sats[0].snr, Some(0));
}

#[test]
fn source_identity_stays_on_each_sat() {
    let group = assemble_lifted(&[
        sitting_fragment_1(),
        sitting_fragment_2(),
        sitting_fragment_3(),
    ])
    .unwrap();
    assert!(group
        .sats
        .iter()
        .take(4)
        .all(|sat| sat.source_id == "nmea1"));
    assert!(group
        .sats
        .iter()
        .skip(4)
        .take(4)
        .all(|sat| sat.source_id == "nmea2"));
    assert!(group
        .sats
        .iter()
        .skip(8)
        .all(|sat| sat.source_id == "nmea3"));
}

#[test]
fn missing_header_is_not_zero() {
    let line = FRAG1;
    let facts = vec![fact(
        "sentence",
        vec![atom("nmea1"), atom("gsv"), atom("GP")],
        "nmea1",
        line,
    )];
    match fragment_from_lifted(&facts) {
        Err(GroupError::MissingHeader { field, .. }) => assert_eq!(field, "gsv_total"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn one_fragment_is_not_a_complete_three_sentence_sky() {
    let fragment = fragment_from_lifted(&sitting_fragment_1()).unwrap();
    assert_eq!(fragment.total, 3);
    assert_eq!(fragment.index, 1);
    assert!(assemble(&[fragment]).is_err());
}

#[test]
fn out_of_order_indexes_still_assemble_when_complete() {
    let group = assemble_lifted(&[
        sitting_fragment_3(),
        sitting_fragment_1(),
        sitting_fragment_2(),
    ])
    .unwrap();
    assert_eq!(group.sats[0].sat_id, 3);
    assert_eq!(group.sats.last().unwrap().sat_id, 27);
}
