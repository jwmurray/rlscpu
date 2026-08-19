//! `rlscpu` reports CPU details on macOS, in the style of Linux's `lscpu`.
//!
//! macOS splits that information across two disjoint sysctl namespaces. Intel
//! Macs populate `machdep.cpu.*`; Apple Silicon leaves those keys absent
//! entirely and describes the CPU through the `hw.*` tree instead. Reading the
//! wrong set yields silence rather than an error, so the architecture is
//! detected first and only the fields the machine actually reports are printed.

mod apple_silicon;
mod intel;
mod sysctl;

/// Rendered `label: value` lines, in print order.
pub type Fields = Vec<(String, String)>;

/// Records a field, skipping anything the machine did not report. Every field
/// goes through here, which is what keeps absent keys from printing as blanks.
pub fn push(fields: &mut Fields, label: &str, value: Option<String>) {
    if let Some(value) = value
        && !value.is_empty()
    {
        fields.push((label.to_string(), value));
    }
}

/// Renders a cache or memory size the way `lscpu` does.
pub fn kilobytes(bytes: i64) -> String {
    format!("{}K", bytes / 1024)
}

/// `hw.byteorder` reports the endianness as a digit sequence.
pub fn byte_order(raw: &str) -> Option<&'static str> {
    match raw {
        "1234" => Some("Little Endian"),
        "4321" => Some("Big Endian"),
        _ => None,
    }
}

/// Divides two counts, guarding the zero denominator that a machine reporting
/// an unexpected topology would otherwise panic on.
pub fn ratio(numerator: Option<i64>, denominator: Option<i64>) -> Option<String> {
    let (numerator, denominator) = (numerator?, denominator?);
    if denominator <= 0 {
        return None;
    }

    Some((numerator / denominator).to_string())
}

/// Fields common to both architectures, followed by the architecture-specific
/// set.
pub fn collect() -> Fields {
    let mut fields = Fields::new();

    push(&mut fields, "Architecture", sysctl::get("hw.machine"));
    push(
        &mut fields,
        "Byte Order",
        sysctl::get("hw.byteorder")
            .as_deref()
            .and_then(byte_order)
            .map(str::to_string),
    );
    push(&mut fields, "CPU(s)", sysctl::get("hw.ncpu"));
    push(&mut fields, "On-line CPU(s)", sysctl::get("hw.activecpu"));

    let threads = sysctl::get_i64("machdep.cpu.thread_count");
    let cores = sysctl::get_i64("machdep.cpu.core_count");
    let sockets = sysctl::get_i64("hw.packages");

    push(&mut fields, "Thread(s) per core", ratio(threads, cores));
    push(&mut fields, "Core(s) per socket", ratio(cores, sockets));
    push(
        &mut fields,
        "Socket(s)",
        sockets.map(|sockets| sockets.to_string()),
    );

    if apple_silicon::detected() {
        apple_silicon::collect(&mut fields);
    } else {
        intel::collect(&mut fields);
    }

    fields
}

fn main() {
    for (label, value) in collect() {
        println!("{label}: {value}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_a_reported_field() {
        let mut fields = Fields::new();
        push(&mut fields, "CPU(s)", Some("18".to_string()));
        assert_eq!(fields, vec![("CPU(s)".to_string(), "18".to_string())]);
    }

    #[test]
    fn skips_absent_and_empty_fields() {
        let mut fields = Fields::new();
        push(&mut fields, "Stepping", None);
        push(&mut fields, "Vendor ID", Some(String::new()));
        assert!(fields.is_empty());
    }

    #[test]
    fn renders_sizes_in_kilobytes() {
        assert_eq!(kilobytes(16_777_216), "16384K");
        assert_eq!(kilobytes(65_536), "64K");
    }

    #[test]
    fn maps_both_byte_orders() {
        assert_eq!(byte_order("1234"), Some("Little Endian"));
        assert_eq!(byte_order("4321"), Some("Big Endian"));
    }

    #[test]
    fn rejects_an_unrecognised_byte_order() {
        assert_eq!(byte_order("9999"), None);
    }

    #[test]
    fn divides_counts() {
        assert_eq!(ratio(Some(4), Some(2)).as_deref(), Some("2"));
    }

    #[test]
    fn rejects_a_zero_denominator() {
        assert_eq!(ratio(Some(4), Some(0)), None);
    }

    #[test]
    fn reports_no_ratio_without_both_counts() {
        assert_eq!(ratio(Some(4), None), None);
        assert_eq!(ratio(None, Some(2)), None);
    }
}
