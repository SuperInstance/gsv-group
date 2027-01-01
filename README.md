# gsv-group

`gsv-group` assembles lifted GSV fragments into one group and refuses an incomplete or disagreeing group. `nmea-gsv` lifts one sentence as one fragment and does not reassemble.

This crate does not parse NMEA and does not open a serial port. The caller lifts first and passes the lifted facts.

Empty SNR stays absent. SNR `00` stays `0`. A missing fragment refuses. Talker, `gsv_total`, and fragment indexes must agree.

This is an independent crate. The library has no dependencies.

## Install

The library name is `gsv_group`.

```rust
use gsv_group::{assemble_lifted, Arg, Fact};

fn fact(pred: &str, args: Vec<Arg>, source: &str, sentence: &str) -> Fact {
    Fact { pred: pred.into(), args, source_id: source.into(), sentence: sentence.into() }
}

let line = "$GPGSV,1,1,01,03,03,111,00*49";
let facts = vec![
    fact("sentence", vec![Arg::Atom("nmea1".into()), Arg::Atom("gsv".into()), Arg::Atom("GP".into())], "nmea1", line),
    fact("gsv_total", vec![Arg::Atom("nmea1".into()), Arg::Int(1)], "nmea1", line),
    fact("gsv_index", vec![Arg::Atom("nmea1".into()), Arg::Int(1)], "nmea1", line),
    fact("gsv_in_view", vec![Arg::Atom("nmea1".into()), Arg::Int(1)], "nmea1", line),
    fact("gsv_sat", vec![Arg::Atom("nmea1".into()), Arg::Int(1), Arg::Int(3)], "nmea1", line),
    fact("gsv_snr", vec![Arg::Atom("nmea1".into()), Arg::Int(1), Arg::Int(0)], "nmea1", line),
];
let group = assemble_lifted(&[facts]).unwrap();
assert_eq!(group.sats[0].snr, Some(0));
```

## Level 1 — one fragment is one fragment

A lift of `$GPGSV,3,1,11,...*74` is fragment 1 of 3. It is not a complete sky view.

## Level 2 — assemble when the group agrees

The sitting group succeeds only when fragments 1, 2, and 3 share talker `GP`, total `3`, and indexes `1`, `2`, and `3`.

## Level 3 — refuse incomplete or disagreeing groups

A missing fragment refuses. A disagreeing talker, total, in-view count, or signal refuses. A duplicate index refuses.

## Level 4 — what a successful group does not prove

A complete group does not prove that the receiver saw those satellites. Empty SNR is not zero. One fragment is not a complete sky view.

## For agents

1. Lift each GSV sentence first.
2. Pass the lifted facts. Do not reassemble inside the lifter.
3. On `Incomplete` or a disagreement, emit no group.
4. Keep empty SNR absent. Keep SNR `00` as `0`.
5. Read [docs/guide.md](docs/guide.md) and [docs/agents.md](docs/agents.md).

## License

MIT OR Apache-2.0.
