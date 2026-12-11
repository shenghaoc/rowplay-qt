// SPDX-License-Identifier: GPL-3.0-or-later
//! Ghost "sources" for replay comparison (web `replay/sources.ts`, Studio
//! `ReplayRival*`): a constant pace, or an uploaded CSV / TCX / FIT trace.
//! Each resolves to a `Vec<Stroke>` that the replay renders in the ghost lane
//! via `sample_at`.
//!
//! The web decodes in the browser (`DOMParser`, `DataView`, `File`); here the
//! parsers consume byte slices with Studio's hardening — bounded file size
//! and sample count, quoted CSV read by the `csv` crate, a namespace-insensitive
//! TCX reader over `quick-xml` that rejects DTDs, and FIT decoded by
//! `fitparser`, which also checks the file's CRCs — plus Studio's trace
//! normalisation (sort, one sample per timestamp, no backward distance,
//! zero-based time). No I/O: the platform layer reads the bytes.

use crate::formatting::pace_to_watts_for_sport;
use crate::models::{Sport, Stroke};

/// Rival files are rejected above this size (Studio: 25 MiB).
pub const MAXIMUM_FILE_SIZE_BYTES: usize = 25 * 1024 * 1024;
/// Rival traces are rejected above this many usable samples.
pub const MAXIMUM_ACCEPTED_SAMPLES: usize = 200_000;

/// Errors from rival file import. Messages never include paths or contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RivalParseError {
    /// Input above [`MAXIMUM_FILE_SIZE_BYTES`].
    #[error("rival file exceeds the 25 MiB size limit")]
    FileTooLarge,
    /// The bytes could not be decoded as text.
    #[error("could not read the selected rival file")]
    Unreadable,
    /// No usable samples survived normalisation.
    #[error("no usable samples found in the selected file")]
    UnsupportedOrEmpty,
    /// Fewer than two usable samples.
    #[error("rival file needs at least two usable samples")]
    TooFewSamples,
    /// More than [`MAXIMUM_ACCEPTED_SAMPLES`] usable samples.
    #[error("rival file exceeds the maximum sample count")]
    TooManySamples,
    /// Structurally broken payload (unbalanced markup, bad FIT header, …).
    #[error("rival file is malformed or truncated")]
    Malformed,
}

/// A parsed rival trace plus its display file name (last path component
/// only — never a full path).
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedTrace {
    /// Normalised ghost stroke array.
    pub strokes: Vec<Stroke>,
    /// Display file name (last path component only).
    pub file_name: String,
}

/// Intermediate sample shared by the format decoders before common
/// validation, ordering and pace/power derivation.
#[derive(Debug, Clone, Copy, PartialEq)]
struct RawSample {
    t: f64,
    d: f64,
    pace: Option<f64>,
    spm: Option<f64>,
    hr: Option<f64>,
    watts: Option<f64>,
}

// ── constant pace ────────────────────────────────────────────────────────────

/// A flat-pace pacer ghost over `total_distance` (web `constantPaceGhost` /
/// Studio `constantPaceStrokes`). Two points suffice because `sample_at`
/// interpolates linearly between samples; watts use the sport's PM basis
/// (BikeErg divisor 8).
#[must_use]
pub fn constant_pace_strokes(pace_per_500m: f64, total_distance: f64, sport: Sport) -> Vec<Stroke> {
    if !is_valid_positive_finite(pace_per_500m) || !is_valid_positive_finite(total_distance) {
        return Vec::new();
    }
    let total_time = (total_distance / 500.0) * pace_per_500m;
    if !is_valid_positive_finite(total_time) || total_time >= 1e12 {
        return Vec::new();
    }
    let watts = pace_to_watts_for_sport(sport, pace_per_500m);
    if !watts.is_finite() || watts <= 0.0 {
        return Vec::new();
    }
    vec![
        Stroke {
            t: 0.0,
            d: 0.0,
            pace: pace_per_500m,
            spm: 0.0,
            hr: None,
            watts,
            raw_t: None,
            raw_d: None,
        },
        Stroke {
            t: total_time,
            d: total_distance,
            pace: pace_per_500m,
            spm: 0.0,
            hr: None,
            watts,
            raw_t: None,
            raw_d: None,
        },
    ]
}

/// The web's rower-basis name for [`constant_pace_strokes`].
#[must_use]
pub fn constant_pace_ghost(pace_per_500m: f64, total_distance: f64) -> Vec<Stroke> {
    constant_pace_strokes(pace_per_500m, total_distance, Sport::Rower)
}

fn is_valid_positive_finite(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

// ── dispatch + normalisation ────────────────────────────────────────────────

/// Parse rival file bytes using content detection first, then extension
/// hints (Studio `ReplayRivalFileParser.parse`).
pub fn parse_rival_file(data: &[u8], file_name: &str) -> Result<ParsedTrace, RivalParseError> {
    if data.len() > MAXIMUM_FILE_SIZE_BYTES {
        return Err(RivalParseError::FileTooLarge);
    }
    let last_component = last_path_component(file_name);
    let extension = last_component
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_lowercase())
        .unwrap_or_default();

    // A recognized payload is stronger evidence than a filename hint.
    let raw = if fit::has_plausible_signature(data) {
        fit::parse(data, MAXIMUM_ACCEPTED_SAMPLES)?
    } else if tcx::looks_like_tcx(data) {
        tcx::parse(data, MAXIMUM_ACCEPTED_SAMPLES)?
    } else if extension == "fit" {
        fit::parse(data, MAXIMUM_ACCEPTED_SAMPLES)?
    } else if extension == "tcx" {
        tcx::parse(data, MAXIMUM_ACCEPTED_SAMPLES)?
    } else {
        csv::parse(data, MAXIMUM_ACCEPTED_SAMPLES)?
    };

    let strokes = finalize(raw)?;
    Ok(ParsedTrace {
        strokes,
        file_name: last_component,
    })
}

/// Last path component only (`/` and `\` separators); never a full path.
fn last_path_component(file_name: &str) -> String {
    let trimmed = file_name.trim();
    match trimmed.rsplit(['/', '\\']).next() {
        Some(component) if !component.is_empty() => component.to_string(),
        _ => trimmed.to_string(),
    }
}

