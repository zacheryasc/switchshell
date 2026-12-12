use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("lint package lives under tools/")
        .to_path_buf()
}

fn cargo_check_command(fixture: &str, extra_args: &[&str]) -> Command {
    let root = repository_root();
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    // The driver records policy sources in each workspace unit's dep-info.
    let target_dir = root.join("target/actor-control-flow-contracts");
    let wrapper = root.join("tools/actor-control-flow-lint/workspace-rustc.py");

    let mut command = Command::new(env!("CARGO"));
    command
        .arg("check")
        .arg("--quiet")
        .args(extra_args)
        .current_dir(fixture_dir)
        .env("CARGO_TARGET_DIR", target_dir)
        .env("CARGO_TERM_COLOR", "never")
        .env("RUSTC_WORKSPACE_WRAPPER", wrapper)
        .env_remove("CARGO_MAKEFLAGS")
        .env_remove("MAKEFLAGS");
    command
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn compiler_policy_contracts() {
    // Process coordination belongs to this actual test root, not a privileged
    // package or an ungoverned helper. Closures keep their lexical root.
    let cargo_check = |fixture: &str, extra_args: &[&str]| {
        cargo_check_command(fixture, extra_args)
            .output()
            .expect("run fixture cargo check")
    };
    let fail_cases: &[(&str, &[&str], &[&str])] = &[
        (
            "pass-diagnostic-writer",
            &["--features=neighbor"],
            &["thread sleeping"],
        ),
        (
            "pass-diagnostic-writer",
            &["--features=second-park"],
            &["thread sleeping"],
        ),
        (
            "pass-diagnostic-writer",
            &["--features=closure"],
            &["thread sleeping"],
        ),
        (
            "pass-diagnostic-writer",
            &["--features=timed"],
            &["unapproved timing primitive"],
        ),
        (
            "fixture-boundaries",
            &["--features=async-spawn"],
            &["asynchronous task spawning"],
        ),
        (
            "fixture-boundaries",
            &["--features=mint-outside-boundary"],
            &["task-capability minting violation"],
        ),
        (
            "fixture-boundaries",
            &["--features=actor-processes"],
            &["process creation", "OS thread creation"],
        ),
        (
            "fixture-boundaries",
            &["--features=timer"],
            &["unapproved timing primitive"],
        ),
    ];
    for &(fixture, args, diagnostics) in fail_cases {
        let output = cargo_check(fixture, args);
        assert!(
            !output.status.success(),
            "forbidden fixture `{fixture}` compiled"
        );
        let errors = stderr(&output);
        for expected in diagnostics {
            assert!(
                errors.contains(expected),
                "fixture `{fixture}` missing `{expected}` diagnostic:\n{errors}"
            );
        }
    }

    for (fixture, args) in [
        ("fixture-boundaries", &[][..]),
        ("pass-diagnostic-writer", &[][..]),
    ] {
        let output = cargo_check(fixture, args);
        assert!(
            output.status.success(),
            "compile-pass fixture `{fixture}` failed:\n{}",
            stderr(&output)
        );
    }
}
