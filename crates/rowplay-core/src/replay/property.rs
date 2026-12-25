// SPDX-License-Identifier: GPL-3.0-or-later

//! The number of cases of a property test.

use proptest::prelude::ProptestConfig;

/// The configuration of a property test that runs `cases` cases, or the
/// cases of the environment variable `PROPTEST_CASES` if it is set.
///
/// `ProptestConfig::with_cases` does not read the variable: a count in the
/// code would be the count of each run. CI sets the variable for its long
/// run (`.github/workflows/ci.yml`).
pub(crate) fn cases(cases: u32) -> ProptestConfig {
    let config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_some() {
        config
    } else {
        ProptestConfig { cases, ..config }
    }
}