/// Common normalisation (Studio `ReplayRivalFileParser.finalize`): keep
/// finite, non-negative samples; sort by time (ties: farthest distance, then
/// input order); keep one deterministic sample per timestamp; drop backward
/// distance; re-base time to the first sample; resolve pace from deltas when
/// missing and watts from pace.
fn finalize(mut raw: Vec<RawSample>) -> Result<Vec<Stroke>, RivalParseError> {
    let mut points: Vec<(usize, RawSample)> = Vec::with_capacity(raw.len());
    for (offset, sample) in raw.drain(..).enumerate() {
        if sample.t.is_finite() && sample.d.is_finite() && sample.d >= 0.0 && sample.t >= 0.0 {
            points.push((offset, sample));
        }
    }
    points.sort_by(|(offset_a, a), (offset_b, b)| {
        a.t.partial_cmp(&b.t)
            .unwrap_or(std::cmp::Ordering::Equal)
            // Farthest distance first so the dedupe below keeps it.
            .then_with(|| b.d.partial_cmp(&a.d).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| offset_a.cmp(offset_b))
    });

    let mut cleaned: Vec<RawSample> = Vec::with_capacity(points.len());
    for (_, sample) in points {
        if let Some(last) = cleaned.last() {
            if sample.t == last.t {
                continue;
            }
            if sample.d < last.d {
                continue;
            }
        }
        cleaned.push(sample);
        if cleaned.len() > MAXIMUM_ACCEPTED_SAMPLES {
            return Err(RivalParseError::TooManySamples);
        }
    }

    if cleaned.is_empty() {
        return Err(RivalParseError::UnsupportedOrEmpty);
    }
    if cleaned.len() < 2 {
        return Err(RivalParseError::TooFewSamples);
    }

    let first_time = cleaned[0].t;
    let mut output: Vec<Stroke> = Vec::with_capacity(cleaned.len());
    for (index, sample) in cleaned.iter().enumerate() {
        let time = sample.t - first_time;
        if !time.is_finite() || time < 0.0 {
            continue;
        }
        let resolved_pace = if let Some(pace) = sample.pace {
            pace
        } else if index > 0 {
            let previous = &cleaned[index - 1];
            let distance_delta = sample.d - previous.d;
            let time_delta = sample.t - previous.t;
            if distance_delta > 0.0 && time_delta > 0.0 {
                time_delta / (distance_delta / 500.0)
            } else if let Some(last) = output.last() {
                last.pace
            } else {
                0.0
            }
        } else {
            0.0
        };
        let safe_pace = if resolved_pace.is_finite() && resolved_pace >= 0.0 {
            resolved_pace
        } else {
            0.0
        };
        let watts = match sample.watts {
            Some(value) if value.is_finite() && value > 0.0 => value,
            _ => {
                let derived = pace_to_watts_for_sport(Sport::Rower, safe_pace);
                if derived.is_finite() && derived > 0.0 {
                    derived
                } else {
                    0.0
                }
            }
        };
        let cadence = match sample.spm {
            Some(value) if value.is_finite() && value >= 0.0 => value,
            _ => 0.0,
        };
        let heart_rate = match sample.hr {
            Some(value) if value > 0.0 => Some(value),
            _ => None,
        };
        output.push(Stroke {
            t: time,
            d: sample.d,
            pace: safe_pace,
            spm: cadence,
            hr: heart_rate,
            watts,
            raw_t: None,
            raw_d: None,
        });
    }

    if output.len() > MAXIMUM_ACCEPTED_SAMPLES {
        return Err(RivalParseError::TooManySamples);
    }
    if output.is_empty() {
        return Err(RivalParseError::UnsupportedOrEmpty);
    }
    if output.len() < 2 {
        return Err(RivalParseError::TooFewSamples);
    }
    Ok(output)
}

// ── CSV ─────────────────────────────────────────────────────────────────────

/// CSV traces with flexible column detection (web `parseCsv` + Studio's
/// strict clock parsing). The rows are read by the `csv` crate (RFC 4180:
/// quoted commas and line breaks, doubled quotes), which owns the quoting
/// and the byte order mark: nothing here reads a quote before it does.
mod csv {
    use std::borrow::Cow;

    use super::{RawSample, RivalParseError};

    pub fn parse(data: &[u8], sample_limit: usize) -> Result<Vec<RawSample>, RivalParseError> {
        let text = decode_text(data);
        parse_text(&text, sample_limit)
    }

    /// UTF-8 with a Latin-1 fallback, so any byte stream decodes (web
    /// `file.text()`; Studio's UTF-8/ISO-Latin-1 ladder).
    fn decode_text(data: &[u8]) -> String {
        String::from_utf8_lossy(data).into_owned()
    }

    fn parse_text(text: &str, sample_limit: usize) -> Result<Vec<RawSample>, RivalParseError> {
        let mut did_read_header = false;
        let mut ti: isize = -1;
        let mut di: isize = -1;
        let mut pi: isize = -1;
        let mut hi: isize = -1;
        let mut si: isize = -1;
        let mut wi: isize = -1;
        let mut out: Vec<RawSample> = Vec::new();

        let text = normalise_line_breaks(text);
        let mut reader = ::csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .trim(::csv::Trim::All)
            .from_reader(text.as_bytes());

        for row in reader.records() {
            let columns = row.map_err(|_| RivalParseError::Malformed)?;
            // Blank rows are skipped (the reader already skips empty lines).
            if columns.len() <= 1 && columns.iter().all(str::is_empty) {
                continue;
            }
            if !did_read_header {
                let header: Vec<String> = columns.iter().map(|c| c.trim().to_lowercase()).collect();
                // Prefer exact/token matches so "timestamp" does not steal
                // elapsed time and "parameter" does not steal distance.
                ti = find_header(
                    &header,
                    &["elapsed", "elapsedtime", "seconds", "timer", "time"],
                    &["stamp", "date", "day", "zone", "clock", "local", "utc"],
                );
                di = find_header(
                    &header,
                    &[
                        "distance",
                        "distancemeters",
                        "distancemetres",
                        "dist",
                        "meters",
                        "metres",
                        "meter",
                        "metre",
                    ],
                    &["parameter", "diameter"],
                );
                pi = find_header(&header, &["avgpace", "averagepace", "pace"], &[]);
                hi = find_header(
                    &header,
                    &["heart_rate", "heartrate", "hr", "bpm", "heart"],
                    &[],
                );
                si = find_header(
                    &header,
                    &["stroke_rate", "strokerate", "stroke rate", "spm", "cadence"],
                    &[],
                );
                if si < 0 {
                    if let Some(rate_index) = header
                        .iter()
                        .enumerate()
                        .find(|(index, column)| {
                            *index as isize != hi
                                && header_tokens(column).contains(&"rate".to_string())
                                && !header_tokens(column).contains(&"heart".to_string())
                        })
                        .map(|(index, _)| index)
                    {
                        si = rate_index as isize;
                    }
                }
                wi = find_header(
                    &header,
                    &["powerwatts", "averagepower", "watts", "watt", "power"],
                    &[],
                );
                did_read_header = true;
                continue;
            }

            if ti < 0 || di < 0 {
                continue;
            }
            let t = parse_clock(columns.get(ti as usize));
            let d = number_or_nan(columns.get(di as usize));
            if !t.is_finite() || !d.is_finite() {
                continue;
            }
            let pace = if pi >= 0 {
                parse_clock(columns.get(pi as usize))
            } else {
                f64::NAN
            };
            out.push(RawSample {
                t,
                d,
                pace: if pace.is_finite() && pace > 0.0 {
                    Some(pace)
                } else {
                    None
                },
                spm: if si >= 0 {
                    optional_number(columns.get(si as usize))
                } else {
                    None
                },
                hr: if hi >= 0 {
                    optional_positive_int(columns.get(hi as usize))
                } else {
                    None
                },
                watts: if wi >= 0 {
                    optional_number(columns.get(wi as usize))
                } else {
                    None
                },
            });
            if out.len() > sample_limit {
                return Err(RivalParseError::TooManySamples);
            }
        }
        Ok(out)
    }

