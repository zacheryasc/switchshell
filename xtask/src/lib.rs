use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

fn cargo_bin() -> String {
    option_env!("CARGO")
        .map(str::to_string)
        .unwrap_or_else(|| "cargo".to_string())
}

fn remove_inherited_build_context(command: &mut Command) {
    for (name, _) in std::env::vars_os() {
        let name_text = name.to_string_lossy();
        let package_scoped = name_text.starts_with("CARGO_PKG_")
            || name_text.starts_with("CARGO_FEATURE_")
            || name_text.starts_with("CARGO_CFG_")
            || name_text.starts_with("DEP_");
        let build_scoped = matches!(
            name_text.as_ref(),
            "CARGO_BIN_NAME"
                | "CARGO_CRATE_NAME"
                | "CARGO_MANIFEST_DIR"
                | "CARGO_MANIFEST_PATH"
                | "CARGO_PRIMARY_PACKAGE"
                | "DEBUG"
                | "HOST"
                | "NUM_JOBS"
                | "OPT_LEVEL"
                | "OUT_DIR"
                | "PROFILE"
                | "TARGET"
        );
        if package_scoped || build_scoped {
            command.env_remove(name);
        }
    }
}

fn cargo_command() -> Command {
    let mut command = Command::new(cargo_bin());
    remove_inherited_build_context(&mut command);
    command
}

pub fn print_usage() {
    println!(
        "\
USAGE: cargo xtask <command>

COMMANDS:
  check-switchshell-session
                      Check the Lean shell and file copy proofs and shared histories.
  switchshell-bundle --target TRIPLE --out DIR [--with-openssh DIR] [--binary PATH]
                      Build a reproducible ssh/scp/sftp client bundle."
    );
}

pub fn run_session_model() -> ExitCode {
    exit_code(check_session_model())
}

fn check_session_model() -> bool {
    ["SessionAuthority.lean", "FileCopy.lean"]
        .into_iter()
        .all(|model| {
            let mut lean = Command::new("lean");
            lean.current_dir(workspace_root().join("verification"))
                .args(["-DwarningAsError=true", "--run", model]);
            match swactor_process::command_status(&mut lean) {
                Ok(status) => status.success(),
                Err(error) => {
                    eprintln!(
                        "Switchshell model {model}: install Lean via elan, then retry: {error}"
                    );
                    false
                }
            }
        })
}

fn exit_code(ok: bool) -> ExitCode {
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask must live directly under the workspace root")
        .to_path_buf()
}

/// Bundle roles are hardlinks so one binary serves all four names.
const SWITCHSHELL_BUNDLE_ROLES: &[&str] = &["ssh", "scp", "sftp"];

/// OpenSSH programs copied when `--with-openssh` is supplied.
const SWITCHSHELL_BUNDLE_OPENSSH: &[&str] = &["ssh", "scp", "sftp", "sshd", "sftp-server"];

/// Shipped as `share/sshd_config.template`; bridge code fills the placeholders.
const SSHD_CONFIG_TEMPLATE: &str = "\
# Switchshell per-session sshd configuration template.
# {{state}} and {{session}} are replaced at bridge startup; {{accounts}} is a
# space-separated AllowUsers list.
HostKey {{state}}/ssh/host_ed25519
AuthorizedKeysFile {{state}}/ssh/session/{{session}}.authorized_keys
PasswordAuthentication no
KbdInteractiveAuthentication no
PubkeyAuthentication yes
PermitRootLogin no
UsePAM no
PidFile none
AllowUsers {{accounts}}
AllowTcpForwarding yes
AllowAgentForwarding yes
X11Forwarding yes
";

const KNOWN_HOSTS_MANAGED: &str = "\
# Managed by Switchshell. Host keys are pinned here when bridge access is enabled.
# Do not edit while a bridge session is active.
";

const OPENSSH_LICENSE_NOTICE: &str = "\
This Switchshell bundle does not include OpenSSH binaries. OpenSSH is
distributed under its own license; when OpenSSH is bundled, its license text is
included here. See https://www.openssh.com/ for source and license details.
";

struct SwitchshellBundleOptions {
    target: String,
    out: PathBuf,
    openssh: Option<PathBuf>,
    binary: Option<PathBuf>,
    source_date_epoch: u64,
}

/// `cargo xtask switchshell-bundle ...` entry point.
pub fn run_switchshell_bundle(args: &[String]) -> ExitCode {
    if args
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        println!("{}", switchshell_bundle_usage());
        return ExitCode::SUCCESS;
    }
    match build_switchshell_bundle(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("switchshell-bundle: {error}");
            ExitCode::from(2)
        }
    }
}

