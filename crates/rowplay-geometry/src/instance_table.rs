// SPDX-License-Identifier: GPL-3.0-or-later
//! The tier prefixes of the instance tables of the rowing course.
//!
//! The Blender exporters write each placed set as an XML instance table for
//! `FileInstancing`, in `assets/replay/authored/instances/`, with one
//! instance on each line. The app build converts it with the Qt `instancer`
//! tool.
//!
//! In a table with tiers, each instance has a `tier` attribute, which Qt
//! ignores, and the instances are in order from Low to Ultra. Each tier
//! draws a prefix of the table with `instanceCountOverride`. This module
//! supplies the prefix length, which Qt cannot read from the table.

/// Returns the number of instances that each tier draws, Low to Ultra.
///
/// # Errors
/// Returns the line number of an instance that has no tier, an unknown tier
/// or a tier lower than that of the instance before it.
pub fn tier_counts(text: &str) -> Result<[usize; 4], String> {
    let mut counts = [0; 4];
    let mut last = 0;
    for (index, line) in text.lines().enumerate() {
        if !line.contains("<Instance ") {
            continue;
        }
        let tier = line
            .split_once(" tier=\"")
            .and_then(|(_, rest)| rest.split_once('"'))
            .and_then(|(tier, _)| tier.parse::<usize>().ok())
            .filter(|tier| (last..4).contains(tier))
            .ok_or_else(|| {
                format!(
                    "line {}: no tier, an unknown one, or one after tier {last}",
                    index + 1
                )
            })?;
        last = tier;
        for count in &mut counts[tier..] {
            *count += 1;
        }
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::tier_counts;

    #[test]
    fn each_tier_draws_a_prefix() {
        let table = "<InstanceTable>\n\
            <Instance tier=\"0\" position=\"1.5 0 -2\"/>\n\
            <Instance tier=\"2\" position=\"3 0.25 4\"/>\n\
            </InstanceTable>\n";
        assert_eq!(tier_counts(table), Ok([1, 1, 2, 2]));
    }

    #[test]
    fn a_table_out_of_tier_order_or_untiered_is_refused() {
        let unsorted = "<Instance tier=\"2\"/>\n<Instance tier=\"1\"/>\n";
        assert!(tier_counts(unsorted).unwrap_err().starts_with("line 2:"));
        assert!(tier_counts("<Instance position=\"0 0 0\"/>\n").is_err());
        assert!(tier_counts("<Instance tier=\"4\"/>\n").is_err());
    }
}
