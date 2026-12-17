// SPDX-License-Identifier: GPL-3.0-or-later
//! The real Concept2 logs of `tests/real-logs/` for the tests of the scene
//! (`tests/real-logs/README.md`). Each file is its source, byte for byte:
//! a PM5 result CSV of the Concept2 logbook, or a TCX export of it. This
//! module reads the two formats as the monitor logged them: the rival
//! import ([`super::rivals`]) moves the first row to 0 s and joins rows of
//! one time, which are what these tests measure.

use crate::concept2::{RawStroke, map_strokes};
use crate::models::{Sport, Stroke};

/// A real log: the rows and, where the source gives it, the logbook time
/// (s) and distance (m) of the workout.
pub(crate) struct RealLog {
    pub(crate) name: &'static str,
    pub(crate) sport: Sport,
    pub(crate) strokes: Vec<Stroke>,
    pub(crate) logbook: Option<(f64, f64)>,
}

/// Reads the file `name` of `tests/real-logs/` and checks its SHA-256, which
/// is that of its source.
fn read(name: &str, sha256: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/real-logs")
        .join(name);
    let bytes = std::fs::read(&path).expect("a real log");
    assert_eq!(rowplay_fixtures::sha256_hex(&bytes), sha256, "{name}");
    String::from_utf8(bytes).expect("text")
}

/// The time (s), the distance (m) and the rate of a row.
type Row = (f64, f64, f64);

/// The rows of a PM5 result CSV: `Time (seconds)`, `Distance (meters)` and
/// `Stroke Rate` of each row (an empty rate is 0).
pub(crate) fn pm5_csv_rows(text: &str) -> Vec<Row> {
    let mut reader = csv::Reader::from_reader(text.as_bytes());
    let header = reader.headers().expect("a header").clone();
    let column = |name: &str| {
        header
            .iter()
            .position(|cell| cell == name)
            .unwrap_or_else(|| panic!("no column {name}"))
    };
    let (t, d, rate) = (
        column("Time (seconds)"),
        column("Distance (meters)"),
        column("Stroke Rate"),
    );
    reader
        .records()
        .map(|record| {
            let record = record.expect("a row");
            let cell = |index: usize| record[index].trim().parse().unwrap_or(0.0);
            (cell(t), cell(d), cell(rate))
        })
        .collect()
}