/// Build a reproducible Switchshell ssh/scp/sftp bundle from command arguments.
pub fn build_switchshell_bundle(args: &[String]) -> Result<(), String> {
    let options = parse_switchshell_bundle_options(args)?;
    if args
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        return Err(switchshell_bundle_usage());
    }
    let binary = match options.binary.clone() {
        Some(binary) => binary,
        None => build_switchshell_binary(&options.target)?,
    };
    bundle_switchshell(
        &binary,
        &options.target,
        options.openssh.as_deref(),
        &options.out,
        options.source_date_epoch,
    )
}

fn switchshell_bundle_usage() -> String {
    "\
usage: cargo xtask switchshell-bundle --target TRIPLE --out DIR [--with-openssh DIR] [--binary PATH]
  --target TRIPLE       target triple recorded in BUILD-INFO.json
  --out DIR             empty or absent bundle directory
  --with-openssh DIR    copy ssh, scp, sftp, sshd, sftp-server and a license
                        plus sshd-session and sshd-auth when supplied
  --binary PATH         use an already-built switchshell binary
  SOURCE_DATE_EPOCH     normalized file timestamp (default 0)"
        .to_string()
}

fn parse_switchshell_bundle_options(args: &[String]) -> Result<SwitchshellBundleOptions, String> {
    if args
        .iter()
        .any(|argument| argument == "--help" || argument == "-h")
    {
        return Err(switchshell_bundle_usage());
    }
    let mut target = None;
    let mut out = None;
    let mut openssh = None;
    let mut binary = std::env::var_os("SWITCHSHELL_BUNDLE_BINARY").map(PathBuf::from);
    let mut index = 0;
    while index < args.len() {
        let argument = &args[index];
        let take = |name: &str, index: &mut usize| -> Result<String, String> {
            *index += 1;
            args.get(*index)
                .cloned()
                .filter(|value| !value.is_empty())
                .ok_or_else(|| format!("{name} requires a value\n{}", switchshell_bundle_usage()))
        };
        match argument.as_str() {
            "--target" => target = Some(take("--target", &mut index)?),
            "--out" => out = Some(PathBuf::from(take("--out", &mut index)?)),
            "--with-openssh" => openssh = Some(PathBuf::from(take("--with-openssh", &mut index)?)),
            "--binary" => binary = Some(PathBuf::from(take("--binary", &mut index)?)),
            other => {
                if let Some(value) = other.strip_prefix("--target=") {
                    target = Some(value.to_string());
                } else if let Some(value) = other.strip_prefix("--out=") {
                    out = Some(PathBuf::from(value));
                } else if let Some(value) = other.strip_prefix("--with-openssh=") {
                    openssh = Some(PathBuf::from(value));
                } else if let Some(value) = other.strip_prefix("--binary=") {
                    binary = Some(PathBuf::from(value));
                } else {
                    return Err(format!(
                        "unknown switchshell-bundle argument `{other}`\n{}",
                        switchshell_bundle_usage()
                    ));
                }
            }
        }
        index += 1;
    }
    let target = target.ok_or_else(switchshell_bundle_usage)?;
    if target.trim().is_empty() {
        return Err("--target must not be empty".to_string());
    }
    let out = out.ok_or_else(switchshell_bundle_usage)?;
    if out.as_os_str().is_empty() {
        return Err("--out must not be empty".to_string());
    }
    let source_date_epoch = match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => value
            .parse::<u64>()
            .map_err(|_| format!("SOURCE_DATE_EPOCH is not a nonnegative integer: {value}"))?,
        Err(std::env::VarError::NotPresent) => 0,
        Err(error) => return Err(format!("SOURCE_DATE_EPOCH: {error}")),
    };
    Ok(SwitchshellBundleOptions {
        target,
        out,
        openssh,
        binary,
        source_date_epoch,
    })
}

fn build_switchshell_binary(target: &str) -> Result<PathBuf, String> {
    let root = workspace_root();
    let mut command = cargo_command();
    command.current_dir(&root).args([
        "build",
        "--locked",
        "--release",
        "-p",
        "switchshell",
        "--bin",
        "switchshell",
        "--target",
        target,
    ]);
    eprintln!(
        "switchshell-bundle: cargo build --locked --release -p switchshell --bin switchshell --target {target}"
    );
    let status = swactor_process::command_status(&mut command)
        .map_err(|error| format!("run cargo build: {error}"))?;
    if !status.success() {
        return Err(format!("cargo build failed: {status}"));
    }
    let target_directory = match std::env::var_os("CARGO_TARGET_DIR") {
        Some(directory) => {
            let directory = PathBuf::from(directory);
            if directory.is_absolute() {
                directory
            } else {
                root.join(directory)
            }
        }
        None => root.join("target"),
    };
    let suffix = if target.contains("windows") {
        ".exe"
    } else {
        ""
    };
    let binary = target_directory
        .join(target)
        .join("release")
        .join(format!("switchshell{suffix}"));
    if !binary.is_file() {
        return Err(format!(
            "cargo build succeeded but {} is missing",
            binary.display()
        ));
    }
    Ok(binary)
}

