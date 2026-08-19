//! Apple Silicon field set, built from the `hw.*` tree.
//!
//! arm64 Macs expose none of the `machdep.cpu.*` keys carrying vendor, family,
//! model, stepping or feature flags, and have no `hw.cpufrequency*` or
//! `hw.l3cachesize` either.

use crate::sysctl;
use crate::{Fields, kilobytes, push};

/// One cluster type: Performance, Efficiency, and so on.
///
/// Cores and caches differ between levels, and the flat `hw.l1dcachesize`
/// family of keys describes only one of them. Reporting those alone states one
/// cluster's cache sizes as if they were the whole machine's.
pub struct PerfLevel {
    pub name: String,
    pub cores: i64,
    pub l1d: i64,
    pub l1i: i64,
    pub l2: i64,
}

/// `hw.optional.arm64` describes the machine rather than the running binary,
/// unlike `std::env::consts::ARCH` or `uname -m`. Both of those report x86_64
/// for an Intel build under Rosetta, which would take an Apple Silicon Mac down
/// the Intel path.
pub fn detected() -> bool {
    sysctl::get("hw.optional.arm64").as_deref() == Some("1")
}

/// Reads every performance level the machine reports.
pub fn perf_levels() -> Vec<PerfLevel> {
    let Some(count) = sysctl::get_i64("hw.nperflevels") else {
        return Vec::new();
    };

    (0..count)
        .map(|index| {
            let key = |suffix: &str| format!("hw.perflevel{index}.{suffix}");
            PerfLevel {
                name: sysctl::get(&key("name")).unwrap_or_default(),
                cores: sysctl::get_i64(&key("physicalcpu")).unwrap_or_default(),
                l1d: sysctl::get_i64(&key("l1dcachesize")).unwrap_or_default(),
                l1i: sysctl::get_i64(&key("l1icachesize")).unwrap_or_default(),
                l2: sysctl::get_i64(&key("l2cachesize")).unwrap_or_default(),
            }
        })
        .collect()
}

