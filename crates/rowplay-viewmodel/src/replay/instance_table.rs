// SPDX-License-Identifier: GPL-3.0-or-later
//! The tier prefixes of the rowing course's instance tables.
//!
//! The Blender exporters write each placed set (the course buoys, every
//! vegetation and furniture variant) as the XML instance table that
//! `FileInstancing` reads, under `assets/replay/authored/instances/`, one
//! `<Instance …/>` element per line, and the app's build script converts it
//! with Qt's `instancer`. A tiered table gives every instance a `tier`
//! attribute, which Qt ignores, and lists its instances from Low to Ultra, so
//! each tier draws a prefix of the table through `instanceCountOverride`.
//! That prefix is the one thing the scene needs that Qt cannot read from
//! the table.

/// The instances each tier draws, Low to Ultra: the length of the table's
/// prefix that holds that tier's instances and every lower one's.
///
/// # Errors
/// The line of an instance with no tier, an unknown one, or one listed
/// after a higher tier's.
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
