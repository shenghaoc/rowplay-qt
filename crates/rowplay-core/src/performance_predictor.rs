// SPDX-License-Identifier: GPL-3.0-or-later
//! Predicts race times with Paul's Law.
//!
//! Paul's Law: each time the distance doubles, the time for 500 m grows by
//! 5 s. With the time `t₀` over `d₀` known, the time over `d` is
//!
//! `t = d/500 × (500·t₀/d₀ + k·log₂(d/d₀))`, with `k` = 5 s.
//!
//! Source: Paul Smith ("PaulS"), "Paul's Law Clarified", a post in the
//! rec.sport.rowing thread "500/2K Erg Times", February 2004
//! (<https://groups.google.com/g/rec.sport.rowing/c/dSgcYO5yyps>): "Double
//! (or halve) the distance or time for an Erg test and Add (or subtract) 5
//! seconds from the pace to determine a target pace." He holds it for
//! standard distances from 500 m to 100 km, or times from 60 s to 24 h, and
//! says it breaks down at extremely short ones. In the same thread, on
//! 14 February 2004, another poster gives it as "the oft stated rule of
//! thumb, 'double the distance & add 5'". The rule is Paul's target for an
//! athlete in balance of strength and endurance; a deviation from it shows
//! where to train. A sprinter loses more than 5 s for each doubling, an
//! endurance athlete less. The closed form with `log₂` is ours; lindig,
//! "Predicting Performance in Indoor Rowing"
//! (<https://github.com/lindig/pauls-law> at `f3cd56c`), a secondary
//! source, gives the same.
//!
//! Thus the predictor fits `k` to the athlete where it can
//! ([`fit_seconds_per_doubling`]): with personal bests at two distances or
//! more, `k` is the least-squares slope of the pace for 500 m over
//! `log₂(distance)`. A fit that is not positive says that a longer piece is
//! faster, which is an untried short distance and not a rule; Paul's `k`
//! takes its place.
//! It also takes the place of a fit so steep that a time would not be
//! positive ([`build_prediction_table`]).
//!
//! The SkiErg and the BikeErg have no published equivalent of Paul's Law:
//! no source found gives one in pace, and a power calculator uses the
//! rowing norm for the SkiErg for want of one. Thus each sport takes the
//! personal fit of its own personal bests, and Paul's `k` without it. The
//! rule is in time, so the unit of the pace does not change it: 5 s for each
//! 500 m is 10 s for each 1000 m of the BikeErg's pace.
//!
//! Earlier ports named this Paul's Law and computed Riegel's power law,
//! `t = t₀·(d/d₀)^1.06` (`docs/source-map.md`).

use std::collections::BTreeMap;

/// Paul's Law: the seconds for 500 m that each doubling of the distance
/// adds (Paul Smith, rec.sport.rowing, February 2004).
pub const PAUL_SECONDS_PER_DOUBLING: f64 = 5.0;

/// The standard Concept2 race distances (m).
pub(crate) const PREDICTOR_DISTANCES: [u32; 7] = [500, 1000, 2000, 5000, 6000, 10000, 21097];

/// Where the seconds for each doubling of a prediction come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleBasis {
    /// Paul's Law, 5 s.
    Paul,
    /// The fit to the personal bests of the athlete.
    Personal,
}

/// The rule of a prediction: the seconds for 500 m that each doubling of
/// the distance adds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PredictionRule {
    /// The seconds for 500 m for each doubling.
    pub seconds_per_doubling: f64,
    /// Where they come from.
    pub basis: RuleBasis,
}

impl PredictionRule {
    /// Paul's Law.
    pub const PAUL: PredictionRule = PredictionRule {
        seconds_per_doubling: PAUL_SECONDS_PER_DOUBLING,
        basis: RuleBasis::Paul,
    };

    /// The personal fit of `personal_bests`, `(distance m, seconds)`, of one
    /// sport, or Paul's Law where no fit exists.
    #[must_use]
    pub fn for_personal_bests(personal_bests: &[(f64, f64)]) -> PredictionRule {
        fit_seconds_per_doubling(personal_bests).map_or(PredictionRule::PAUL, |k| PredictionRule {
            seconds_per_doubling: k,
            basis: RuleBasis::Personal,
        })
    }
}

/// The result of a personal best compared with the prediction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PredictionStatus {
    /// The personal best is faster than the prediction.
    Beaten,
    /// The personal best is equal to or slower than the prediction.
    Behind,
    /// There is no personal best at this distance.
    Untried,
}

