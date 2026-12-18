use std::process::Command;

fn bin() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_mimotion"));
    cmd.env_clear();
    cmd
}

#[test]
fn version_flag_prints_version_and_exits_zero() {
    let expected = format!("{} {}\n", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));

    for flag in ["-V", "--version"] {
        let output = bin().arg(flag).output().expect("failed to run mimotion");
        assert!(output.status.success(), "{flag} should exit 0");
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn help_flag_prints_usage_and_exits_zero() {
    for flag in ["-h", "--help"] {
        let output = bin().arg(flag).output().expect("failed to run mimotion");
        assert!(output.status.success(), "{flag} should exit 0");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Usage: mimotion [OPTIONS]"));
        assert!(stdout.contains("-h, --help"));
        assert!(stdout.contains("-V, --version"));
        assert!(stdout.contains("Environment Variables:"));
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn unknown_flag_exits_with_usage_error() {
    let output = bin()
        .arg("--unknown-flag")
        .output()
        .expect("failed to run mimotion");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unexpected argument '--unknown-flag'"));
    assert!(stderr.contains("--help"));
}
