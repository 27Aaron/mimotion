use std::ffi::OsString;

use super::{CliAction, help_text, parse_args, version_text};

fn parse(args: &[&str]) -> Result<CliAction, String> {
    parse_args(args.iter().map(OsString::from)).map_err(|err| err.to_string())
}

#[test]
fn parses_empty_args_as_run() {
    assert_eq!(parse(&[]), Ok(CliAction::Run));
}

#[test]
fn parses_help_flags() {
    assert_eq!(parse(&["-h"]), Ok(CliAction::Help));
    assert_eq!(parse(&["--help"]), Ok(CliAction::Help));
}

#[test]
fn parses_version_flags() {
    assert_eq!(parse(&["-V"]), Ok(CliAction::Version));
    assert_eq!(parse(&["--version"]), Ok(CliAction::Version));
}

#[test]
fn rejects_unknown_and_extra_arguments() {
    let unknown = parse(&["--unknown"]).unwrap_err();
    assert!(unknown.contains("unexpected argument '--unknown'"));
    assert!(unknown.contains("try '--help'"));

    let positional = parse(&["serve"]).unwrap_err();
    assert!(positional.contains("unexpected argument 'serve'"));

    let extra = parse(&["--version", "--help"]).unwrap_err();
    assert!(extra.contains("unexpected argument '--help'"));
}

#[cfg(unix)]
#[test]
fn rejects_non_utf8_arguments_without_panicking() {
    use std::os::unix::ffi::OsStringExt;

    let raw = OsString::from_vec(vec![0xff, 0xfe]);
    let error = parse_args([raw]).unwrap_err().to_string();
    assert!(error.contains("unexpected argument"));
}

#[test]
fn version_and_help_contain_package_metadata() {
    assert_eq!(
        version_text(),
        format!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"))
    );

    let help = help_text();
    assert!(help.contains(env!("CARGO_PKG_DESCRIPTION")));
    assert!(help.contains("-h, --help"));
    assert!(help.contains("-V, --version"));
    assert!(help.contains("DATABASE_URL"));
    assert!(help.contains("ENCRYPTION_KEY"));
    assert!(help.contains("JWT_SECRET"));
}