/// One row of the prediction table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PredictionRow {
    /// The standard distance (m).
    pub distance: u32,
    /// The predicted time (s).
    pub predicted_seconds: f64,
    /// The fastest known time at this distance, if there is one.
    pub actual_best_seconds: Option<f64>,
    /// The result of the comparison.
    pub status: PredictionStatus,
    /// The rule that gave `predicted_seconds`. It is the same in each row of
    /// a table.
    pub basis: RuleBasis,
}

fn is_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

/// The time over `distance` from `known_seconds` over `known_distance`,
/// with `seconds_per_doubling` for 500 m.
fn paul_time(
    known_distance: f64,
    known_seconds: f64,
    distance: f64,
    seconds_per_doubling: f64,
) -> f64 {
    if distance == known_distance {
        return known_seconds;
    }
    let pace = 500.0 * known_seconds / known_distance
        + seconds_per_doubling * (distance / known_distance).log2();
    distance / 500.0 * pace
}

/// Returns the predicted seconds for each standard distance, by Paul's Law.
/// The known distance gives `known_seconds` exactly. Returns an empty map
/// where [`predict_times_with`] does.
#[must_use]
pub fn predict_times(known_distance: f64, known_seconds: f64) -> BTreeMap<u32, f64> {
    predict_times_with(known_distance, known_seconds, PredictionRule::PAUL)
}

/// Returns the predicted seconds for each standard distance by `rule`. The
/// known distance gives `known_seconds` exactly. Returns an empty map if an
/// input is not positive, or if the rule gives a time that is not positive
/// and finite at one of the distances: a line in `log₂(distance)` goes below
/// zero at a short distance if it is steep for the known pace.
#[must_use]
pub fn predict_times_with(
    known_distance: f64,
    known_seconds: f64,
    rule: PredictionRule,
) -> BTreeMap<u32, f64> {
    if !is_positive(known_distance)
        || !is_positive(known_seconds)
        || !rule.seconds_per_doubling.is_finite()
    {
        return BTreeMap::new();
    }
    PREDICTOR_DISTANCES
        .into_iter()
        .map(|d| {
            let seconds = paul_time(
                known_distance,
                known_seconds,
                f64::from(d),
                rule.seconds_per_doubling,
            );
            is_positive(seconds).then_some((d, seconds))
        })
        .collect::<Option<_>>()
        .unwrap_or_default()
}

/// The fastest time at each distance of `personal_bests`, `(distance m,
/// seconds)`, in the order of their first appearance. Pairs that are not
/// positive are left out.
fn fastest_by_distance(personal_bests: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for &(distance, time) in personal_bests {
        if !is_positive(distance) || !is_positive(time) {
            continue;
        }
        match out.iter_mut().find(|(d, _)| *d == distance) {
            Some((_, current)) => *current = current.min(time),
            None => out.push((distance, time)),
        }
    }
    out
}

/// The seconds for 500 m that each doubling of the distance adds for the
/// athlete of `personal_bests`, `(distance m, seconds)` of one sport: the
/// least-squares slope of the pace for 500 m over `log₂(distance)`, on the
/// fastest time at each distance.
///
/// Returns `None` with fewer than two distances, or where the slope is not
/// positive: a longer piece faster than a shorter one is no rule to
/// extrapolate.
#[must_use]
pub fn fit_seconds_per_doubling(personal_bests: &[(f64, f64)]) -> Option<f64> {
    let points: Vec<(f64, f64)> = fastest_by_distance(personal_bests)
        .into_iter()
        .map(|(d, t)| (d.log2(), 500.0 * t / d))
        .collect();
    if points.len() < 2 {
        return None;
    }
    #[allow(clippy::cast_precision_loss, reason = "a handful of distances")]
    let n = points.len() as f64;
    let mean_x = points.iter().map(|p| p.0).sum::<f64>() / n;
    let mean_y = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sxx: f64 = points.iter().map(|p| (p.0 - mean_x).powi(2)).sum();
    let sxy: f64 = points.iter().map(|p| (p.0 - mean_x) * (p.1 - mean_y)).sum();
    let slope = sxy / sxx;
    (slope.is_finite() && slope > 0.0).then_some(slope)
}

fn classify_status(predicted_seconds: f64, actual_best_seconds: Option<f64>) -> PredictionStatus {
    match actual_best_seconds {
        None => PredictionStatus::Untried,
        Some(actual) if actual < predicted_seconds => PredictionStatus::Beaten,
        Some(_) => PredictionStatus::Behind,
    }
}