    /// Studio's reader also ends a row on the other Unicode line breaks;
    /// the `csv` crate ends one on `\n`, `\r` and `\r\n` only.
    fn normalise_line_breaks(text: &str) -> Cow<'_, str> {
        const OTHER_BREAKS: [char; 5] = ['\u{0b}', '\u{0c}', '\u{85}', '\u{2028}', '\u{2029}'];
        if text.contains(OTHER_BREAKS) {
            Cow::Owned(text.replace(OTHER_BREAKS, "\n"))
        } else {
            Cow::Borrowed(text)
        }
    }

    /// Numeric seconds, or an "M:SS(.t)" / "H:MM:SS" clock string (web
    /// `parseClock` with Studio's strict field validation).
    fn parse_clock(value: Option<&str>) -> f64 {
        let Some(value) = value else { return f64::NAN };
        let text = value.trim();
        if text.is_empty() {
            return f64::NAN;
        }
        if text.contains(':') {
            let raw_parts: Vec<&str> = text.split(':').collect();
            if !(2..=3).contains(&raw_parts.len()) {
                return f64::NAN;
            }
            let mut parts: Vec<f64> = Vec::with_capacity(raw_parts.len());
            for raw in &raw_parts {
                let component = raw.trim();
                if component.is_empty() {
                    return f64::NAN;
                }
                match component.parse::<f64>() {
                    Ok(number) if number.is_finite() && number >= 0.0 => parts.push(number),
                    _ => return f64::NAN,
                }
            }
            // All components but the last must be integral; seconds < 60;
            // minutes < 60 in the H:MM:SS form.
            if parts[..parts.len() - 1].iter().any(|p| p.trunc() != *p) {
                return f64::NAN;
            }
            let seconds = parts[parts.len() - 1];
            if seconds >= 60.0 {
                return f64::NAN;
            }
            if parts.len() == 3 && parts[1] >= 60.0 {
                return f64::NAN;
            }
            let total = parts.iter().fold(0.0, |acc, p| acc * 60.0 + p);
            if total.is_finite() { total } else { f64::NAN }
        } else {
            match normalized_number_string(text).parse::<f64>() {
                Ok(number) if number.is_finite() => number,
                _ => f64::NAN,
            }
        }
    }

    fn number_or_nan(value: Option<&str>) -> f64 {
        match value.map(|v| normalized_number_string(v).parse::<f64>()) {
            Some(Ok(number)) if number.is_finite() => number,
            _ => f64::NAN,
        }
    }

    fn optional_number(value: Option<&str>) -> Option<f64> {
        match value.map(|v| normalized_number_string(v).parse::<f64>()) {
            Some(Ok(number)) if number.is_finite() => Some(number),
            _ => None,
        }
    }

    fn optional_positive_int(value: Option<&str>) -> Option<f64> {
        let number = optional_number(value)?;
        if number > 0.0 {
            Some(number.round())
        } else {
            None
        }
    }

    /// European decimal commas vs dots, thousand separators
    /// (Studio `normalizedNumberString`).
    fn normalized_number_string(value: &str) -> String {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return trimmed.to_string();
        }
        let has_dot = trimmed.contains('.');
        let has_comma = trimmed.contains(',');
        if has_dot && has_comma {
            // The later separator is the decimal one.
            let last_dot = trimmed.rfind('.').expect("has dot");
            let last_comma = trimmed.rfind(',').expect("has comma");
            if last_comma > last_dot {
                return trimmed.replace('.', "").replace(',', ".");
            }
            return trimmed.replace(',', "");
        }
        if has_comma {
            let parts: Vec<&str> = trimmed.split(',').collect();
            if parts.len() == 2
                && (1..=2).contains(&parts[1].len())
                && parts[0]
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '+' || c == '-')
                && parts[1].chars().all(|c| c.is_ascii_digit())
            {
                return format!("{}.{}", parts[0], parts[1]);
            }
            return trimmed.replace(',', "");
        }
        trimmed.to_string()
    }

    /// Exact match first, then token match; rejects columns that also carry
    /// disambiguating tokens (e.g. `timestamp` when looking for `time`).
    fn find_header(header: &[String], names: &[&str], rejected_tokens: &[&str]) -> isize {
        for name in names {
            if let Some(index) = header.iter().position(|column| column == name) {
                return index as isize;
            }
        }
        for name in names {
            if let Some(index) = header.iter().position(|column| {
                let tokens = header_tokens(column);
                (tokens.iter().any(|t| t == name) || column == name)
                    && !rejected_tokens
                        .iter()
                        .any(|token| tokens.iter().any(|t| t == token) || column.contains(token))
            }) {
                return index as isize;
            }
        }
        for name in names {
            if name.contains(' ') || name.contains('_') {
                let needle = name.replace('_', " ");
                if let Some(index) = header
                    .iter()
                    .position(|column| column.replace('_', " ").contains(&needle))
                {
                    return index as isize;
                }
            }
        }
        -1
    }

    fn header_tokens(column: &str) -> Vec<String> {
        column
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(String::from)
            .collect()
    }
}

// ── TCX (Garmin Training Center XML) ────────────────────────────────────────

/// Namespace-insensitive TCX decoder over `quick-xml`'s event reader, which
/// expands no entities beyond XML's own and never reads a DTD. On top of it,
/// Studio's structural hardening: a DOCTYPE, a second root or an unclosed
/// element fails the file. Timezone-less ISO timestamps are UTC (web
/// behaviour).
mod tcx {
    use quick_xml::Reader;
    use quick_xml::events::Event;

    use crate::datetime::parse_instant_millis;

    use super::{RawSample, RivalParseError};

    pub fn looks_like_tcx(data: &[u8]) -> bool {
        let probe: String = data.iter().take(4096).map(|&b| b as char).collect();
        let probe = probe.trim_start_matches('\u{feff}').to_lowercase();
        // Local-name style matching also catches prefixed roots
        // (`<t:TrainingCenterDatabase>`).
        probe.contains("trainingcenterdatabase") || probe.contains("trackpoint")
    }

    pub fn parse(data: &[u8], sample_limit: usize) -> Result<Vec<RawSample>, RivalParseError> {
        let text = decode_text(data);
        let mut scanner = Scanner::new(&text);
        let mut samples: Vec<RawSample> = Vec::new();
        let mut root_count = 0_usize;

        let mut pending: Option<PendingTrackpoint> = None;
        let mut current_element: Option<String> = None;
        let mut text_buffer = String::new();
        let mut inside_heart_rate = false;
        let mut element_stack: Vec<String> = Vec::new();

        loop {
            match scanner.next_token()? {
                Some(Token::Open { name, self_closing }) => {
                    if element_stack.is_empty() {
                        root_count += 1;
                        if root_count > 1 {
                            return Err(RivalParseError::Malformed);
                        }
                    }
                    if name == "trackpoint" && !self_closing {
                        pending = Some(PendingTrackpoint::default());
                    }
                    if !self_closing {
                        element_stack.push(name.clone());
                        if name == "heartratebpm" {
                            inside_heart_rate = true;
                        }
                        if pending.is_some() {
                            current_element = Some(name);
                            text_buffer.clear();
                        }
                    } else if name == "trackpoint" {
                        pending = None;
                        current_element = None;
                        text_buffer.clear();
                    }
                }
                Some(Token::Text(chunk)) => {
                    if pending.is_some() && current_element.is_some() {
                        text_buffer.push_str(&chunk);
                    }
                }
                Some(Token::Close { name }) => {
                    match element_stack.last() {
                        Some(top) if *top == name => {
                            element_stack.pop();
                        }
                        _ => return Err(RivalParseError::Malformed),
                    }
                    if let Some(point) = pending.as_mut() {
                        let value = text_buffer.trim().to_string();
                        match name.as_str() {
                            "time" => point.time = (!value.is_empty()).then_some(value),
                            "distancemeters" => point.distance = finite_double(&value),
                            "cadence" => point.cadence = finite_double(&value),
                            "watts" => point.watts = finite_double(&value),
                            "value" if inside_heart_rate => {
                                if let Some(hr) = finite_double(&value) {
                                    if hr > 0.0 {
                                        point.heart_rate = Some(hr.round());
                                    }
                                }
                            }
                            "heartratebpm" => {
                                inside_heart_rate = false;
                            }
                            "trackpoint" => {
                                let finished = pending.take().unwrap_or_default();
                                if let (Some(time), Some(distance)) =
                                    (finished.time.as_deref(), finished.distance)
                                {
                                    if let Some(seconds) = seconds_since_epoch(time) {
                                        samples.push(RawSample {
                                            t: seconds,
                                            d: distance,
                                            pace: None,
                                            spm: finished.cadence,
                                            hr: finished.heart_rate,
                                            watts: finished.watts,
                                        });
                                        if samples.len() > sample_limit {
                                            return Err(RivalParseError::TooManySamples);
                                        }
                                    }
                                }
                                current_element = None;
                                text_buffer.clear();
                                continue;
                            }
                            _ => {}
                        }
                        current_element = None;
                        text_buffer.clear();
                    } else if name == "heartratebpm" {
                        inside_heart_rate = false;
                    }
                }
                Some(Token::Ignored) => {}
                None => break,
            }
        }

        if !element_stack.is_empty() || root_count != 1 {
            return Err(RivalParseError::Malformed);
        }
        Ok(samples)
    }

