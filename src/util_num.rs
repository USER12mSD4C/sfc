//! Self-written, std-only GNU-compatible NUM parser shared by `head` and `tail`.
//!
//! GNU coreutils accept optional leading ASCII whitespace, an optional sign,
//! decimal digits, and block-size suffixes.  Values too large for the target
//! integer saturate rather than being rejected.

/// Sign of a parsed NUM.  `None` is distinct from an explicit `+` because
/// `tail` treats `+NUM` as a start offset while plain `NUM` means last NUM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumSign {
    None,
    Plus,
    Minus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParsedNum {
    pub magnitude: usize,
    pub sign: NumSign,
}

const KIB: u64 = 1 << 10;
const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;
const TIB: u64 = 1 << 40;
const PIB: u64 = 1 << 50;
const EIB: u64 = 1 << 60;

const KB: u64 = 1_000;
const MB: u64 = 1_000_000;
const GB: u64 = 1_000_000_000;
const TB: u64 = 1_000_000_000_000;
const PB: u64 = 1_000_000_000_000_000;
const EB: u64 = 1_000_000_000_000_000_000;

/// Multiplier for a GNU block-size suffix.  Suffix matching is deliberately
/// case-sensitive: `K` is binary while `KB` is decimal, and `kib` is invalid.
fn suffix_multiplier(suffix: &str) -> Option<u64> {
    let multiplier = match suffix {
        "" => 1,
        // GNU's bare `b` means 512-byte blocks, not a single byte.
        "b" => 512,
        "K" | "k" | "KiB" => KIB,
        "KB" => KB,
        "M" | "m" | "MiB" => MIB,
        "MB" => MB,
        "G" | "g" | "GiB" => GIB,
        "GB" => GB,
        "T" | "TiB" => TIB,
        "TB" => TB,
        "P" | "PiB" => PIB,
        "PB" => PB,
        "E" | "EiB" => EIB,
        "EB" => EB,
        // Beyond u64 the exact value no longer matters: callers saturate.
        "Z" | "ZiB" | "ZB" | "Y" | "YiB" | "YB" | "R" | "RiB" | "RB" | "Q" | "QiB"
        | "QB" => u64::MAX,
        _ => return None,
    };
    Some(multiplier)
}

fn to_usize_saturating(value: u64) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// Parse a GNU-style NUM.  Returns `None` for any malformed input so callers
/// can emit their kind-specific diagnostic (`lines` vs `bytes`).
pub fn parse_gnu_num(raw: &str) -> Option<ParsedNum> {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'\x0b') {
        i += 1;
    }

    let sign = match bytes.get(i) {
        Some(b'+') => {
            i += 1;
            NumSign::Plus
        }
        Some(b'-') => {
            i += 1;
            NumSign::Minus
        }
        _ => NumSign::None,
    };

    let digits_start = i;
    let mut value = 0u64;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value
            .saturating_mul(10)
            .saturating_add(u64::from(bytes[i] - b'0'));
        i += 1;
    }
    if i == digits_start {
        return None;
    }

    let multiplier = suffix_multiplier(&raw[i..])?;
    Some(ParsedNum {
        magnitude: to_usize_saturating(value.saturating_mul(multiplier)),
        sign,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_signs_whitespace_and_suffixes() {
        let n = parse_gnu_num(" 2").unwrap();
        assert_eq!(n.magnitude, 2);
        assert_eq!(n.sign, NumSign::None);
        let n = parse_gnu_num("-1K").unwrap();
        assert_eq!(n.magnitude, 1024);
        assert_eq!(n.sign, NumSign::Minus);
        let n = parse_gnu_num("+2KiB").unwrap();
        assert_eq!(n.magnitude, 2048);
        assert_eq!(n.sign, NumSign::Plus);
        let n = parse_gnu_num("3KB").unwrap();
        assert_eq!(n.magnitude, 3_000);
        let n = parse_gnu_num("2b").unwrap();
        assert_eq!(n.magnitude, 1_024);
    }

    #[test]
    fn rejects_non_gnu_forms() {
        for raw in ["", "x", "2 ", "0x2", "1.5K", "1KK", "2kib", "2B"] {
            assert!(parse_gnu_num(raw).is_none(), "unexpectedly accepted {raw:?}");
        }
    }

    #[test]
    fn saturates_large_values() {
        let n = parse_gnu_num("999999999999999999999999").unwrap();
        assert_eq!(n.magnitude, usize::MAX);
        let n = parse_gnu_num("1EiB").unwrap();
        assert_eq!(n.magnitude, 1 << 60);
        let n = parse_gnu_num("1ZiB").unwrap();
        assert_eq!(n.magnitude, usize::MAX);
    }
}