/// Renders one value per level, qualified by level name. A machine with a
/// single level needs no qualifier, so it degrades to a bare value.
pub fn per_level<F>(levels: &[PerfLevel], value: F) -> String
where
    F: Fn(&PerfLevel) -> String,
{
    levels
        .iter()
        .map(|level| {
            if levels.len() == 1 || level.name.is_empty() {
                value(level)
            } else {
                format!("{} ({})", value(level), level.name)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Turns a `hw.optional.*` key into a flag name.
///
/// Both spellings macOS uses are accepted: the modern `hw.optional.arm.FEAT_*`
/// names and the older top-level aliases such as `neon` and `armv8_1_atomics`.
/// Tools differ over which they report, and the union is what a reader is
/// likely to grep for.
pub fn normalize_flag(key: &str) -> Option<String> {
    let key = key.strip_prefix("hw.optional.")?;
    let key = key.strip_prefix("arm.").unwrap_or(key);
    let flag = key.strip_prefix("FEAT_").unwrap_or(key).to_lowercase();

    // Restates the architecture rather than naming a CPU feature, and is
    // already reported as its own field.
    if flag == "arm64" { None } else { Some(flag) }
}

/// Collects supported features. Keys holding a non-boolean value (`caps`,
/// `watchpoint`, `sme_max_svl_b`) and features reported as unsupported both
/// fall out of the `value == "1"` test.
pub fn flags_from(pairs: Vec<(String, String)>) -> Option<String> {
    let mut flags: Vec<String> = pairs
        .into_iter()
        .filter(|(_, value)| value == "1")
        .filter_map(|(key, _)| normalize_flag(&key))
        .collect();

    flags.sort();
    flags.dedup();

    if flags.is_empty() {
        None
    } else {
        Some(flags.join(" "))
    }
}

pub fn collect(fields: &mut Fields) {
    push(fields, "Vendor ID", Some("Apple".to_string()));
    push(
        fields,
        "Model name",
        sysctl::get("machdep.cpu.brand_string"),
    );

    // hw.cpufamily is a 32-bit hash reported signed; hex matches how Apple
    // documents the family constants.
    push(
        fields,
        "CPU family",
        sysctl::get_i64("hw.cpufamily").map(|family| format!("0x{:08x}", family as u32)),
    );
    push(fields, "CPU subfamily", sysctl::get("hw.cpusubfamily"));

    let levels = perf_levels();
    if !levels.is_empty() {
        let render = |value: fn(&PerfLevel) -> String| Some(per_level(&levels, value));
        push(
            fields,
            "Core(s) per perf level",
            render(|level| level.cores.to_string()),
        );
        push(fields, "L1d cache", render(|level| kilobytes(level.l1d)));
        push(fields, "L1i cache", render(|level| kilobytes(level.l1i)));
        push(fields, "L2 cache", render(|level| kilobytes(level.l2)));
    }

    push(
        fields,
        "Cache line size",
        sysctl::get_i64("hw.cachelinesize").map(|size| format!("{size}B")),
    );

    // No sysctl exposes clock speed on Apple Silicon, and the clusters run at
    // different frequencies, so no CPU MHz field is reported at all.
    push(fields, "Flags", flags_from(sysctl::subtree("hw.optional")));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(name: &str, cores: i64) -> PerfLevel {
        PerfLevel {
            name: name.to_string(),
            cores,
            l1d: 65536,
            l1i: 131072,
            l2: 4194304,
        }
    }

    #[test]
    fn qualifies_each_value_when_levels_differ() {
        let levels = vec![level("Performance", 8), level("Efficiency", 4)];
        assert_eq!(
            per_level(&levels, |l| l.cores.to_string()),
            "8 (Performance), 4 (Efficiency)"
        );
    }

    #[test]
    fn omits_the_qualifier_for_a_single_level() {
        assert_eq!(
            per_level(&[level("Performance", 8)], |l| l.cores.to_string()),
            "8"
        );
    }

    #[test]
    fn omits_the_qualifier_when_a_level_is_unnamed() {
        assert_eq!(
            per_level(&[level("", 8), level("", 4)], |l| l.cores.to_string()),
            "8, 4"
        );
    }

    #[test]
    fn renders_no_levels_as_empty() {
        assert_eq!(per_level(&[], |l| l.cores.to_string()), "");
    }

    #[test]
    fn strips_both_key_spellings() {
        assert_eq!(
            normalize_flag("hw.optional.arm.FEAT_SHA512").as_deref(),
            Some("sha512")
        );
        assert_eq!(
            normalize_flag("hw.optional.armv8_1_atomics").as_deref(),
            Some("armv8_1_atomics")
        );
        assert_eq!(
            normalize_flag("hw.optional.arm.AdvSIMD").as_deref(),
            Some("advsimd")
        );
    }

    #[test]
    fn rejects_keys_outside_the_subtree() {
        assert_eq!(normalize_flag("hw.cachelinesize"), None);
    }

    #[test]
    fn drops_the_architecture_restatement() {
        assert_eq!(normalize_flag("hw.optional.arm64"), None);
    }

    #[test]
    fn keeps_only_supported_boolean_features() {
        let pairs = vec![
            ("hw.optional.arm.FEAT_SHA512".to_string(), "1".to_string()),
            ("hw.optional.arm.FEAT_SSBS".to_string(), "0".to_string()),
            (
                "hw.optional.arm.caps".to_string(),
                "-4612108402691149825".to_string(),
            ),
            ("hw.optional.watchpoint".to_string(), "4".to_string()),
            ("hw.optional.arm64".to_string(), "1".to_string()),
            ("hw.optional.neon".to_string(), "1".to_string()),
        ];
        assert_eq!(flags_from(pairs).as_deref(), Some("neon sha512"));
    }

    #[test]
    fn deduplicates_flags_reported_under_both_spellings() {
        let pairs = vec![
            ("hw.optional.arm.FEAT_CRC32".to_string(), "1".to_string()),
            ("hw.optional.crc32".to_string(), "1".to_string()),
        ];
        assert_eq!(flags_from(pairs).as_deref(), Some("crc32"));
    }

    #[test]
    fn reports_no_flags_rather_than_an_empty_string() {
        assert_eq!(flags_from(Vec::new()), None);
    }
}