    fn decode_text(data: &[u8]) -> String {
        String::from_utf8_lossy(data).into_owned()
    }

    #[derive(Default)]
    struct PendingTrackpoint {
        time: Option<String>,
        distance: Option<f64>,
        cadence: Option<f64>,
        heart_rate: Option<f64>,
        watts: Option<f64>,
    }

    fn finite_double(text: &str) -> Option<f64> {
        match text.trim().parse::<f64>() {
            Ok(value) if value.is_finite() => Some(value),
            _ => None,
        }
    }

    /// ISO-8601 with offset / `Z`, plus the naive-as-UTC fallback (web
    /// `parseTcx`'s regex + `parseInstantMillis`).
    fn seconds_since_epoch(text: &str) -> Option<f64> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        let mut ms = parse_instant_millis(trimmed);
        if !ms.is_finite() && looks_like_naive_iso8601(trimmed) {
            let utc = if trimmed.ends_with('Z') {
                trimmed.to_string()
            } else {
                format!("{trimmed}Z")
            };
            ms = parse_instant_millis(&utc);
        }
        if ms.is_finite() {
            Some(ms / 1000.0)
        } else {
            None
        }
    }

    fn looks_like_naive_iso8601(text: &str) -> bool {
        let bytes = text.as_bytes();
        if bytes.len() < 19 {
            return false;
        }
        bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b'-',
            10 => *byte == b'T',
            13 | 16 => *byte == b':',
            _ => byte.is_ascii_digit(),
        })
    }

    enum Token {
        Open { name: String, self_closing: bool },
        Close { name: String },
        Text(String),
        Ignored,
    }

    /// The document as the tokens the trackpoint reader needs: element names
    /// are lowercased local names (prefix stripped), text has XML's
    /// predefined and character references resolved, and comments,
    /// processing instructions and the declaration are ignored.
    struct Scanner<'a> {
        reader: Reader<&'a [u8]>,
    }

    impl<'a> Scanner<'a> {
        fn new(text: &'a str) -> Self {
            Scanner {
                reader: Reader::from_str(text.trim_start_matches('\u{feff}')),
            }
        }

        fn next_token(&mut self) -> Result<Option<Token>, RivalParseError> {
            let event = self
                .reader
                .read_event()
                .map_err(|_| RivalParseError::Malformed)?;
            Ok(Some(match event {
                // Studio refuses any DTD outright.
                Event::DocType(_) => return Err(RivalParseError::Malformed),
                Event::Start(start) => Token::Open {
                    name: start.local_name().as_ref().to_lowercase(),
                    self_closing: false,
                },
                Event::Empty(start) => Token::Open {
                    name: start.local_name().as_ref().to_lowercase(),
                    self_closing: true,
                },
                Event::End(end) => Token::Close {
                    name: end.local_name().as_ref().to_lowercase(),
                },
                Event::Text(text) => Token::Text(text.xml10_content().into_owned()),
                Event::CData(data) => Token::Text(data.xml10_content().into_owned()),
                Event::GeneralRef(reference) => {
                    let resolved = match reference.resolve_char_ref() {
                        Ok(Some(character)) => Some(character.to_string()),
                        Ok(None) => quick_xml::escape::resolve_predefined_entity(&reference)
                            .map(str::to_owned),
                        Err(_) => None,
                    };
                    // Any other reference stays as written, so the field it
                    // sits in reads as text, not a number.
                    Token::Text(resolved.unwrap_or_else(|| format!("&{};", &*reference)))
                }
                Event::Eof => return Ok(None),
                Event::Comment(_) | Event::Decl(_) | Event::PI(_) => Token::Ignored,
            }))
        }
    }
}

// ── FIT (binary; decoded by `fitparser`) ────────────────────────────────────

/// FIT record messages for rivals (web `parseFit`). `fitparser` decodes the
/// file against the FIT profile: headers and both CRCs, definitions in either
/// byte order, developer fields, invalid-value sentinels, scaling, components
/// and compressed timestamps. This module sniffs the header, bounds the
/// sample count and picks the record fields a rival trace uses. It keeps
/// four rules of its own:
///
/// - `fitparser` is given each file's declared data section and no more, so
///   a message that crosses the declared end fails the file;
/// - a developer field never stands in for a native one;
/// - a compressed timestamp needs a full timestamp before it, and field 253
///   is one only when `fitparser` decodes it as a timestamp;
/// - a record's native `enhanced_speed` comes before its `speed`.
///
/// A file whose data section is complete but whose CRC trailer is absent is
/// read, as `fitparser::from_bytes` reads it; a trailer that is present must
/// match.
mod fit {
    use fitparser::de::{FitObject, FitStreamProcessor};
    use fitparser::profile::MesgNum;
    use fitparser::{FitDataField, FitDataRecord, Value};

    use super::{RawSample, RivalParseError};

    /// The field number of a full timestamp, on every message that has one.
    const TIMESTAMP_FIELD: u8 = 253;
    /// A record's `speed` and `enhanced_speed` field numbers.
    const SPEED_FIELD: u8 = 6;
    const ENHANCED_SPEED_FIELD: u8 = 73;

    /// The record fields a rival trace uses, already scaled by the profile.
    #[derive(Default)]
    struct Record {
        timestamp: Option<i64>,
        distance: Option<f64>,
        speed: Option<f64>,
        enhanced_speed: Option<f64>,
        power: Option<f64>,
        cadence: Option<f64>,
        heart_rate: Option<f64>,
    }

