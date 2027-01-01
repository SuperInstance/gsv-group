# gsv-group agent contract

## Call

- `fragment_from_lifted(facts) -> Result<Fragment, GroupError>`
- `assemble(fragments) -> Result<Group, GroupError>`
- `assemble_lifted(fact_lists) -> Result<Group, GroupError>`

The caller lifts first. Pass lifted GSV facts. Do not parse NMEA here. Do not open a serial port.

## Success

`Ok(Group)` means every index `1..=total` was present, talker agreed, `gsv_total` agreed, and in-view agreed.

Empty SNR stays `None`. SNR `0` stays `Some(0)`. Source identity stays on every assembled satellite.

## Failure

| Error | Meaning |
|---|---|
| `GroupError::Empty` | no fragment was present |
| `GroupError::MissingHeader` | `gsv_total`, `gsv_index`, or `gsv_in_view` was absent. Missing is not zero. |
| `GroupError::Incomplete` | one or more fragment indexes were missing |
| `GroupError::DuplicateIndex` | two fragments named the same index |
| `GroupError::DisagreeingTalker` | talkers did not agree |
| `GroupError::DisagreeingTotal` | `gsv_total` values did not agree |
| `GroupError::DisagreeingInView` | in-view counts did not agree |
| `GroupError::DisagreeingSignal` | Signal ID values did not agree |
| `GroupError::IndexOutOfRange` | index was outside `1..=total` |
| `GroupError::MalformedFact` | a lifted fact did not match the GSV fact shape |

On any error, emit no group. Do not fill a missing fragment. Do not treat empty SNR as zero.

## Invariants

- One GSV sentence is one fragment until this crate assembles the group.
- Integers stay integers.
- Empty SNR stays absent. SNR `00` stays `0`.
- Source identity stays on every assembled satellite.
- A missing header is not zero.
- This crate does not parse checksums.

## Out of scope

NMEA parsing, checksums, serial I/O, calling `nmea-gsv`, used-satellite PRN lists, unit conversion, and any change to `nmea-gsv`.

## Does not prove

A complete group does not prove that the receiver saw those satellites.

One lifted fragment does not prove a complete sky view.

Empty SNR does not prove SNR `0`.

A matching talker and total do not prove that the sentences arrived from one receiver.