/// The rows of a TCX export of the logbook, with its one lap: the time of
/// each `Trackpoint` less the `StartTime` of the lap, its `DistanceMeters`
/// and its `Cadence`; and the `TotalTimeSeconds` and `DistanceMeters` of
/// the lap.
pub(crate) fn tcx_rows(text: &str) -> (Vec<Row>, (f64, f64)) {
    use quick_xml::Reader;
    use quick_xml::events::Event;
    let instant =
        |stamp: &str| chrono::DateTime::parse_from_rfc3339(stamp.trim()).expect("an RFC 3339 time");
    let mut reader = Reader::from_str(text);
    let (mut path, mut rows) = (Vec::<String>::new(), Vec::new());
    let (mut start, mut total, mut distance) = (None, f64::NAN, f64::NAN);
    let (mut t, mut d, mut rate) = (f64::NAN, f64::NAN, 0.0);
    loop {
        match reader.read_event().expect("XML") {
            Event::Start(element) => {
                let name = element.local_name().as_ref().to_owned();
                if name == "Lap" {
                    let at = element
                        .try_get_attribute("StartTime")
                        .expect("an attribute")
                        .expect("the StartTime of the lap");
                    start = Some(instant(&at.value));
                }
                if name == "Trackpoint" {
                    (t, d, rate) = (f64::NAN, f64::NAN, 0.0);
                }
                path.push(name);
            }
            Event::End(_) => {
                if path.pop().as_deref() == Some("Trackpoint") {
                    rows.push((t, d, rate));
                }
            }
            Event::Text(content) => {
                let value = content.xml10_content().into_owned();
                let parent = path.get(path.len().wrapping_sub(2)).map(String::as_str);
                match (parent, path.last().map(String::as_str)) {
                    (Some("Lap"), Some("TotalTimeSeconds")) => total = value.parse().expect("s"),
                    (Some("Lap"), Some("DistanceMeters")) => distance = value.parse().expect("m"),
                    (Some("Trackpoint"), Some("Time")) => {
                        let lap = start.expect("a lap before its points");
                        t = (instant(&value) - lap).as_seconds_f64();
                    }
                    (Some("Trackpoint"), Some("DistanceMeters")) => d = value.parse().expect("m"),
                    (Some("Trackpoint"), Some("Cadence")) => rate = value.parse().expect("rate"),
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    (rows, (total, distance))
}

/// The strokes of `rows`, `(t, d, spm)`, with the pace of each row.
fn strokes_of(rows: &[Row]) -> Vec<Stroke> {
    let (mut t0, mut d0) = (0.0, 0.0);
    rows.iter()
        .map(|&(t, d, spm)| {
            let pace = if d > d0 {
                500.0 * (t - t0) / (d - d0)
            } else {
                0.0
            };
            (t0, d0) = (t, d);
            Stroke::new(t, d, pace, spm, 0.0)
        })
        .collect()
}

/// The interval log of `tests/real-logs/`: three reps, each from 0 s and
/// 0 m on the monitor, joined as the logbook joins them
/// ([`map_strokes`]). The log has no rest times.
pub(crate) fn interval_log() -> Vec<Stroke> {
    let text = read(
        "rowerg-ergarcade-c2log-overlay.csv",
        "0351d711afdeaafdb1435b0fe889a8b4513d7408dc83285799dbe2d1d3100bec",
    );
    let (mut t0, mut d0) = (0.0, 0.0);
    let raw: Vec<RawStroke> = pm5_csv_rows(&text)
        .into_iter()
        .map(|(t, d, spm)| {
            let pace = if d > d0 && t > t0 {
                500.0 * (t - t0) / (d - d0)
            } else {
                0.0
            };
            (t0, d0) = (t, d);
            RawStroke {
                t: (t * 10.0).round(),
                d: (d * 10.0).round(),
                p: (pace * 10.0).round(),
                spm,
                hr: None,
            }
        })
        .collect();
    map_strokes(&raw, Sport::Rower)
}

/// The real logs of `tests/real-logs/`, pinned by the SHA-256 of their
/// sources (its `README.md`).
pub(crate) fn real_logs() -> Vec<RealLog> {
    let pm5 = read(
        "rowerg-ergarcade-pm5-base.csv",
        "a317597705370a523124a64141f9b6d456f2c35f1f8b527774c358db5522b26a",
    );
    let tcx = |name: &'static str, sport: Sport, sha256: &str| {
        let (rows, logbook) = tcx_rows(&read(&format!("{name}.tcx"), sha256));
        RealLog {
            name,
            sport,
            strokes: strokes_of(&rows),
            logbook: Some(logbook),
        }
    };
    vec![
        RealLog {
            name: "rowerg-ergarcade-pm5-base",
            sport: Sport::Rower,
            strokes: strokes_of(&pm5_csv_rows(&pm5)),
            logbook: None,
        },
        tcx(
            "rowerg-jank-workout",
            Sport::Rower,
            "f2d46ddf85e1fba2980ab4dea0a5483da8a92cbcae9495056aadadfc90ff1fb6",
        ),
        tcx(
            "bikeerg-jank-workout",
            Sport::Bike,
            "b38cff1eab1cd680dcd8ca5f62e3c8674629a160e5bc1c3a6bab2c00413db86f",
        ),
    ]
}

/// The Concept2 fixtures of rowplay-studio with stroke rows, as the logbook
/// maps them.
pub(crate) fn fixture_rows() -> Vec<(String, Sport, bool, Vec<Stroke>)> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Fixture {
        raw_strokes: Vec<RawStroke>,
    }
    [
        ("rower-steady", Sport::Rower),
        ("rower-interval", Sport::Rower),
        ("ski-steady", Sport::Skierg),
        ("bike-steady", Sport::Bike),
    ]
    .into_iter()
    .map(|(name, sport)| {
        let file = format!("Concept2/{name}.fixture.json");
        let fixture: Fixture = rowplay_fixtures::load_json(&file).expect("a fixture");
        let strokes = map_strokes(&fixture.raw_strokes, sport);
        (name.to_owned(), sport, true, strokes)
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The readers give each row of its source: the count, the first row
    /// and the last row, as the sources show them.
    #[test]
    fn the_readers_give_the_rows_of_the_sources() {
        let logs = real_logs();
        let row = |log: &RealLog, index: usize| {
            let stroke = log.strokes[index];
            (stroke.t, stroke.d, stroke.spm)
        };
        let [pm5, row_tcx, bike_tcx] = &logs[..] else {
            panic!("three logs")
        };
        assert_eq!(pm5.strokes.len(), 689);
        assert_eq!(row(pm5, 0), (0.7, 2.4, 0.0));
        assert_eq!(row(pm5, 688), (1798.6, 7584.1, 26.0));
        assert_eq!(row_tcx.strokes.len(), 1290);
        assert_eq!(row(row_tcx, 0), (1.0, 2.7, 0.0));
        assert_eq!(row(row_tcx, 1289), (3662.0, 13535.4, 22.0));
        assert_eq!(row_tcx.logbook, Some((3668.9, 13554.0)));
        assert_eq!(bike_tcx.strokes.len(), 2993);
        assert_eq!(row(bike_tcx, 2992), (2167.0, 16253.5, 60.0));
        assert_eq!(bike_tcx.logbook, Some((2167.7, 16256.0)));
        let interval = pm5_csv_rows(&read(
            "rowerg-ergarcade-c2log-overlay.csv",
            "0351d711afdeaafdb1435b0fe889a8b4513d7408dc83285799dbe2d1d3100bec",
        ));
        assert_eq!(interval.len(), 213);
        assert_eq!(interval[0], (0.8, 2.4, 0.0));
        assert_eq!(interval[212], (113.9, 493.2, 38.0));
    }
}