    impl Record {
        fn from_fields<'a>(decoded: impl Iterator<Item = &'a FitDataField>) -> Self {
            let mut fields = Self::default();
            for field in decoded {
                let value = field.value();
                match field.name() {
                    "timestamp" => fields.timestamp = timestamp_seconds(value),
                    "distance" => fields.distance = number(value),
                    "speed" => fields.speed = number(value),
                    "enhanced_speed" => fields.enhanced_speed = number(value),
                    "power" => fields.power = number(value),
                    "cadence" => fields.cadence = number(value),
                    "heart_rate" => fields.heart_rate = number(value),
                    _ => {}
                }
            }
            fields
        }
    }

    /// A decoded message's own fields, and the timestamp `fitparser` works
    /// out from a compressed header. `fitparser` appends two things after a
    /// message's own fields: the raw message's developer fields, under
    /// whatever names their descriptions give, then that timestamp. A
    /// developer field named `distance` is not the record's distance (its
    /// unit and scale are its developer's), so the developer fields are left
    /// out.
    fn own_fields(
        decoded: &FitDataRecord,
        developer_field_count: usize,
        has_compressed_timestamp: bool,
    ) -> (&[FitDataField], &[FitDataField]) {
        let all = decoded.fields();
        let (rest, compressed_timestamp) =
            all.split_at(all.len() - usize::from(has_compressed_timestamp && !all.is_empty()));
        let own = &rest[..rest.len().saturating_sub(developer_field_count)];
        (own, compressed_timestamp)
    }

    /// Content sniffing requires a structurally plausible FIT header, not
    /// merely the four `.FIT` bytes, which can occur in ordinary CSV.
    pub fn has_plausible_signature(data: &[u8]) -> bool {
        if data.len() < 12 {
            return false;
        }
        let header_size = data[0] as usize;
        if !(12..=64).contains(&header_size) || header_size > data.len() {
            return false;
        }
        if &data[8..12] != b".FIT" {
            return false;
        }
        let data_size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize;
        data_size <= data.len() - header_size
    }

    pub fn parse(data: &[u8], sample_limit: usize) -> Result<Vec<RawSample>, RivalParseError> {
        if !has_plausible_signature(data) {
            return Err(RivalParseError::Malformed);
        }
        let mut processor = FitStreamProcessor::new();
        let mut remaining = data;
        let mut records: Vec<Record> = Vec::new();
        // One pass per FIT file in the input: chained files follow each other.
        while !remaining.is_empty() {
            let (after_header, first) = next_object(&mut processor, remaining)?;
            let FitObject::Header(header) = first else {
                return Err(RivalParseError::Malformed);
            };
            // `fitparser` gets the declared data section and nothing after
            // it, so a message that crosses the declared end fails the file.
            let data_size =
                usize::try_from(header.data_size()).map_err(|_| RivalParseError::Malformed)?;
            if data_size > after_header.len() {
                return Err(RivalParseError::Malformed);
            }
            let (mut messages, after_data) = after_header.split_at(data_size);
            // Whether `fitparser`'s base for compressed timestamps is a real
            // time. It starts at zero, and a field 253 it cannot read as a
            // number sets it back to zero.
            let mut has_timestamp_base = false;
            while !messages.is_empty() {
                let (rest, object) = next_object(&mut processor, messages)?;
                messages = rest;
                let mut message = match object {
                    FitObject::DataMessage(message) => message,
                    FitObject::DefinitionMessage(_) => continue,
                    FitObject::Header(_) | FitObject::Crc(_) => {
                        return Err(RivalParseError::Malformed);
                    }
                };
                let has_compressed_timestamp = message.time_offset().is_some();
                if has_compressed_timestamp && !has_timestamp_base {
                    return Err(RivalParseError::Malformed);
                }
                let has_full_timestamp = message.fields().contains_key(&TIMESTAMP_FIELD);
                let developer_field_count = message.developer_fields().len();
                // The native `enhanced_speed` comes first. `fitparser` also
                // expands a native `speed` into a field of that name, and
                // with both it gives two, in hash-map order; without the
                // `speed` it gives the native one alone.
                if MesgNum::from(message.global_message_number()) == MesgNum::Record
                    && message.fields().contains_key(&ENHANCED_SPEED_FIELD)
                {
                    message.fields_mut().remove(&SPEED_FIELD);
                }
                // Every message is decoded, because a timestamp on any of
                // them is the base for a later compressed timestamp.
                let decoded = processor
                    .decode_message(message)
                    .map_err(|_| RivalParseError::Malformed)?;
                let (own, compressed_timestamp) =
                    own_fields(&decoded, developer_field_count, has_compressed_timestamp);
                if has_full_timestamp {
                    has_timestamp_base = own.iter().any(|field| {
                        field.number() == TIMESTAMP_FIELD
                            && matches!(field.value(), Value::Timestamp(_))
                    });
                }
                if decoded.kind() != MesgNum::Record {
                    continue;
                }
                let record = Record::from_fields(own.iter().chain(compressed_timestamp));
                if record.timestamp.is_some() {
                    records.push(record);
                    if records.len() > sample_limit {
                        return Err(RivalParseError::TooManySamples);
                    }
                }
            }
            // The CRC trailer is checked when it is there; a file that ends
            // with its data section is read (see the module's note).
            if after_data.is_empty() {
                break;
            }
            let (trailer, next_file) = after_data.split_at(after_data.len().min(2));
            let (_, last) = next_object(&mut processor, trailer)?;
            if !matches!(last, FitObject::Crc(_)) {
                return Err(RivalParseError::Malformed);
            }
            // Chained files restart their CRC, definitions and base.
            processor.reset();
            remaining = next_file;
        }

        let Some(first_timestamp) = records.iter().filter_map(|r| r.timestamp).min() else {
            return Ok(Vec::new());
        };

        let mut output: Vec<RawSample> = Vec::with_capacity(records.len());
        for record in &records {
            let (Some(timestamp), Some(distance)) = (record.timestamp, record.distance) else {
                continue;
            };
            let speed = record.enhanced_speed.or(record.speed);
            let pace = speed.filter(|s| *s > 0.0).map(|s| 500.0 / s);
            #[allow(clippy::cast_precision_loss, reason = "FIT timestamps are u32 seconds")]
            let time = (timestamp - first_timestamp) as f64;
            if time.is_finite() && distance.is_finite() {
                output.push(RawSample {
                    t: time,
                    d: distance,
                    pace,
                    spm: record.cadence,
                    hr: record.heart_rate,
                    watts: record.power,
                });
            }
        }
        Ok(output)
    }

    fn next_object<'a>(
        processor: &mut FitStreamProcessor,
        input: &'a [u8],
    ) -> Result<(&'a [u8], FitObject), RivalParseError> {
        processor
            .deserialize_next(input)
            .map_err(|_| RivalParseError::Malformed)
    }

    /// Seconds since the Unix epoch. `fitparser` hands timestamps over as
    /// `chrono` date-times; only the instant is used, never the zone.
    fn timestamp_seconds(value: &Value) -> Option<i64> {
        match value {
            Value::Timestamp(instant) => Some(instant.timestamp()),
            _ => None,
        }
    }

    fn number(value: &Value) -> Option<f64> {
        let number: f64 = value.clone().try_into().ok()?;
        number.is_finite().then_some(number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_point(pace: f64) -> Vec<Stroke> {
        constant_pace_strokes(pace, 2000.0, Sport::Rower)
    }

    #[test]
    fn constant_pace_ghost_matches_the_web_shape() {
        let strokes = two_point(120.0);
        assert_eq!(strokes.len(), 2);
        assert_eq!(strokes[0].t, 0.0);
        assert_eq!(strokes[0].d, 0.0);
        assert!((strokes[1].t - 480.0).abs() < 1e-9);
        assert_eq!(strokes[1].d, 2000.0);
        assert_eq!(strokes[0].pace, 120.0);
        assert_eq!(strokes[1].pace, 120.0);
        assert!(strokes[0].watts > 0.0);
        assert_eq!(strokes[0].spm, 0.0);
    }

    #[test]
    fn constant_pace_rejects_degenerate_inputs() {
        assert!(two_point(0.0).is_empty());
        assert!(two_point(-10.0).is_empty());
        assert!(constant_pace_strokes(120.0, -100.0, Sport::Rower).is_empty());
        assert!(constant_pace_strokes(120.0, 0.0, Sport::Rower).is_empty());
    }

    #[test]
    fn constant_pace_scales_bike_watts() {
        let bike = constant_pace_strokes(120.0, 2000.0, Sport::Bike);
        let rower = constant_pace_strokes(120.0, 2000.0, Sport::Rower);
        assert!(bike[0].watts > 0.0);
        assert!(bike[0].watts < rower[0].watts);
        assert!((bike[0].watts - rower[0].watts / 8.0).abs() < 1e-9);
    }

    #[test]
    fn csv_parses_basic_columns() {
        let text = "time,distance,pace,stroke_rate,heart_rate\n0,0,2:00,28,140\n10,50,1:58,30,145\n20,100,1:56,32,150\n";
        let trace = parse_rival_file(text.as_bytes(), "workout.csv").unwrap();
        assert_eq!(trace.file_name, "workout.csv");
        assert_eq!(trace.strokes.len(), 3);
        assert_eq!(trace.strokes[0].pace, 120.0);
        assert_eq!(trace.strokes[1].hr, Some(145.0));
        assert_eq!(trace.strokes[1].spm, 30.0);
    }

    #[test]
    fn csv_derives_pace_from_distance_and_time() {
        let text = "time,distance,heart_rate\n0,0,140\n10,50,145\n20,100,150\n";
        let trace = parse_rival_file(text.as_bytes(), "no-pace.csv").unwrap();
        assert_eq!(trace.strokes.len(), 3);
        assert!((trace.strokes[1].pace - 100.0).abs() < 1e-9);
        assert!(trace.strokes[1].watts > 0.0);
    }

    #[test]
    fn csv_clock_formats() {
        let text = "time,distance\n0:00,0\n0:10,50\n0:20,100\n";
        let trace = parse_rival_file(text.as_bytes(), "clock.csv").unwrap();
        assert_eq!(trace.strokes.len(), 3);
        assert!((trace.strokes[1].t - 10.0).abs() < 1e-9);

        let long_text = "time,distance\n0:00:00,0\n0:00:10,50\n0:01:00,500\n";
        let long_trace = parse_rival_file(long_text.as_bytes(), "long.csv").unwrap();
        assert!((long_trace.strokes[1].t - 10.0).abs() < 1e-9);
        assert!((long_trace.strokes[2].t - 60.0).abs() < 1e-9);
    }

    #[test]
    fn csv_rejects_missing_columns_and_header_only() {
        let text = "pace,heart_rate\n2:00,140\n1:58,145\n";
        assert!(parse_rival_file(text.as_bytes(), "incomplete.csv").is_err());
        let empty = "time,distance\n";
        assert!(parse_rival_file(empty.as_bytes(), "empty.csv").is_err());
    }

    #[test]
    fn csv_handles_quoted_fields() {
        let text = "time,distance,label\n0,0,\"hello, world\"\n10,50,\"row\"\n";
        let trace = parse_rival_file(text.as_bytes(), "quoted.csv").unwrap();
        assert_eq!(trace.strokes.len(), 2);
        let rows = |csv: &str| -> Vec<(f64, f64)> {
            let read = parse_rival_file(csv.as_bytes(), "rows.csv").unwrap();
            read.strokes.iter().map(|s| (s.t, s.d)).collect()
        };
        // The `csv` crate owns the quoting, and these are its readings.
        // A quote that never closes takes the rest of the input as its field,
        // so the rows after it are not rows.
        let open = "time,distance\n0,0\n10,50\n20,60,\"open\n30,70\n40,80\n";
        assert_eq!(rows(open), vec![(0.0, 0.0), (10.0, 50.0), (20.0, 60.0)]);
        // A quote opens a field only as its first character. After white
        // space it is text, and the row is skipped as not a number.
        let spaced = "time,distance\n0,0\n10, \"50\"\n20,60\n";
        assert_eq!(rows(spaced), vec![(0.0, 0.0), (20.0, 60.0)]);
        // Text after a closing quote joins the field.
        let trailing = "time,distance\n0,0\n10,\"5\"0\n";
        assert_eq!(rows(trailing), vec![(0.0, 0.0), (10.0, 50.0)]);
        // A byte order mark is not part of the first field, quoted or not.
        for marked in [
            "\u{feff}time,distance\n0,0\n10,50\n",
            "\u{feff}\"label\n\",time,distance\nx,0,0\nx,10,50\n",
        ] {
            assert_eq!(rows(marked), vec![(0.0, 0.0), (10.0, 50.0)]);
        }
        // A quoted line break and a doubled quote stay inside their field.
        let multiline = "time,distance,label\n0,0,\"two\nlines\"\n10,50,\"say \"\"hi\"\"\"\n";
        let multiline_trace = parse_rival_file(multiline.as_bytes(), "multiline.csv").unwrap();
        assert_eq!(multiline_trace.strokes.len(), 2);
        // Windows and old Mac line endings, and Unicode line separators.
        for (name, line_text) in [
            ("crlf.csv", "time,distance\r\n0,0\r\n10,50\r\n"),
            ("cr.csv", "time,distance\r0,0\r10,50\r"),
            ("ls.csv", "time,distance\u{2028}0,0\u{2028}10,50\u{2028}"),
        ] {
            let line_trace = parse_rival_file(line_text.as_bytes(), name).unwrap();
            assert_eq!(line_trace.strokes.len(), 2, "{name}");
        }
    }

    #[test]
    fn tcx_parses_trackpoints_with_namespaces() {
        let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<TrainingCenterDatabase xmlns="http://www.garmin.com/xmlschemas/TrainingCenterDatabase/v2">
  <Activities><Activity Sport="Biking"><Lap><Track>
    <Trackpoint>
      <Time>2024-01-01T12:00:00Z</Time>
      <DistanceMeters>0</DistanceMeters>
      <Cadence>28</Cadence>
      <HeartRateBpm><Value>140</Value></HeartRateBpm>
      <Watts>200</Watts>
    </Trackpoint>
    <Trackpoint>
      <Time>2024-01-01T12:00:10Z</Time>
      <DistanceMeters>50</DistanceMeters>
      <Cadence>30</Cadence>
      <HeartRateBpm><Value>145</Value></HeartRateBpm>
      <Watts>210</Watts>
    </Trackpoint>
  </Track></Lap></Activity></Activities>
</TrainingCenterDatabase>"#;
        let trace = parse_rival_file(text.as_bytes(), "workout.tcx").unwrap();
        assert_eq!(trace.strokes.len(), 2);
        assert_eq!(trace.strokes[0].t, 0.0);
        assert!((trace.strokes[1].t - 10.0).abs() < 1e-6);
        assert_eq!(trace.strokes[1].hr, Some(145.0));
        assert_eq!(trace.strokes[1].spm, 30.0);
        assert_eq!(trace.strokes[1].watts, 210.0);
    }

    #[test]
    fn tcx_treats_timezone_less_timestamps_as_utc() {
        let text = "<TrainingCenterDatabase><Trackpoint><Time>2024-06-01T08:00:00</Time><DistanceMeters>0</DistanceMeters></Trackpoint><Trackpoint><Time>2024-06-01T08:00:15</Time><DistanceMeters>75</DistanceMeters></Trackpoint></TrainingCenterDatabase>";
        let trace = parse_rival_file(text.as_bytes(), "naive.tcx").unwrap();
        assert_eq!(trace.strokes.len(), 2);
        assert_eq!(trace.strokes[0].t, 0.0);
        assert!((trace.strokes[1].t - 15.0).abs() < 1e-6);
    }

    #[test]
    fn tcx_rejects_doctype_and_broken_structure() {
        let text = "<!DOCTYPE TrainingCenterDatabase [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]><TrainingCenterDatabase><Trackpoint><Time>2024-01-01T00:00:00Z</Time><DistanceMeters>0</DistanceMeters></Trackpoint><Trackpoint><Time>2024-01-01T00:00:10Z</Time><DistanceMeters>5</DistanceMeters></Trackpoint></TrainingCenterDatabase>";
        assert_eq!(
            parse_rival_file(text.as_bytes(), "xxe.tcx"),
            Err(RivalParseError::Malformed)
        );
        let mismatched = "<TrainingCenterDatabase><Trackpoint></Wrong></TrainingCenterDatabase>";
        assert!(parse_rival_file(mismatched.as_bytes(), "bad.tcx").is_err());
        let two_roots = "<a></a><b></b>";
        assert!(parse_rival_file(two_roots.as_bytes(), "tworoots.tcx").is_err());
    }

    #[test]
    fn tcx_reads_references_and_cdata_in_values() {
        // A character reference, a predefined entity elsewhere, a CDATA value
        // and a comment between trackpoints.
        let text = r#"<?xml version="1.0"?>
<TrainingCenterDatabase><Notes>A &amp; B</Notes>
<Trackpoint><Time>2024-01-01T00:00:00Z</Time><DistanceMeters>&#48;</DistanceMeters></Trackpoint>
<!-- a comment -->
<Trackpoint><Time>2024-01-01T00:00:10Z</Time><DistanceMeters><![CDATA[50]]></DistanceMeters></Trackpoint>
</TrainingCenterDatabase>"#;
        let trace = parse_rival_file(text.as_bytes(), "refs.tcx").unwrap();
        assert_eq!(trace.strokes.len(), 2);
        assert!((trace.strokes[1].d - 50.0).abs() < 1e-9);
        // An unclosed root fails the file.
        let unclosed = "<TrainingCenterDatabase><Trackpoint></Trackpoint>";
        assert!(parse_rival_file(unclosed.as_bytes(), "unclosed.tcx").is_err());
        // So does XML that is not well formed anywhere in the file: a bare
        // `&` in the notes, which the old scanner read as text.
        let bare = text.replace("A &amp; B", "A & B");
        assert_eq!(
            parse_rival_file(bare.as_bytes(), "bare.tcx").err(),
            Some(RivalParseError::Malformed)
        );
    }

    #[test]
    fn normalization_rebases_non_zero_origins() {
        let text = "time,distance\n100,0\n110,50\n120,100\n";
        let trace = parse_rival_file(text.as_bytes(), "origin.csv").unwrap();
        assert!((trace.strokes[0].t - 0.0).abs() < 1e-9);
        assert!((trace.strokes[1].t - 10.0).abs() < 1e-9);
        assert!((trace.strokes[2].t - 20.0).abs() < 1e-9);
    }

    #[test]
    fn normalization_drops_backward_distance_and_duplicate_timestamps() {
        let text = "time,distance\n0,0\n10,50\n10,40\n20,45\n30,90\n";
        let trace = parse_rival_file(text.as_bytes(), "back.csv").unwrap();
        let times: Vec<f64> = trace.strokes.iter().map(|s| s.t).collect();
        let dists: Vec<f64> = trace.strokes.iter().map(|s| s.d).collect();
        assert_eq!(times, vec![0.0, 10.0, 30.0]);
        assert_eq!(dists, vec![0.0, 50.0, 90.0]);
    }

    #[test]
    fn fit_parses_the_minimal_record_stream() {
        // From the golden fixture: header + definition + three records with
        // timestamps 0/10/20 s and distances 0/50/100 m.
        let base64 = "DhAACDYAAAAuRklUAABAAAAUAAT9BIYFBIYGAoQDAQIAQEIPAAAAAABHEIwASkIPAIgTAABHEJEAVEIPABAnAABHEJY=";
        let data = decode_base64(base64);
        let trace = parse_rival_file(&data, "workout.fit").unwrap();
        assert_eq!(trace.strokes.len(), 3);
        assert_eq!(trace.strokes[0].t, 0.0);
        assert!((trace.strokes[1].t - 10.0).abs() < 1e-9);
        assert!((trace.strokes[1].d - 50.0).abs() < 1e-6);
        assert!(trace.strokes[1].pace > 0.0);
        assert!(trace.strokes.iter().skip(1).all(|s| s.watts > 0.0));
        assert!(trace.strokes.iter().any(|s| s.hr.is_some()));
    }

    #[test]
    fn fit_rejects_truncated_and_malformed_payloads() {
        let truncated = decode_base64("DhAACDYAAAAuRklU");
        assert!(parse_rival_file(&truncated, "truncated.fit").is_err());
        assert!(parse_rival_file(&[0u8; 16], "bad.fit").is_err());
    }

    #[test]
    fn fit_resolves_compressed_timestamps_across_a_rollover() {
        // A full timestamp whose low five bits are 30, then two compressed
        // timestamps with offsets 2 and 4, which roll over into the next
        // 32-second window: 4 s and 6 s after the first record.
        let base64 = "DhBUCCgAAAAuRklUAABAAAAUAAL9BIYFBIZBAAAUAAEFBIYAHsqaOwAAAACi6AMAAKTQBwAA";
        let data = decode_base64(base64);
        let trace = parse_rival_file(&data, "compressed.fit").unwrap();
        let times: Vec<f64> = trace.strokes.iter().map(|s| s.t).collect();
        let distances: Vec<f64> = trace.strokes.iter().map(|s| s.d).collect();
        assert_eq!(times, vec![0.0, 4.0, 6.0]);
        assert_eq!(distances, vec![0.0, 10.0, 20.0]);
    }

    #[test]
    fn fit_refuses_a_compressed_timestamp_with_no_full_one_before_it() {
        // A record definition and two compressed-timestamp records (offsets 2
        // and 4), with no full timestamp anywhere: there is no time to offset.
        let orphaned = decode_base64("DhBUCBMAAAAuRklUAABBAAAUAAEFBIai6AMAAKTQBwAA");
        assert_eq!(
            parse_rival_file(&orphaned, "orphaned.fit").err(),
            Some(RivalParseError::Malformed)
        );
        // The same two records after an event message (global 21) whose full
        // timestamp ends in 30: the base may come from any message. The
        // offsets roll over to 4 s and 6 s after it, 2 s apart.
        let based =
            decode_base64("DhBUCCEAAAAuRklUAABAAAAVAAH9BIYAHsqaO0EAABQAAQUEhqLoAwAApNAHAAA=");
        let trace = parse_rival_file(&based, "based.fit").unwrap();
        let times: Vec<f64> = trace.strokes.iter().map(|s| s.t).collect();
        let distances: Vec<f64> = trace.strokes.iter().map(|s| s.d).collect();
        assert_eq!(times, vec![0.0, 2.0]);
        assert_eq!(distances, vec![10.0, 20.0]);
    }

    #[test]
    fn fit_takes_a_timestamp_base_only_from_a_field_that_decodes_as_one() {
        // A message the profile does not know (global 0xff00) carries field
        // 253 as the string "abc", then the two compressed records follow.
        // A string is not a time, so there is still no base.
        let text_only =
            decode_base64("DhBUCCEAAAAuRklUAABAAAAA/wH9BAcAYWJjAEEAABQAAQUEhqLoAwAApNAHAAA=");
        assert_eq!(
            parse_rival_file(&text_only, "text.fit").err(),
            Some(RivalParseError::Malformed)
        );
        // The same message after an event's full timestamp takes the base
        // away again: `fitparser` sets its own back to zero on it.
        let text_after_base = decode_base64(
            "DhBUCC8AAAAuRklUAABAAAAVAAH9BIYAHsqaO0IAAAD/Af0EBwJhYmMAQQAAFAABBQSGougDAACk0AcAAA==",
        );
        assert_eq!(
            parse_rival_file(&text_after_base, "text-after.fit").err(),
            Some(RivalParseError::Malformed)
        );
    }

    #[test]
    fn fit_prefers_the_native_enhanced_speed_whatever_the_field_order() {
        // Three records 10 s and 50 m apart (a derived pace of 100 s/500 m),
        // each with speed 1 m/s (500 s/500 m) and enhanced_speed 2 m/s
        // (250 s/500 m): in that order, in the other order, and with
        // enhanced_speed alone. `fitparser` lists such fields in hash-map
        // order, which changes from one decode to the next, so each file is
        // read many times.
        for (name, base64) in [
            (
                "speed-first.fit",
                "DhBUCD8AAAAuRklUAABAAAAUAAT9BIYFBIYGAoRJBIYAAMqaOwAAAADoA9AHAAAACsqaO4gTAADoA9AHAAAAFMqaOxAnAADoA9AHAAA=",
            ),
            (
                "enhanced-first.fit",
                "DhBUCD8AAAAuRklUAABAAAAUAAT9BIYFBIZJBIYGAoQAAMqaOwAAAADQBwAA6AMACsqaO4gTAADQBwAA6AMAFMqaOxAnAADQBwAA6AM=",
            ),
            (
                "enhanced-only.fit",
                "DhBUCDYAAAAuRklUAABAAAAUAAP9BIYFBIZJBIYAAMqaOwAAAADQBwAAAArKmjuIEwAA0AcAAAAUypo7ECcAANAHAAA=",
            ),
        ] {
            let data = decode_base64(base64);
            for _ in 0..64 {
                let trace = parse_rival_file(&data, name).unwrap();
                let paces: Vec<f64> = trace.strokes.iter().map(|s| s.pace).collect();
                assert_eq!(paces, vec![250.0, 250.0, 250.0], "{name}");
            }
        }
    }

    #[test]
    fn fit_refuses_a_message_that_crosses_the_declared_data_section() {
        // The minimal fixture with its declared data size one byte short (53
        // for 54): the last record's last byte lies past the declared end.
        let mut data = decode_base64(
            "DhAACDYAAAAuRklUAABAAAAUAAT9BIYFBIYGAoQDAQIAQEIPAAAAAABHEIwASkIPAIgTAABHEJEAVEIPABAnAABHEJY=",
        );
        assert_eq!(data[4], 54);
        data[4] = 53;
        assert_eq!(
            parse_rival_file(&data, "short.fit").err(),
            Some(RivalParseError::Malformed)
        );
    }

    #[test]
    fn fit_keeps_the_native_distance_beside_a_developer_field_of_that_name() {
        // A field description names developer field 0 `distance` (uint32, no
        // scale). Three records then carry the native distance 0/50/100 m
        // (raw 0/5000/10000) and that developer field with 0/5/10.
        let base64 = "DhBUCFYAAAAuRklUAABAAADOAAQAAQIBAQICAQIDCQcAAACGZGlzdGFuY2UAYQAAFAAC/QSGBQSGAQAEAAEAypo7AAAAAAAAAAABCsqaO4gTAAAFAAAAARTKmjsQJwAACgAAAA==";
        let trace = parse_rival_file(&decode_base64(base64), "developer.fit").unwrap();
        let times: Vec<f64> = trace.strokes.iter().map(|s| s.t).collect();
        let distances: Vec<f64> = trace.strokes.iter().map(|s| s.d).collect();
        assert_eq!(times, vec![0.0, 10.0, 20.0]);
        assert_eq!(distances, vec![0.0, 50.0, 100.0]);
    }

    #[test]
    fn fit_reads_a_file_with_no_crc_trailer_and_checks_one_that_is_there() {
        // The minimal fixture ends with its data section. With the trailer
        // the FIT CRC-16 gives for it (0x39c9, low byte first) it reads the same.
        let mut data = decode_base64(
            "DhAACDYAAAAuRklUAABAAAAUAAT9BIYFBIYGAoQDAQIAQEIPAAAAAABHEIwASkIPAIgTAABHEJEAVEIPABAnAABHEJY=",
        );
        let bare = parse_rival_file(&data, "bare.fit").unwrap();
        data.extend_from_slice(&[0xc9, 0x39]);
        let checked = parse_rival_file(&data, "checked.fit").unwrap();
        assert_eq!(bare.strokes, checked.strokes);
    }

    #[test]
    fn fit_refuses_a_data_crc_that_does_not_match() {
        let mut data = decode_base64(
            "DhAACDYAAAAuRklUAABAAAAUAAT9BIYFBIYGAoQDAQIAQEIPAAAAAABHEIwASkIPAIgTAABHEJEAVEIPABAnAABHEJY=",
        );
        data.extend_from_slice(&[0x00, 0x00]);
        assert_eq!(
            parse_rival_file(&data, "workout.fit").err(),
            Some(RivalParseError::Malformed)
        );
    }

    #[test]
    fn fit_survives_every_truncation_and_single_byte_corruption() {
        let data = decode_base64(
            "DhAACDYAAAAuRklUAABAAAAUAAT9BIYFBIYGAoQDAQIAQEIPAAAAAABHEIwASkIPAIgTAABHEJEAVEIPABAnAABHEJY=",
        );
        for end in 0..data.len() {
            let _ = parse_rival_file(&data[..end], "cut.fit");
        }
        for index in 0..data.len() {
            for replacement in [0x00, 0x01, 0x7f, 0x80, 0xfe, 0xff] {
                let mut corrupted = data.clone();
                corrupted[index] = replacement;
                let _ = parse_rival_file(&corrupted, "corrupt.fit");
            }
        }
    }

    #[test]
    fn oversized_files_are_rejected_before_parsing() {
        let oversized = vec![b' '; MAXIMUM_FILE_SIZE_BYTES + 1];
        assert_eq!(
            parse_rival_file(&oversized, "huge.csv").err(),
            Some(RivalParseError::FileTooLarge)
        );
    }

    #[test]
    fn file_names_keep_only_the_last_component() {
        let text = "time,distance\n0,0\n10,50\n";
        let trace =
            parse_rival_file(text.as_bytes(), "/home/user/secret/path/row.fit.csv").unwrap();
        assert_eq!(trace.file_name, "row.fit.csv");
    }

    /// Minimal standard base64 decoder for fixture payloads (test-only).
    fn decode_base64(input: &str) -> Vec<u8> {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = Vec::new();
        let mut buffer = 0u32;
        let mut bits = 0u32;
        for c in input
            .bytes()
            .filter(|c| *c != b'=' && !c.is_ascii_whitespace())
        {
            let value = TABLE.iter().position(|t| *t == c).expect("valid base64") as u32;
            buffer = (buffer << 6) | value;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push(((buffer >> bits) & 0xff) as u8);
            }
        }
        out
    }
}
