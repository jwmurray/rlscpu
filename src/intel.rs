//! Intel field set, built from the `machdep.cpu.*` tree.
//!
//! These keys are absent on Apple Silicon, so this path runs only on Intel
//! Macs — including under Rosetta, where an Intel binary sees an Apple Silicon
//! machine and must not take this path.

use crate::sysctl;
use crate::{Fields, kilobytes, push};

/// Converts a hertz reading to megahertz.
pub fn megahertz(hertz: i64) -> String {
    (hertz / 1_000_000).to_string()
}

/// Hyper-Threading is visible in the counts themselves: more logical threads
/// than physical cores means it is on. Deriving it avoids a `system_profiler`
/// call, which takes seconds to return and prints nothing on machines whose
/// hardware report omits the line.
pub fn hyper_threading(threads: Option<i64>, cores: Option<i64>) -> Option<String> {
    let (threads, cores) = (threads?, cores?);
    if cores <= 0 {
        return None;
    }

    Some(
        if threads > cores {
            "Enabled"
        } else {
            "Disabled"
        }
        .to_string(),
    )
}

/// Intel reports feature flags across two keys; later CPUs put much of what a
/// reader looks for (AVX2, BMI, SHA) in the CPUID leaf 7 set alone.
pub fn flags_from(features: Option<String>, leaf7: Option<String>) -> Option<String> {
    let mut flags: Vec<String> = [features, leaf7]
        .into_iter()
        .flatten()
        .flat_map(|value| {
            value
                .split_whitespace()
                .map(|flag| flag.to_lowercase())
                .collect::<Vec<_>>()
        })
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
    push(fields, "Vendor ID", sysctl::get("machdep.cpu.vendor"));
    push(fields, "CPU family", sysctl::get("machdep.cpu.family"));
    push(fields, "CPU Model", sysctl::get("machdep.cpu.model"));
    push(
        fields,
        "Model name",
        sysctl::get("machdep.cpu.brand_string"),
    );
    push(fields, "Stepping", sysctl::get("machdep.cpu.stepping"));

    push(
        fields,
        "CPU MHz",
        sysctl::get_i64("hw.cpufrequency").map(megahertz),
    );
    push(
        fields,
        "CPU max MHz",
        sysctl::get_i64("hw.cpufrequency_max").map(megahertz),
    );
    push(
        fields,
        "CPU min MHz",
        sysctl::get_i64("hw.cpufrequency_min").map(megahertz),
    );

    push(
        fields,
        "Hyper-Threading Technology",
        hyper_threading(
            sysctl::get_i64("machdep.cpu.thread_count"),
            sysctl::get_i64("machdep.cpu.core_count"),
        ),
    );

    push(
        fields,
        "L1d cache",
        sysctl::get_i64("hw.l1dcachesize").map(kilobytes),
    );
    push(
        fields,
        "L1i cache",
        sysctl::get_i64("hw.l1icachesize").map(kilobytes),
    );
    push(
        fields,
        "L2 cache",
        sysctl::get_i64("hw.l2cachesize").map(kilobytes),
    );
    push(
        fields,
        "L3 cache",
        sysctl::get_i64("hw.l3cachesize").map(kilobytes),
    );

    push(
        fields,
        "Flags",
        flags_from(
            sysctl::get("machdep.cpu.features"),
            sysctl::get("machdep.cpu.leaf7_features"),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_hertz_to_megahertz() {
        assert_eq!(megahertz(1_600_000_000), "1600");
    }

    #[test]
    fn reads_hyper_threading_from_the_counts() {
        assert_eq!(
            hyper_threading(Some(4), Some(2)).as_deref(),
            Some("Enabled")
        );
        assert_eq!(
            hyper_threading(Some(4), Some(4)).as_deref(),
            Some("Disabled")
        );
    }

    #[test]
    fn reports_no_hyper_threading_field_without_both_counts() {
        assert_eq!(hyper_threading(Some(4), None), None);
        assert_eq!(hyper_threading(None, Some(2)), None);
    }

    #[test]
    fn rejects_a_zero_core_count() {
        assert_eq!(hyper_threading(Some(4), Some(0)), None);
    }

    #[test]
    fn merges_and_sorts_both_flag_keys() {
        assert_eq!(
            flags_from(
                Some("FPU VME SSE".to_string()),
                Some("BMI1 AVX2".to_string())
            )
            .as_deref(),
            Some("avx2 bmi1 fpu sse vme")
        );
    }

    #[test]
    fn tolerates_a_missing_leaf7_key() {
        assert_eq!(
            flags_from(Some("FPU VME".to_string()), None).as_deref(),
            Some("fpu vme")
        );
    }

    #[test]
    fn deduplicates_flags_listed_in_both_keys() {
        assert_eq!(
            flags_from(
                Some("SSE AVX1.0".to_string()),
                Some("AVX1.0 BMI1".to_string())
            )
            .as_deref(),
            Some("avx1.0 bmi1 sse")
        );
    }

    #[test]
    fn reports_no_flags_rather_than_an_empty_string() {
        assert_eq!(flags_from(None, None), None);
    }
}
