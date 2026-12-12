# Switchshell

Switchshell connects devices over authenticated QUIC for interactive shells,
command execution and single-file copies. It tries direct connections first and
can use relays across NAT.

**Current access model:** the receiving device grants capabilities to a device
key. A `shell` grant lets that device run programs as the daemon's OS account.
This is **not** SSH user authentication. The [MVP plan](docs/drafts/SWITCHSHELL_MVP_IMPLEMENTATION_PLAN.md)
describes proposed changes, not features available today.

## Build

Use a Git checkout, Git 2.49+, Python 3.11+ and rustup. Run from the repository root:

```sh
bash tools/setup-swactor.sh
cargo build --locked
target/debug/switchshell --version
```

The setup script checks out [Swactor](https://github.com/zacheryasc/swactor)
in `../switchshell-swactor` at the revision in `.cargo/config.toml` without
overwriting an existing checkout. If GitHub does not yet have the revision, use
`SWACTOR_SOURCE=../swactor bash tools/setup-swactor.sh` with a local clone
containing that commit. Cargo requires `=0.1.0` for the imported crates.
`--version` reports the Switchshell commit with `-dirty` for local changes
or an unpinned dependency.

## Connect two devices

Run the following on each device with a distinct name, such as `laptop` and
`desktop`. Use a regular user account. Linux foreground sessions require
`/usr/bin/bwrap` and permission to create user and PID namespaces.

```sh
umask 077
cp -n bootstrap.json target/debug/bootstrap.json
target/debug/switchshell --state .config/switchshell --name laptop
```

Keep both daemons running. The bootstrap file belongs next to the executable;
it supplies connection hints, not permissions. Verify the printed public IDs
out of band. Never copy private state between devices. Keep the dashboard on
loopback (default `http://127.0.0.1:9091`).

In a second terminal on each device, run `export PATH="$PWD/target/debug:$PATH"`
as the same user that started the daemon. Set `LAPTOP_ID` and `DESKTOP_ID`
to the verified public IDs. On the desktop, authorize the laptop:

```sh
switchshell grant "$LAPTOP_ID" --caps shell,copy --label laptop
```

On the laptop, admit the desktop. Omitting `--caps` grants no permissions
to a new peer and preserves any existing permissions:

```sh
switchshell grant "$DESKTOP_ID" --label desktop
switchshell peers
switchshell exec desktop -- uname -a
switchshell connect desktop
switchshell cp ./report.txt desktop:report.txt
```

`exec` passes arguments literally. `cp` copies one regular file, without globs
or recursion. Names bind to keys on first use. `forget-name NAME` clears a
binding; `drop NODE` blocks a key. Preserve identity and ACL files across upgrades.
Restart the daemon after replacing its binary so client and daemon versions match.

## SSH compatibility

The bundle provides `ssh`, `scp` and `sftp` entry points. Test them by absolute
path before changing your `PATH`:

```sh
cargo xtask switchshell-bundle --target x86_64-unknown-linux-gnu \
  --binary target/debug/switchshell --out target/switchshell-bundle
target/switchshell-bundle/bin/ssh --explain desktop uptime
```

The shim handles supported operations natively and delegates others to OpenSSH.
The optional peer bridge requires `SWITCHSHELL_SSH_BRIDGE=1`, a usable `sshd`
and a served account. Set `SWITCHSHELL_SSH_NO_DIRECT=1` to forbid direct SSH
fallback for enrolled peers. Calling `/usr/bin/ssh` bypasses the shim.

## Development

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p switchshell --bin switchshell sshshim::
cargo test --locked -p switchshell --test ssh_shim_dispatch --test ssh_shim_versions
```

Use the [SSH matrix](verification/ssh/matrix.tsv) and [peering contract](verification/peering/CONTRACT.md)
for broader verification. Build the standalone binary with `cargo switchshell-dist`.
The current system service runs with elevated privileges; a shell grant there
confers those privileges. Do not use live fleet state for qualification.
