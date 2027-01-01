# gsv-group guide

## Why a group crate exists

`nmea-gsv` lifts one GSV sentence as one fragment. Community `nmea` 0.8.0 `parse_gsv` also parses one GSV message. The higher-level `nmea::Nmea` state stores used-satellite PRNs and does not expose a completed GSV group of integer SNR facts.

`gsv-group` is the caller job that `nmea-gsv` leaves open.

## Caller job

1. Lift each GSV sentence with `nmea-gsv` or another integer GSV lifter.
2. If a lift is rejected, record reject. Do not invent a fragment.
3. Pass each accepted fact list to `fragment_from_lifted` or `assemble_lifted`.
4. Call `assemble`.
5. On refusal, emit no group.

This library does not call `nmea-gsv`. The fact predicates match that lifter: `sentence`, `gsv_total`, `gsv_index`, `gsv_in_view`, `gsv_sat`, `gsv_elev`, `gsv_az`, `gsv_snr`, and `gsv_signal`.

## Agreement rules

| Fragments | Result |
|---|---|
| indexes `1..=total`, same talker, same total, same in-view | one group |
| missing index | `Incomplete` |
| two fragments with the same index | `DuplicateIndex` |
| talker `GP` with talker `GL` | `DisagreeingTalker` |
| total `3` with total `2` | `DisagreeingTotal` |
| no fragment | `Empty` |

Out-of-order arrival still assembles when every index is present and the headers agree. The assembled satellite list follows index order.

## SNR

Empty SNR emits no `gsv_snr` fact. The assembled slot keeps `snr: None`. SNR `00` is stored as `0`. Those two cases stay distinct.

## Sitting group

```text
$GPGSV,3,1,11,03,03,111,00,04,15,270,00,06,01,010,00,13,06,292,00*74
$GPGSV,3,2,11,14,25,170,00,16,57,208,39,18,67,296,40,19,40,246,00*74
$GPGSV,3,3,11,22,42,067,42,24,14,311,43,27,05,244,00,,,,*4D
```

The first sentence alone is incomplete. All three sentences assemble when talker, total, and indexes agree.

## Integers

Keep sat id, elevation, azimuth, SNR, total, and index as integers. Do not round-trip them through floating point.