/// Assemble a bundle at `out`. Exposed for focused tests and release tooling.
pub fn bundle_switchshell(
    binary: &Path,
    target: &str,
    openssh: Option<&Path>,
    out: &Path,
    source_date_epoch: u64,
) -> Result<(), String> {
    if !binary.is_file() {
        return Err(format!(
            "switchshell binary {} is missing",
            binary.display()
        ));
    }
    let openssh_files = match openssh {
        Some(directory) => Some(validate_openssh(directory)?),
        None => None,
    };
    prepare_bundle_directory(out)?;

    let bin = out.join("bin");
    fs::create_dir_all(&bin).map_err(|error| format!("create {}: {error}", bin.display()))?;
    let bundled_binary = bin.join(switchshell_executable_name());
    fs::copy(binary, &bundled_binary)
        .map_err(|error| format!("copy {}: {error}", binary.display()))?;
    for role in SWITCHSHELL_BUNDLE_ROLES {
        let link = bin.join(role_executable_name(role));
        fs::hard_link(&bundled_binary, &link).map_err(|error| {
            format!(
                "hardlink {} to {}: {error}",
                link.display(),
                bundled_binary.display()
            )
        })?;
    }

    if let (Some(directory), Some(files)) = (openssh, &openssh_files) {
        let destination = out.join("libexec").join("openssh");
        fs::create_dir_all(&destination)
            .map_err(|error| format!("create {}: {error}", destination.display()))?;
        for source in files {
            let target = destination.join(source.file_name().expect("OpenSSH component name"));
            fs::copy(source, &target).map_err(|error| {
                format!("copy {} to {}: {error}", source.display(), target.display())
            })?;
        }
        let license = find_openssh_license(directory)?;
        let destination = out.join("licenses").join("OpenSSH-LICENSE");
        fs::create_dir_all(destination.parent().expect("license parent"))
            .map_err(|error| format!("create license directory: {error}"))?;
        fs::copy(&license, &destination).map_err(|error| {
            format!(
                "copy {} to {}: {error}",
                license.display(),
                destination.display()
            )
        })?;
    } else {
        let destination = out.join("licenses").join("OpenSSH-LICENSE");
        fs::create_dir_all(destination.parent().expect("license parent"))
            .map_err(|error| format!("create license directory: {error}"))?;
        fs::write(&destination, OPENSSH_LICENSE_NOTICE)
            .map_err(|error| format!("write {}: {error}", destination.display()))?;
    }

    let share = out.join("share");
    fs::create_dir_all(&share).map_err(|error| format!("create {}: {error}", share.display()))?;
    fs::write(share.join("sshd_config.template"), SSHD_CONFIG_TEMPLATE)
        .map_err(|error| format!("write sshd_config.template: {error}"))?;
    fs::write(share.join("known_hosts.managed"), KNOWN_HOSTS_MANAGED)
        .map_err(|error| format!("write known_hosts.managed: {error}"))?;

    let components = bundle_components(out)?;
    let build_info = serde_json::json!({
        "schema": 1,
        "target": target,
        "source_date_epoch": source_date_epoch,
        "components": components
            .iter()
            .map(|(path, sha256)| serde_json::json!({"path": path, "sha256": sha256}))
            .collect::<Vec<_>>(),
    });
    let mut bytes = serde_json::to_vec_pretty(&build_info)
        .map_err(|error| format!("serialize BUILD-INFO.json: {error}"))?;
    bytes.push(b'\n');
    fs::write(out.join("BUILD-INFO.json"), bytes)
        .map_err(|error| format!("write BUILD-INFO.json: {error}"))?;

    normalize_bundle_tree(out, source_date_epoch)?;
    Ok(())
}

fn prepare_bundle_directory(out: &Path) -> Result<(), String> {
    match fs::read_dir(out) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                return Err(format!(
                    "bundle output {} is not empty; choose a new directory",
                    out.display()
                ));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(out)
                .map_err(|error| format!("create {}: {error}", out.display()))?;
        }
        Err(error) => return Err(format!("inspect {}: {error}", out.display())),
    }
    Ok(())
}

