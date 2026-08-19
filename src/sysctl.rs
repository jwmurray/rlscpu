//! Thin wrapper over the `sysctl` command.
//!
//! Every reader returns `None` for a key the machine does not have. That case
//! is ordinary rather than exceptional: each architecture leaves the other's
//! keys entirely absent, and the caller's response is always to omit the field.

use std::process::Command;

/// Reads a single key. `None` if the key is absent or holds no value.
pub fn get(key: &str) -> Option<String> {
    let output = Command::new("sysctl").arg("-n").arg(key).output().ok()?;
    if !output.status.success() {
        return None;
    }

    let value = String::from_utf8(output.stdout).ok()?.trim().to_string();
    if value.is_empty() { None } else { Some(value) }
}

/// Reads a key holding an integer.
pub fn get_i64(key: &str) -> Option<i64> {
    get(key)?.parse().ok()
}

/// Reads every key under `prefix` as `(key, value)` pairs.
pub fn subtree(prefix: &str) -> Vec<(String, String)> {
    let Ok(output) = Command::new("sysctl").arg(prefix).output() else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }

    match String::from_utf8(output.stdout) {
        Ok(text) => parse_subtree(&text),
        Err(_) => Vec::new(),
    }
}

/// Splits `sysctl` subtree output into pairs. Lines without a `key: value`
/// separator are skipped, which drops the continuation lines that a handful of
/// multi-line keys emit.
pub fn parse_subtree(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .filter_map(|line| line.split_once(": "))
        .map(|(key, value)| (key.trim().to_string(), value.trim().to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_key_value_pairs() {
        let output = "hw.optional.arm.FEAT_AES: 1\nhw.optional.neon: 1\n";
        assert_eq!(
            parse_subtree(output),
            vec![
                ("hw.optional.arm.FEAT_AES".to_string(), "1".to_string()),
                ("hw.optional.neon".to_string(), "1".to_string()),
            ]
        );
    }

    #[test]
    fn skips_lines_without_a_separator() {
        assert_eq!(parse_subtree("hw.optional.neon: 1\ngarbage\n").len(), 1);
    }

    #[test]
    fn keeps_values_containing_a_colon() {
        let pairs = parse_subtree("machdep.cpu.brand_string: Intel(R) Core(TM) i5: 1.60GHz\n");
        assert_eq!(pairs[0].1, "Intel(R) Core(TM) i5: 1.60GHz");
    }
}
