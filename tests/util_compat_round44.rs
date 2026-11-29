use std::process::Command;

fn date_bin() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_date"))
}

fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(date_bin())
        .args(args)
        .env("TZ", "UTC")
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

fn formatted(date: &str, format: &str) -> String {
    let (out, err, rc) = run(&["-d", date, format]);
    assert_eq!(rc, 0, "date {:?}: {}", date, err);
    out
}

#[test]
fn date_absolute_forms_and_validation() {
    assert_eq!(
        formatted("Thu, 02 Jan 2020 03:04:05 UTC", "+%F %T %s"),
        "2020-01-02 03:04:05 1577934245\n"
    );
    assert_eq!(
        formatted("Thu, 02 Jan 2020 03:04:05 +0000", "+%F %T %s"),
        "2020-01-02 03:04:05 1577934245\n"
    );
    assert_eq!(formatted("Jan 2, 2020", "+%F"), "2020-01-02\n");

    for bad in ["2020-02-30", "20200102.030405"] {
        let (out, err, rc) = run(&["-d", bad, "+%F"]);
        assert_eq!(rc, 1, "{} should be rejected", bad);
        assert!(out.is_empty(), "{} produced {:?}", bad, out);
        assert!(err.contains("invalid date"), "{} produced {:?}", bad, err);
    }
}

#[test]
fn date_calendar_month_year_arithmetic() {
    // GNU lets an overflowing day roll into the next month; it does not
    // clamp Jan 31 to Feb 29, nor jump to the first of the month.
    for (date, expected) in [
        ("2020-01-31 +1 month", "2020-03-02\n"),
        ("2020-03-31 -1 month", "2020-03-02\n"),
        ("2020-02-29 +1 year", "2021-03-01\n"),
        ("2020-01-02 +1 month", "2020-02-02\n"),
        ("2020-01-02 +1 month 2 days", "2020-02-04\n"),
    ] {
        assert_eq!(formatted(date, "+%F"), expected, "{}", date);
    }
}

#[test]
fn date_relative_terms_use_absolute_base() {
    for (date, format, expected) in [
        ("2020-01-02 00:00 2 days 3 hours ago", "+%F %T", "2020-01-03 21:00:00\n"),
        ("2020-01-02 1 day 12:00", "+%F %T", "2020-01-03 12:00:00\n"),
        ("2020-01-02 1pm", "+%F %T", "2020-01-02 13:00:00\n"),
        ("2020-01-02 12:00 am", "+%F %T", "2020-01-02 00:00:00\n"),
        ("2020-01-02 yesterday 12:00", "+%F %T", "2020-01-01 12:00:00\n"),
        ("2020-01-05 next Sunday", "+%F %T", "2020-01-05 00:00:00\n"),
    ] {
        assert_eq!(formatted(date, format), expected, "{}", date);
    }
}

#[test]
fn date_now_relative_clock_is_stable() {
    // Only the wall clock is asserted so the result does not depend on the
    // day on which the test runs.
    for (date, expected) in [
        ("today 12:34", "12:34\n"),
        ("1pm", "13:00\n"),
        ("12:00 am", "00:00\n"),
        ("yesterday 12:00", "12:00\n"),
        ("Sunday 12:00", "12:00\n"),
        ("next Sunday 12:00", "12:00\n"),
        ("last Sunday 12:00", "12:00\n"),
        ("1 day ago 12:00", "12:00\n"),
    ] {
        assert_eq!(formatted(date, "+%H:%M"), expected, "{}", date);
    }
}

#[test]
fn date_quarter_format_specifier() {
    for (date, expected) in [
        ("2020-01-02", "1"),
        ("2020-04-02", "2"),
        ("2020-07-02", "3"),
        ("2020-10-02", "4"),
    ] {
        assert_eq!(formatted(date, "+%q"), format!("{expected}\n"), "{}", date);
        assert_eq!(formatted(date, "+%3q"), format!("{expected:0>3}\n"), "{}", date);
    }
}