fn switchshell_executable_name() -> &'static str {
    if cfg!(windows) {
        "switchshell.exe"
    } else {
        "switchshell"
    }
}

fn role_executable_name(role: &str) -> String {
    if cfg!(windows) {
        format!("{role}.exe")
    } else {
        role.to_string()
    }
}

fn openssh_candidate(directory: &Path, name: &str) -> PathBuf {
    let direct = directory.join(name);
    if direct.is_file() {
        return direct;
    }
    directory.join("libexec").join(name)
}

fn validate_openssh(directory: &Path) -> Result<Vec<PathBuf>, String> {
    if !directory.is_dir() {
        return Err(format!(
            "--with-openssh {} is not a directory",
            directory.display()
        ));
    }
    let mut files = Vec::new();
    for name in SWITCHSHELL_BUNDLE_OPENSSH {
        let candidate = openssh_candidate(directory, name);
        if !candidate.is_file() {
            return Err(format!(
                "--with-openssh is missing {}/{name}",
                directory.display()
            ));
        }
        files.push(candidate);
    }
    // OpenSSH 9.8 split out the session helper; 10.0 split authentication
    // out of that helper. Never execute a potentially cross-target daemon.
    let session = openssh_candidate(directory, "sshd-session");
    let auth = openssh_candidate(directory, "sshd-auth");
    if session.is_file() {
        files.push(session);
        if auth.is_file() {
            files.push(auth);
        }
    } else if auth.is_file() {
        return Err("--with-openssh supplied sshd-auth without sshd-session".to_string());
    }
    Ok(files)
}

fn find_openssh_license(directory: &Path) -> Result<PathBuf, String> {
    for name in [
        "OpenSSH-LICENSE",
        "LICENSE",
        "LICENCE",
        "COPYING",
        "LICENSE.txt",
    ] {
        let candidate = directory.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!(
        "--with-openssh {} has no OpenSSH license file",
        directory.display()
    ))
}

fn bundle_components(root: &Path) -> Result<Vec<(String, String)>, String> {
    let mut files = Vec::new();
    collect_bundle_files(root, root, &mut files)?;
    files.sort();
    let mut components = Vec::with_capacity(files.len());
    for path in files {
        if path == "BUILD-INFO.json" {
            continue;
        }
        let bytes = fs::read(root.join(&path))
            .map_err(|error| format!("read component {path}: {error}"))?;
        let digest = data_plane::blob::ContentDigest::sha256(&bytes);
        components.push((path, swactor_transport::hex_encode(digest.bytes())));
    }
    Ok(components)
}

fn collect_bundle_files(
    root: &Path,
    directory: &Path,
    out: &mut Vec<String>,
) -> Result<(), String> {
    let mut entries = fs::read_dir(directory)
        .map_err(|error| format!("read {}: {error}", directory.display()))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|error| format!("read {}: {error}", directory.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("inspect {}: {error}", path.display()))?;
        if metadata.is_dir() {
            collect_bundle_files(root, &path, out)?;
        } else {
            let relative = path
                .strip_prefix(root)
                .map_err(|error| format!("relative path {}: {error}", path.display()))?;
            out.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

fn normalize_bundle_tree(root: &Path, source_date_epoch: u64) -> Result<(), String> {
    let timestamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(source_date_epoch);
    normalize_bundle_directory(root, root, &timestamp)
}

fn normalize_bundle_directory(
    root: &Path,
    directory: &Path,
    timestamp: &SystemTime,
) -> Result<(), String> {
    let mut entries = fs::read_dir(directory)
        .map_err(|error| format!("read {}: {error}", directory.display()))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|error| format!("read {}: {error}", directory.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)
            .map_err(|error| format!("inspect {}: {error}", path.display()))?;
        if metadata.is_dir() {
            normalize_bundle_directory(root, &path, timestamp)?;
        }
        let relative = path
            .strip_prefix(root)
            .map_err(|error| format!("relative path {}: {error}", path.display()))?;
        let executable = relative.starts_with("bin")
            || relative.starts_with(Path::new("libexec"))
                && relative
                    .strip_prefix(Path::new("libexec"))
                    .is_ok_and(|rest| rest.starts_with("openssh"));
        set_bundle_permissions(&path, executable)?;
        set_normalized_mtime(&path, timestamp)?;
    }
    set_bundle_permissions(directory, true)?;
    set_normalized_mtime(directory, timestamp)
}

fn set_bundle_permissions(path: &Path, executable: bool) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if path.is_dir() || executable {
            0o755
        } else {
            0o644
        };
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|error| format!("chmod {}: {error}", path.display()))?;
    }
    #[cfg(not(unix))]
    {
        let _ = (path, executable);
    }
    Ok(())
}