/// Builds the prediction table by `rule` from the fastest `(distance,
/// seconds)` pair for each distance in `personal_bests`.
///
/// A personal fit that gives no possible time at one of the distances
/// ([`predict_times_with`]) is replaced by Paul's Law for the full table, and
/// [`PredictionRow::basis`] then says [`RuleBasis::Paul`]. Returns an empty
/// table if an input is not positive, or if Paul's Law gives no possible
/// time either.
///
/// [`PredictionRule::for_personal_bests`] gives the rule of an athlete.
#[must_use]
pub fn build_prediction_table(
    known_distance: f64,
    known_seconds: f64,
    personal_bests: &[(f64, f64)],
    rule: PredictionRule,
) -> Vec<PredictionRow> {
    let mut basis = rule.basis;
    let mut predicted = predict_times_with(known_distance, known_seconds, rule);
    if predicted.is_empty() && basis == RuleBasis::Personal {
        basis = RuleBasis::Paul;
        predicted = predict_times(known_distance, known_seconds);
    }
    if predicted.is_empty() {
        return Vec::new();
    }
    let pb_by_dist = fastest_by_distance(personal_bests);
    PREDICTOR_DISTANCES
        .into_iter()
        .map(|distance| {
            let predicted_seconds = predicted[&distance];
            let actual_best_seconds = pb_by_dist
                .iter()
                .find(|(d, _)| *d == f64::from(distance))
                .map(|(_, time)| *time);
            PredictionRow {
                distance,
                predicted_seconds,
                actual_best_seconds,
                status: classify_status(predicted_seconds, actual_best_seconds),
                basis,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn keeps_the_source_distance_at_the_entered_time() {
        assert_eq!(predict_times(2000.0, 424.0)[&2000], 424.0);
        assert_eq!(predict_times(21097.0, 5400.3)[&21097], 5400.3);
    }

    /// The examples of Paul Smith's post: 1:24 over 500 m gives a target
    /// pace of 1:34 for 2000 m (two doublings), and an athlete in balance
    /// with 1:19.9 for 500 m over 1000 m has 1:24.9 over 2000 m.
    #[test]
    fn the_examples_of_the_source() {
        assert!(close(predict_times(500.0, 84.0)[&2000], 4.0 * 94.0));
        assert!(close(predict_times(1000.0, 159.8)[&2000], 4.0 * 84.9));
    }

    /// Hand calculations from 7:00 over 2000 m, a pace of 1:45.
    #[test]
    fn each_doubling_adds_five_seconds_for_500_m() {
        let p = predict_times(2000.0, 420.0);
        assert!(close(p[&1000], 200.0), "1:40 × 2");
        assert!(close(p[&500], 95.0), "1:35");
        // 5000 m: 105 + 5·log₂ 2.5 = 111.6096 s for 500 m, × 10.
        assert!((p[&5000] - 1116.096).abs() < 1e-3);
        // 6000 m: 105 + 5·log₂ 3 = 112.9248 s, × 12.
        assert!((p[&6000] - 1355.098).abs() < 1e-3);
    }

    #[test]
    fn it_is_not_riegel() {
        let riegel = 420.0 * (6000.0_f64 / 2000.0).powf(1.06);
        assert!((predict_times(2000.0, 420.0)[&6000] - riegel).abs() > 5.0);
    }

    #[test]
    fn returns_every_standard_distance() {
        let map = predict_times(1000.0, 180.0);
        assert_eq!(
            map.keys().copied().collect::<Vec<_>>(),
            PREDICTOR_DISTANCES.to_vec()
        );
        assert!(predict_times(0.0, 420.0).is_empty());
        assert!(predict_times(2000.0, 0.0).is_empty());
        assert!(predict_times(f64::NAN, 420.0).is_empty());
        assert!(predict_times(2000.0, f64::INFINITY).is_empty());
    }

    #[test]
    fn a_rule_of_its_own_scales_the_doubling() {
        let rule = PredictionRule {
            seconds_per_doubling: 7.0,
            basis: RuleBasis::Personal,
        };
        let p = predict_times_with(2000.0, 420.0, rule);
        assert!(close(p[&1000], 2.0 * 98.0));
        assert!(close(p[&500], 91.0));
        assert!(close(p[&2000], 420.0));
    }

    #[test]
    fn the_fit_finds_the_seconds_of_a_paul_athlete() {
        let pbs: Vec<(f64, f64)> = [500.0, 2000.0, 6000.0, 10000.0]
            .into_iter()
            .map(|d| (d, paul_time(2000.0, 420.0, d, 6.5)))
            .collect();
        let k = fit_seconds_per_doubling(&pbs).unwrap();
        assert!((k - 6.5).abs() < 1e-9, "{k}");
        let rule = PredictionRule::for_personal_bests(&pbs);
        assert_eq!(rule.basis, RuleBasis::Personal);
    }

    /// Two distances: the slope through the two paces. 1:40 at 1000 m and
    /// 1:48 at 4000 m are 8 s over two doublings.
    #[test]
    fn two_distances_give_the_slope_between_them() {
        let k = fit_seconds_per_doubling(&[(1000.0, 200.0), (4000.0, 864.0)]).unwrap();
        assert!(close(k, 4.0));
    }

    #[test]
    fn the_fit_uses_the_fastest_time_of_each_distance() {
        let pbs = [(1000.0, 230.0), (1000.0, 200.0), (4000.0, 864.0)];
        assert!(close(fit_seconds_per_doubling(&pbs).unwrap(), 4.0));
    }

    #[test]
    fn without_a_fit_the_rule_is_pauls() {
        assert_eq!(
            PredictionRule::for_personal_bests(&[]),
            PredictionRule::PAUL
        );
        // One distance.
        assert_eq!(
            PredictionRule::for_personal_bests(&[(2000.0, 420.0), (2000.0, 430.0)]),
            PredictionRule::PAUL
        );
        // A longer piece at a faster pace.
        assert_eq!(
            PredictionRule::for_personal_bests(&[(500.0, 110.0), (2000.0, 420.0)]),
            PredictionRule::PAUL
        );
        // The same pace.
        assert_eq!(
            PredictionRule::for_personal_bests(&[(1000.0, 200.0), (2000.0, 400.0)]),
            PredictionRule::PAUL
        );
        // Pairs that are not positive are left out.
        assert_eq!(
            PredictionRule::for_personal_bests(&[(0.0, 100.0), (2000.0, 420.0), (5000.0, -1.0)]),
            PredictionRule::PAUL
        );
    }

    #[test]
    fn prediction_table_statuses() {
        let paul = PredictionRule::PAUL;
        let rows = build_prediction_table(2000.0, 420.0, &[], paul);
        assert_eq!(rows.len(), 7);
        assert!(
            rows.iter()
                .all(|r| r.status == PredictionStatus::Untried && r.actual_best_seconds.is_none())
        );

        let beaten_rows = build_prediction_table(2000.0, 500.0, &[(5000.0, 1000.0)], paul);
        let five_k = beaten_rows.iter().find(|r| r.distance == 5000).unwrap();
        assert_eq!(five_k.status, PredictionStatus::Beaten);
        assert_eq!(five_k.actual_best_seconds, Some(1000.0));
        assert!(five_k.predicted_seconds > 1000.0);

        let slow_pb_rows = build_prediction_table(2000.0, 400.0, &[(5000.0, 9999.0)], paul);
        let status = |table: &[PredictionRow], d: u32| {
            table.iter().find(|r| r.distance == d).unwrap().status
        };
        assert_eq!(status(&slow_pb_rows, 5000), PredictionStatus::Behind);

        let predicted = predict_times(2000.0, 420.0)[&5000];
        let on_par_rows = build_prediction_table(2000.0, 420.0, &[(5000.0, predicted)], paul);
        assert_eq!(status(&on_par_rows, 5000), PredictionStatus::Behind);

        let repeated_pb_rows =
            build_prediction_table(2000.0, 500.0, &[(1000.0, 200.0), (1000.0, 180.0)], paul);
        assert_eq!(
            repeated_pb_rows
                .iter()
                .find(|r| r.distance == 1000)
                .unwrap()
                .actual_best_seconds,
            Some(180.0)
        );
        assert!(build_prediction_table(0.0, 420.0, &[(500.0, 85.0)], paul).is_empty());
        assert!(build_prediction_table(2000.0, 0.0, &[(500.0, 85.0)], paul).is_empty());
    }

    /// Three PBs (paces 1:40, 1:45, 1:51) fit 4.73 s for each doubling,
    /// thus 18:32.5 over 5000 m from 7:00, faster than Paul's 18:36.1.
    #[test]
    fn the_table_follows_its_rule() {
        let pbs = [(1000.0, 200.0), (2000.0, 420.0), (5000.0, 1110.0)];
        let rule = PredictionRule::for_personal_bests(&pbs);
        assert_eq!(rule.basis, RuleBasis::Personal);
        let rows = build_prediction_table(2000.0, 420.0, &pbs, rule);
        let five_k = rows.iter().find(|r| r.distance == 5000).unwrap();
        let expected = paul_time(2000.0, 420.0, 5000.0, rule.seconds_per_doubling);
        assert!(close(five_k.predicted_seconds, expected));
        let paul_rows = build_prediction_table(2000.0, 420.0, &pbs, PredictionRule::PAUL);
        let paul_five_k = paul_rows.iter().find(|r| r.distance == 5000).unwrap();
        assert_eq!(paul_five_k.status, PredictionStatus::Beaten);
        assert!(five_k.predicted_seconds < paul_five_k.predicted_seconds);
        assert!((rule.seconds_per_doubling - 4.727).abs() < 1e-3);
        assert!((five_k.predicted_seconds - 1112.488).abs() < 1e-3);
        // Each row says which rule gave it.
        assert!(rows.iter().all(|r| r.basis == RuleBasis::Personal));
        assert!(paul_rows.iter().all(|r| r.basis == RuleBasis::Paul));
    }

    /// 3:20 over 1000 m and 16:40 over 2000 m fit 150 s for each doubling.
    /// From 1000 m, a pace of 1:40, that is -50 s over 500 m: the table is
    /// Paul's, and it says so. The same fit from 16:40 over 2000 m, a pace of
    /// 4:10, is -50 s for 500 m also (250 - 2 × 150).
    #[test]
    fn a_fit_with_an_impossible_time_gives_the_table_of_paul() {
        let pbs = [(1000.0, 200.0), (2000.0, 1000.0)];
        let rule = PredictionRule::for_personal_bests(&pbs);
        assert_eq!(rule.basis, RuleBasis::Personal);
        assert!(close(rule.seconds_per_doubling, 150.0));
        for (distance, seconds) in pbs {
            assert!(predict_times_with(distance, seconds, rule).is_empty());
            let rows = build_prediction_table(distance, seconds, &pbs, rule);
            assert_eq!(
                rows,
                build_prediction_table(distance, seconds, &pbs, PredictionRule::PAUL)
            );
            assert_eq!(rows.len(), PREDICTOR_DISTANCES.len());
            assert!(rows.iter().all(|r| r.basis == RuleBasis::Paul));
            assert!(rows.iter().all(|r| is_positive(r.predicted_seconds)));
        }
        // The same fit is possible from a slow time: 10:00 for 500 m at
        // 1000 m gives 7:30 over 500 m.
        let slow = build_prediction_table(1000.0, 1200.0, &pbs, rule);
        assert!(slow.iter().all(|r| r.basis == RuleBasis::Personal));
        assert!(close(slow[0].predicted_seconds, 450.0));
    }

    /// Paul's Law has no possible time over 500 m from a pace of 0:20 over
    /// 10,000 m (20 - 5 × log₂ 20 = -1.6 s), and none is finite from a time
    /// near the largest number. No rule is left, and the result is empty.
    #[test]
    fn an_impossible_time_of_paul_gives_no_table() {
        for (distance, seconds) in [(10_000.0, 400.0), (2000.0, 1e308)] {
            assert!(
                predict_times(distance, seconds).is_empty(),
                "{distance} {seconds}"
            );
            for basis in [RuleBasis::Paul, RuleBasis::Personal] {
                let rule = PredictionRule {
                    basis,
                    ..PredictionRule::PAUL
                };
                assert!(build_prediction_table(distance, seconds, &[], rule).is_empty());
            }
        }
        // A pace of 0:22 is enough.
        assert_eq!(predict_times(10_000.0, 440.0).len(), 7);
    }

    #[test]
    fn status_serialises_in_lowercase() {
        assert_eq!(
            serde_json::to_string(&PredictionStatus::Beaten).unwrap(),
            "\"beaten\""
        );
        assert_eq!(
            serde_json::from_str::<PredictionStatus>("\"untried\"").unwrap(),
            PredictionStatus::Untried
        );
        assert_eq!(
            serde_json::to_string(&RuleBasis::Personal).unwrap(),
            "\"personal\""
        );
    }
}