fn set_normalized_mtime(path: &Path, timestamp: &SystemTime) -> Result<(), String> {
    #[cfg(windows)]
    if path.is_dir() {
        // std cannot open a directory for `set_modified` on Windows.
        return Ok(());
    }
    let file = if path.is_dir() {
        fs::File::open(path)
    } else {
        fs::OpenOptions::new().write(true).open(path)
    };
    let file = file.map_err(|error| format!("open {} for mtime: {error}", path.display()))?;
    file.set_modified(*timestamp)
        .map_err(|error| format!("set mtime {}: {error}", path.display()))
}

#[cfg(test)]
mod switchshell_bundle_tests {
    use super::*;

    fn fixture(root: &std::path::Path) -> std::path::PathBuf {
        fs::create_dir_all(root.join("openssh")).unwrap();
        for name in SWITCHSHELL_BUNDLE_OPENSSH {
            fs::write(root.join("openssh").join(name), name).unwrap();
        }
        fs::write(root.join("openssh").join("LICENSE"), "license").unwrap();
        let binary = root.join("switchshell");
        fs::write(&binary, b"binary").unwrap();
        binary
    }

    fn snapshot(root: &std::path::Path) -> Vec<(String, Vec<u8>, u64, u32)> {
        fn walk(
            root: &std::path::Path,
            directory: &std::path::Path,
            entries: &mut Vec<(String, Vec<u8>, u64, u32)>,
        ) {
            for entry in fs::read_dir(directory).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                let metadata = fs::metadata(&path).unwrap();
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                let modified = metadata
                    .modified()
                    .unwrap()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_secs();
                let mode = {
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        metadata.permissions().mode()
                    }
                    #[cfg(not(unix))]
                    {
                        0
                    }
                };
                if metadata.is_dir() {
                    entries.push((format!("{relative}/"), Vec::new(), modified, mode));
                    walk(root, &path, entries);
                } else {
                    entries.push((relative, fs::read(&path).unwrap(), modified, mode));
                }
            }
        }
        let mut entries = Vec::new();
        walk(root, root, &mut entries);
        entries.sort();
        entries
    }

    #[test]
    fn two_bundles_are_byte_identical() {
        let root = std::env::temp_dir().join(format!(
            "switchshell-bundle-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let binary = fixture(&root);
        let first = root.join("out-1");
        let second = root.join("out-2");
        bundle_switchshell(
            &binary,
            "x86_64-test",
            Some(&root.join("openssh")),
            &first,
            1_700_000_000,
        )
        .unwrap();
        bundle_switchshell(
            &binary,
            "x86_64-test",
            Some(&root.join("openssh")),
            &second,
            1_700_000_000,
        )
        .unwrap();
        assert_eq!(snapshot(&first), snapshot(&second));
        let build_info: serde_json::Value =
            serde_json::from_slice(&fs::read(first.join("BUILD-INFO.json")).unwrap()).unwrap();
        assert_eq!(build_info["target"], "x86_64-test");
        assert_eq!(build_info["source_date_epoch"], 1_700_000_000u64);
        assert!(build_info["components"].as_array().unwrap().len() >= 10);
        assert!(
            first
                .join("bin")
                .join(role_executable_name("ssh"))
                .is_file()
        );
        assert!(first.join("libexec/openssh/sshd").is_file());
        assert!(first.join("licenses/OpenSSH-LICENSE").is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_required_inputs_fail() {
        let root = std::env::temp_dir().join(format!(
            "switchshell-bundle-missing-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let out = root.join("out");
        let error = bundle_switchshell(&root.join("absent"), "triple", None, &out, 0).unwrap_err();
        assert!(error.contains("missing"), "{error}");
        let binary = root.join("switchshell");
        fs::write(&binary, b"binary").unwrap();
        bundle_switchshell(&binary, "triple", None, &out, 0).unwrap();
        assert!(out.join("licenses/OpenSSH-LICENSE").is_file());
        assert!(!out.join("libexec").exists());
        fs::write(&binary, b"different").unwrap();
        let error = bundle_switchshell(&binary, "triple", None, &out, 0).unwrap_err();
        assert!(error.contains("not empty"), "{error}");
        fs::remove_dir_all(root).unwrap();
    }
}
