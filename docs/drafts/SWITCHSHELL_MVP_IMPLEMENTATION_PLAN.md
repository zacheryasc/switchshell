# Switchshell MVP — repository implementation plan

| Field | Scope |
|---|---|
| Status | Proposed implementation; **not** a description of shipped MVP behavior |
| Baseline | `development` at `a3da458` plus the working tree's [sibling Swactor checkout](../../tools/setup-swactor.sh) pinned by [`swactor.rev`](../../swactor.rev) · static source review · paths and commands relative to the repository root |
| Target | *Switchshell — MVP Product Specification* (draft), §§1–13 |
| Reading key | **Current** = source at the baseline. **Target**, **new**, and all work items = proposed changes. Test IDs refer to [the existing SSH matrix](../../verification/ssh/matrix.tsv) unless marked new. |
| Dependency boundary | [Root Cargo workspace](../../Cargo.toml) owns product policy, CLI and protocols. [Swactor](../REPOSITORY_EXTRACTION_SPEC.md#3-repository-ownership) supplies the pinned engine, transport, distribution and process libraries. No second runtime or fork of those libraries. |

**First release blocker: replace the authorization path, not the SSH parser.** Today the native path trusts device grants, and the bridge supplies its own accepted key. Neither establishes the requested user's authority under the target account's existing SSH policy.

[Repository map](#1-repository-map) · [Delivery](#2-delivery-graph) · [Trust](#3-device-state-and-removal) · [Enrollment](#4-enrollment) · [Routing](#5-resolution-and-executor-selection) · [User authority](#6-native-authentication-and-account-policy) · [Executors](#7-executor-changes) · [Connectivity](#8-connectivity-and-diagnostics) · [Installation](#9-installation-and-upgrades) · [Qualification](#10-verification-and-release-gates)

## 1. Repository map

### 1.1 Keep, change, retire

| MVP | Current implementation | Required delta | Work |
|---|---|---|---|
| §§1, 2.1, 2.4 · drop-in roles | [`main`](../../src/main.rs#L853) → [`Role::from_argv0`](../../src/sshshim/types.rs#L24) → `dispatch::preflight` / `prepare_with_features` → one `Tier` | Keep four names, raw `OsString` argv, stdio and status. Add native SCP dispatch; no extra `rsync` executable. | W0, W3, W7 |
| §§2.2–2.3 · enrollment | [`identity`, `grant`, `revoke`, `drop`, `forget-name`](../../src/main.rs#L242); no `enroll`, `pair` or `join` command | SSH bootstrap and one-use invitations converge on one bilateral device transaction. | W1, W4 |
| §§2.5, 12 · management | [`admin::Request`, `Op`, `handle`, `peers`](../../src/admin.rs#L18) return ACL/map data; [`--explain`](../../src/sshshim/explain.rs#L13) emits plan data | Pair-only inventory, immediate `remove`, local `doctor`, service/transport/version diagnostics. | W1, W8 |
| §§3.1, 3.4 · trust | [`load_identity`](../../src/main.rs#L406), [`Access`, `State`, `Grant`](../../src/access.rs#L22), [`NameBindings`](../../src/names.rs#L24), [`peer_store`](../../src/peer_store.rs) | Retain persistent Iroh keys, pinning and revocation watchers. No seed, name, map record or historical ACL entry implicitly pairs a device. | W1 |
| §§3.2–3.3 · SSH authority | [`A5`–`A8`](../../src/sshshim/capability/mod.rs#L73) classify local account and identity options; [`Service::request`](../../src/remote_shell.rs#L389) checks `Capability::Shell` / `Copy` | Authenticate an SSH user for **every invocation**, including forwarding-only and files. Enforce account policy before effects. | W5, W6, W7 |
| §4 · config | [`argv::parse`](../../src/sshshim/argv.rs#L67), [`config::load_report`](../../src/sshshim/config/mod.rs#L139), `parser::Values`, [`oracle::dump`](../../src/sshshim/config/oracle.rs#L31) | Add system config, ordered key selection and option provenance. Stop treating a recognized keyword as implemented behavior. | W3 |
| §5 · fallback | [`Plan`, `Tier`, `PlanError`](../../src/sshshim/types.rs#L261), [`decide_with`](../../src/sshshim/plan.rs#L665), `native::drive`, `delegate::run_bridged`, `exec::run_direct` | Keep the three executors. Separate unsupported, denied and indeterminate outcomes; replace synthetic bridge credentials. | W0, W3, W5 |
| §6 · connectivity | [`run_node`, `IrohDriverConfig`](../../src/main.rs#L1116), [`drive_peers`](../../src/main.rs#L454), [`Lifecycle`](../../src/lifecycle.rs), [`Connections`](../../src/remote_shell/transport.rs) | Pair-scoped admission and reconnect; bounded, observable paths independent of the dashboard. | W1, W8 |
| §7 · shell | [`NativeSession`](../../src/sshshim/native.rs#L33), [`Frame`](../../src/protocol.rs#L41), [`SessionActor`](../../src/session.rs#L166), [`cli_terminal`](../../src/cli_terminal.rs) | Retain PTY and byte pumps. Bind process, home, environment, control and cleanup to verified account. | W5, W6 |
| §8 · forwarding | [`forward`](../../src/sshshim/forward/mod.rs): local mux, `ForwardOpen`, `Control`, `StreamOpen`, SOCKS5, peer `Service` | Authorize before bind and on each actual destination, including dynamic opens. Add Windows local mux transport. | W6 |
| §9 · files | [`file_copy::Command::{Put,Get}`](../../src/file_copy.rs#L72) handles one regular file. [`BUILD_PHASE = Phase::Three`](../../src/sshshim/capability/mod.rs#L20) leaves SCP/SFTP rows non-native. | Adapt the streaming engine for eligible SCP batches, recursion and `-p`. Always delegate SFTP and legacy SCP. | W7 |
| §10 · lifecycle | [`InstallRequest`, `InstallMode`, `Qualification`](../../src/sshshim/install.rs#L28); independent root/LocalSystem setup; [`xtask::bundle_switchshell`](../../xtask/src/lib.rs#L309) | Per-user service by default; system and portable modes; signed native packages, recoverable activation, ownership-aware removal. No OpenSSH payload. | W2, W9 |
| §11 · optional features | [`run_node`](../../src/main.rs#L1150) constructs telemetry, observability and dashboard; [`Lifecycle::on_start`](../../src/lifecycle.rs#L112) arms timers | No dashboard listener, collector, telemetry ALPN or probe loop by default. Copy engine remains core. | W2, W8 |
| §13 · boundaries | [`cluster::install`](../../src/cluster.rs#L61) installs membership and peer-map actors | No transitive trust, VPN, DNS takeover, user database, fleet policy, orchestration, native SFTP, session resurrection or command replay. | All |

### 1.2 Contract changes to land with the code

| Existing source of truth | Superseded behavior | Replacement acceptance rule |
|---|---|---|
| [SSH replacement §§1–3, 5–8, 10](../SSH_REPLACEMENT_SPEC.md) | `-i` ignored, `shell` authority, managed host keys, generated per-session `sshd`, native copy closed, bundled fallback | Real SSH user proof; ordinary OpenSSH host verification on delegated connections; native SCP preferred independently of `sshd`; system programs only. |
| [Distributed peering §§2–4](../DISTRIBUTED_PEERING_SPEC.md) and [behavior §§1–2, 5](../SWITCHSHELL_SPEC.md) | Grants plus seeds admit; first-use discovery binds names; shell/copy rights follow the device | Only committed pairs admit. Authentication pins names. Device revocation and SSH key changes are independent. |
| [README](../../README.md) and [testing guide](../TESTING.md) | Bootstrap beside executable, manual grants, dashboard startup, privileged member setup, optional OpenSSH bundle | Install → enroll or pair → original commands; recovery and dependency errors; opt-in monitoring. |
| [Production model mapping](../../verification/peering/PRODUCTION_MAPPING.md) | Capability-based events; stale `machine` reference | Update the events, adapters and model together. `Capability` already has only `Shell`, `Copy`, `Telemetry`; [`state_from_document`](../../src/access.rs#L390) already filters retired `machine` values. Do not add a Machine migration subsystem. |

**Keep two concepts distinct:** `sshshim::Capability` describes what an executor implements. `access::Capability` currently grants remote privileges. Retain the former; remove shell/copy grants from the latter.

## 2. Delivery graph

```mermaid
flowchart LR
    W0["W0 Contracts and failure classes"] --> W1["W1 Pair store and revocation"]
    W0 --> W2["W2 Headless install and artifact"]
    W0 --> W3["W3 Config and real OpenSSH"]
    W1 --> W4["W4 Enroll, pair, join"]
    W2 --> W4
    W3 --> W4
    W1 --> W5["W5 User proof and policy"]
    W3 --> W5
    W5 --> W6["W6 Shell and forwarding"]
    W5 --> W7["W7 Native SCP"]
    W1 --> W8["W8 Paths and diagnostics"]
    W2 --> W8
    W4 --> W9["W9 Platform and release gates"]
    W6 --> W9
    W7 --> W9
    W8 --> W9
```

| Work | Independently reviewable output | Merge gate |
|---|---|---|
| W0 | New contract rows, typed result matrix, wire allocation and negative fixtures | No effect-capable legacy request can run under pair-only admission. Record baseline and new expectations separately. |
| W1 | Versioned pair store, local admin mutation, pin lookup, cancellation, model events | A–B and B–C never admit A–C. Remove/re-add cannot revive an old lease. |
| W2 | Unprivileged headless daemon; system-only OpenSSH discovery; signed, stageable bundle | Clean install starts IPC without hand-edited bootstrap, HTTP or telemetry. Restore previous compatible build after interrupted activation. |
| W3 | Single resolution snapshot, compatibility planner, ordinary OpenSSH bridge and direct path | Unknown options preserved. Existing allowed key works over bridge; unauthorized key fails. No synthetic SSH identity. |
| W4 | Both enrollment paths, `peers` and `remove` | From a clean remote account, enroll once, restart both ends, reconnect by alias. Concurrent consumption of a code creates exactly one pair. |
| W5 | Public-key client, wire challenge, account resolver, restriction checks and invocation lease | Correct key and wrong key give different results on the **same** pair; no operation by device identity alone. |
| W6 | Authenticated shell, command, optional CLI adapters, forwarding | Bytes, statuses, PTY behavior, restricted keys, concurrent cleanup and forwarding-only cases pass. |
| W7 | SCP planner and batch protocol over existing receiver | Multi-file and recursive copies work with `sshd` absent; lost acknowledgment cannot produce success or a second publication. |
| W8 | Passive transport status, bounded recovery, `doctor`, diagnostic redaction | Report the selected path or `unknown`; no application bytes in diagnostics; partition cannot trigger replay. |
| W9 | Six platform/architecture outcomes, package channels, upgrade/recovery and release evidence | No required surface marked blocked or unverified. Ship the artifact actually tested. |

**Rollout order:** first usable slice = W0–W4 with eligible traffic delegated to real OpenSSH. Do not advertise a native operation until W5 and its W6/W7 enforcement path both pass. Do not ship that intermediate slice as the MVP.

## 3. Device state and removal

### 3.1 Durable data contract — W1

| State | Current | Target / migration |
|---|---|---|
| `identity.key` | Exactly 32 bytes; generated on absence by `load_identity` | Preserve bytes across upgrades, restarts and address changes. Generate only for a fresh state root. Existing enrollment with missing, truncated or foreign identity → stop and diagnose; no silent rotation. |
| `access.json` | v1 `Document<StoredGrant> { version, node, peers, blocked }`; `State::is_admitted` = not blocked and (grant or seed) | **v2**, single durable source: `node`, monotonic `revision`, `pairs[PublicKey]`, `blocked`, pending enrollment transactions. Pair record: `pair_id`, local `epoch`, pinned routes, label, verification state. No SSH users, authorized keys or shell/copy rights. |
| `names.json` | [`NameBindings::remember`](../../src/names.rs#L75) persists node-scoped names; [`plan::Names`](../../src/sshshim/plan.rs#L25) independently reads operator/default paths | Import existing pins as conflict constraints, **not** proof of pairing. Move verified route bindings into the same v2 commit as the pair. Keep the old file as migration input only; one live resolver for shim, daemon, forwarding and proxy. |
| `bootstrap.json`, `--peer` | [`Bootstrap::load`](../../src/bootstrap.rs#L39) requires adjacent v2 file. Seeds enter `State::admitted`. | Absent file → empty defaults and public relays. Preserve explicit custom relay. Malformed explicit file → error. Never admit a seed or join it merely because it appears in config. |
| `peer-records.json` | Signed, cached gossip in `peer_store`; labels and relay hints | Cache miss/corruption ≠ trust loss. Filter hints by active pair. No third-party enrollment, name replacement, peer inventory disclosure or connection initiated from gossip alone. |
| Old bridge state, `telemetry-generation` | Switchshell-managed SSH keys, session files, known-host pins and telemetry lifetime | No translation to OS SSH trust. Retire only positively owned bridge artifacts after cutover. Preserve telemetry lifetime if enabled again; no default generation write. |

| Migration step | Required invariant |
|---|---|
| Lock state and validate owner, schema, node ID and existing pins | Reject foreign/corrupt authoritative state. No migration while another daemon owns the state. Preserve blocked entries. |
| Read v1 grants, seeds and names | Mark known devices **needs enrollment**; no automatic bilateral pairing, no user rights, no telemetry opt-in. Preserve key conflicts for explicit resolution. |
| Stage v2 and recovery metadata; sync, rename, sync parent; publish one new snapshot | Reuse [`Access` commit machinery](../../src/access.rs#L505). Failure before rename leaves old state; failure after rename reconciles against disk. No memory-only grant. |
| Restart or roll back | Idempotent version check. Never roll a migrated installation back to an ACL binary that can resurrect removed authority. Keep a compatible recovery build or refuse rollback and repair headlessly. |

### 3.2 One binding and one revocation path

| New contract | Implementation seam | Rule |
|---|---|---|
| `PairBinding { peer, pair_id, epoch, routes }` | `src/access.rs`, `src/names.rs`, `src/admin.rs` | Route by requested alias and effective host/port; scope account-specific endpoints explicitly. A label alone is not a hostname claim. Conflicting pins, alias retarget or changed peer ID → hard failure until explicit removal and new enrollment. |
| `ResolvedPeer { key, epoch, route }` | `plan::lookup_target_with`, [`Service::resolve`](../../src/remote_shell.rs#L808), `forward::client::resolve_target`, `bridge::proxy` | Resolve once, pass the pinned key through IPC and verify it against the daemon snapshot and `connection.remote_id()`. No later name re-read or discovery fallback. Bracketed/full keys require an active pair. |
| Local control v2 | [`local_control`](../../src/local_control.rs#L95), [`shell_cli::handshake` / `admin`](../../src/shell_cli.rs#L196), `Frame::Admin` / `AdminResult` | Keep same-user Unix socket / Windows named pipe, strict `Envelope`, field allowlists and build handshake. Add local lookup, enrollment, removal and health operations. Never accept `Admin` on a network stream. |
| Offline routing index | `default_state`, `--state`, `plan::Names::load_default` | `--state` does not move the per-user control socket. Publish a minimal, owner-protected route projection for offline classification; mark it invalid during a commit. An absent/stale index for an existing install is **unknown**, not evidence of an unenrolled host. It cannot authorize a connection. |
| Pair-only admission | `Access::bind_admission`, `PeerAllowList::closed`, [`Authority::authorize_connection`](../../src/authority.rs#L759) | Only active, nonblocked pairs on application ALPNs. Reject pending, stale epoch, self and wrong target. Preserve `AuthorizedConnection` watcher ownership. |

**`switchshell remove <device>` — local completion barrier**

1. Resolve an unambiguous pin or public ID. Serialize against enrollment, new opens and publication for that peer.
2. Commit blocked/removed pair and route invalidation; advance epoch/revocation counter. Reject new work immediately. Preserve [`State::revocation_count`](../../src/access.rs#L114) semantics across coalesced remove/re-pair notifications.
3. Revoke pending proofs and invocation leases. Close `Authority::Lifecycle` slots, [`driver.close_peer`](../../src/main.rs#L510), retained shell connections, outbound streams, bridge relays, forwarding listeners/muxes and staged transfers. Cancel/reap owned processes. Do not rely on the membership connection alone.
4. Report success after local teardown or a bounded, explicit cleanup failure. Remote removal notification is best effort; offline peer state cannot restore local access. A later ordinary system SSH invocation remains independent. Never edit either side's SSH files.

## 4. Enrollment

### 4.1 Management command cutover — W1, W4, W8

| Target command | Current starting point | New responsibility |
|---|---|---|
| `switchshell enroll aaron@example.com` | `main` has no enrollment branch | New `src/enroll.rs`: local orchestrator, existing SSH resolution, signed remote installer, device exchange, verification. |
| `switchshell pair` | No invitation service | New `src/pairing.rs`: daemon-owned, time-bounded invitation; emit one code on stdout, diagnostics on stderr. |
| `switchshell join <code>` | No join command for end users | Consume one invitation; also support `switchshell join --stdin` for provisioning without argv/history exposure. |
| `switchshell peers` | `Op::Peers` mixes grants, seeds, blocked and map records | Active device IDs, pins, pairing state and last observed path. Paginate bounded responses; current `MAX_LIST = 64`, `Frame` payload bound `MAX_DATA = 16 KiB`. |
| `switchshell status` | `Op::Status` returns counts, ACL revision, node and protocol version | Daemon readiness, local identity, client/daemon builds, active and pending counts, paths and health. |
| `switchshell remove desktop` | `Op::Drop` takes a key; `forget-name` releases only an alias | Resolve by pin or ID; execute §3.2. Retire `grant`, `revoke`, `drop` and first-use rebinding from CLI, admin parser/handler, help, scripts and tests together. |
| `switchshell doctor` | README checklist, not a CLI command | Local checks even if daemon is down; optional `switchshell doctor desktop` adds non-executing route and connectivity checks. |

`admin::handle` is synchronous and runs via [`blocking_work_sender`](../../src/remote_shell.rs#L934). Keep short durable mutations there. Run network exchanges on engine-owned tasks, not while holding `Access` locks or inside the blocking admin handler.

### 4.2 SSH bootstrap

```mermaid
sequenceDiagram
    participant C as Local CLI
    participant L as Local daemon
    participant S as System SSH / target account
    participant R as Remote endpoint
    C->>L: Check build, identity and existing pins
    C->>S: Original destination via discovered system ssh
    S-->>C: Authenticated account, OS, CPU, installed build
    C->>S: Stage verified target artifact if needed
    S->>R: Install or update per-user service and check readiness
    R-->>S: Device ID and signed enrollment response
    S-->>C: Return response on authenticated SSH channel
    C->>L: Prepare local pin and exchange reciprocal proof
    C->>S: Submit peer proof to remote same-user helper
    S->>R: Persist matching transaction
    L->>R: Verify pinned Iroh channel and transaction
    R-->>L: Confirm peer identity and protocol
    L-->>C: Verified pair or explicit incomplete state
```

| Stage | Implementation and failure behavior |
|---|---|
| Resolve | Use [`openssh::discover_for(Role::Ssh)`](../../src/sshshim/openssh.rs#L304), not PATH `ssh` or the native executor. Honor SSH aliases, `User`, port, jump/proxy, agent, prompts and ordinary host verification. Do not turn `ssh -G` output into proof of login. |
| Probe | Fixed platform-specific bootstrap command over the authenticated session; bounded structured reply. Detect OS, architecture, ABI, account, service manager and installed version. Unsupported target → report missing artifact/service before writing anything. |
| Stage | Select release by target, not origin CPU. Verify signed manifest and digest; use the authenticated channel to transfer a private staged artifact, including an offline local release source. Verify at destination before activation. No generated shell fragments from peer data, private key transfer or implicit elevation. |
| Start | Reuse W2 install transaction in endpoint-only mode: no remote PATH takeover unless separately requested. Existing healthy build → no reinstall; upgrade → preserve identity and verify restarted IPC. No CLI-created second permanent device identity. |
| Bind | Device proofs cover both stable IDs, fresh transaction nonce, endpoint scope, protocol version and authenticated SSH destination. Bind aliases only after confirmation. Same IDs → idempotent. Unexpected key → stop; explicit `remove` then fresh `enroll`, never auto-replace. |
| Verify | Check both pinned IDs over Iroh with a no-effect challenge. Report reachability separately from user authentication. No remote shell, forwarded socket or test file required for verification. Failure after staging reports transaction state; never imply a successful pair. |

### 4.3 Pairing without SSH

**Transport constraint:** the [workspace's Iroh driver](../../Cargo.toml) (`../switchshell-swactor/crates/iroh-driver/src/iroh_driver.rs:987–1000`) checks `peer_auth` **before** dispatching by ALPN. Registering a `pair` ALPN in `additional_alpns` alone cannot admit a new device.

| Decision | Proposed implementation |
|---|---|
| Rendezvous | Daemon creates a temporary, invitation-only Iroh endpoint while `pair` is outstanding. Separate ephemeral key; only the pairing protocol; no shell, bridge, admin, gossip or telemetry. Do not open the main allowlist. Close on consumption, timeout, cancellation or shutdown. |
| Code | Versioned encoding of invitation ID, pinned invitation endpoint, inviter device ID, relay/address hint, expiry and high-entropy one-use secret. Use a cryptographic RNG, at least 128 bits of secret entropy; not a short guessable PIN. Treat the whole code as sensitive. |
| Exchange | Pin invitation endpoint, prove possession over the encrypted exchange and verify both stable device signatures over a domain-separated transcript with fresh nonces and both IDs. No SSH credential exchange. Peer-supplied labels are suggestions, not permission to replace an alias. |
| Consumption | One serialized compare-and-consume operation binds invitation to one joiner and transaction. Persist consumed disposition before confirming. Bound outstanding invitations, input size, attempts and expiry. No plaintext code in state, logs, traces, diagnostics or errors. |
| Provisioning | `pair` returns after issuance; daemon retains the bounded invitation independently of the CLI. `join --stdin` reads once, no interactive confirmation required. Expired, reused, self, mismatched or competing join → no new pair. |
| Isolation | Joining A with B exchanges only A/B material. B's C records, DNS overlaps and label collisions cannot create A–C trust. A device without an authorized SSH key gets connectivity, not a login. |

### 4.4 Shared commit and recovery protocol

```mermaid
stateDiagram-v2
    [*] --> Unpaired
    Unpaired --> Prepared: authenticated participant proofs
    Prepared --> Confirming: durable peer and transaction match
    Prepared --> Unpaired: abort or expire
    Confirming --> Active: bilateral receipt and pinned channel verified
    Confirming --> Unpaired: cancel or expire
    Active --> Removed: remove and fence epoch
    Removed --> Prepared: explicit new enrollment only
```

- **Before active:** verify pending devices on the scoped enrollment channel, not by opening the main service allowlist. For SSH enrollment, exchange the temporary verification address over SSH. After activation, probe the durable endpoints before reporting success.
- **Two stores, no distributed atomic rename:** persist transaction ID and receipts on each side. Only the same identities may finish an interrupted confirmation. Lost final reply → inspect state, reconcile receipts, never accept the code a second time. Failed final connectivity check → report paired but unverified connectivity, not a fresh code or an automatic rollback of an unrelated install.
- **Recovery tests:** interrupt at each write, before/after code consumption, after one side commits, after service restart and during verification. No duplicate records, permission expansion or identity replacement.

## 5. Resolution and executor selection

### 5.1 One immutable resolution — W0, W3

| Current seam | Target change |
|---|---|
| [`preflight_targets_with`](../../src/sshshim/plan.rs#L604) and [`build_with`](../../src/sshshim/plan.rs#L554) each parse and resolve; `target_key` can reload `Names` | Build one `ResolvedInvocation { parsed, host, config_facts, binding, required, intent }`. Preflight, `--explain`, detach, proxy and execution consume it. Revalidate the pair epoch at open; never resolve a different peer after preflight. |
| [`config_path`](../../src/sshshim/config/mod.rs#L244) defaults to `~/.ssh/config`; `oracle::dump` passes `-G -F` even for the default path | Default search = CLI, user file, platform system file, defaults. Preserve first-obtained scalars and ordered additive lists. With implicit config use the real `ssh -G` **without** `-F`; pass explicit `-F FILE` or `-F none` with OpenSSH semantics. |
| [`parser::Values`](../../src/sshshim/config/parser.rs#L17), `Report`, [`EffectiveHost`](../../src/sshshim/types.rs#L101) | Carry resolved remote account, ordered `IdentityFile`/`-i`, `IdentitiesOnly`, `IdentityAgent`, `BatchMode`, public-key settings and explicit-vs-default provenance. Include transfer user, `-l`, `user@host`, port and role-specific overrides. Never infer remote account support from local `$USER`. |
| `Host`, `Include`, `Match`, canonicalization, tokens and `CacheKey` | Preserve quoting, negation, include ordering and relative paths. Oracle for unsupported resolution; if semantics still unknown, delegate intact. Avoid duplicate `Match exec` within planning. Prefer invocation-local resolution to a cache that only tracks the top-level file. |
| [`capability::scan_with`](../../src/sshshim/capability/mod.rs#L551) / `ScanContext` | Audit every accepted flag and keyword against actual execution. Explicit host-key policy currently adds non-native `E8` alongside `A8`; retain delegation when native device trust cannot satisfy it. Do not accept `-C`, environment, authentication or forwarding options as silent no-ops. |
| `A5`–`A7`, `A12`, `B11`, `E15` | Classify by effective account, implemented signing method and verified server policy. Agent **signing** can be native; `-A` agent **forwarding** delegates. Explicit password-only, keyboard-interactive, certificates or other unsupported auth → compatible system OpenSSH before native authentication. |
| Original argv | Preserve `Vec<OsString>` for delegation. Stop option parsing at the destination/`--`. Unknown flags, nonrepresentable path/command bytes and mixed requirements route the **whole invocation**, never partial native execution. |

### 5.2 Typed preflight and commit boundary

| Current ambiguity | Required change |
|---|---|
| [`feature_requirements`](../../src/sshshim/plan.rs#L355) returns zero for forwarding-only; plain shell can also skip the query | Require authenticated-session support for **every** native plan. Require operation-specific features for shell, forwarding and batches, including `-N`/`-W`. |
| [`peer_features`](../../src/sshshim/native.rs#L210) and [`Frame::FeatureQuery` handling](../../src/remote_shell.rs#L902) collapse failures into empty bits | Propagate `Supported`, `Unsupported(reason)`, `Denied`, `IdentityMismatch`, `Unavailable` and `Indeterminate` end to end. An empty reply, bad frame or timeout is not a signed incompatibility decision. |
| `BridgeStatus` and `classify_bridge_info` infer some reasons from text | Use typed versioned wire codes. Keep human detail separate. A dependency that is known to be absent differs from a connection lost while opening it. |
| `fallback` and [`exec::run_direct`](../../src/sshshim/exec.rs#L21) warn on unexpected direct routing | Keep key-shaped and strict/no-direct prohibitions. Put compatible preflight decisions in `--explain`/verbose diagnostics, not unsolicited success output. Do not silently turn an unknown trust state into direct SSH. |

**Target decision table, first matching row wins**

| Input or result | Decision | Example / guard |
|---|---|---|
| Local-only client query | System program, no peer | `ssh -V`, `ssh -G desktop`, `ssh -Q cipher` |
| Invalid invocation, recursive shim, conflicting binding, identity mismatch, explicit denial | Final error | No bridge/direct retry, including on a feature or bridge probe |
| Definitively unenrolled hostname | Direct | `ssh git@example.org` with no local binding; preserve normal OpenSSH trust and config |
| Explicit caller transport | Direct when allowed | `-J`, effective `ProxyCommand`, nondefault port, transfer `-S`; reject for raw device keys or prohibited direct transport |
| Enrolled, all options, account policy and peer features compatible | Native | `ssh desktop uptime`, `ssh -N -L 8080:localhost:8080 desktop`, eligible `scp` |
| Definitive pre-execution incompatibility and equivalent SSH service reachable through pair | Bridged | `sftp desktop`, `scp -O`, `ssh -A`, unsupported policy requiring system `sshd` |
| Definitive incompatibility, no equivalent bridge | Direct only when permitted | No raw key, no `SWITCHSHELL_SSH_STRICT=1` or `SWITCHSHELL_SSH_NO_DIRECT=1` for an enrolled destination. Otherwise fail with dependency/reason. |
| Enrolled daemon unavailable, ambiguous preflight, malformed response, timeout, partition, saturated endpoint | Stop with actionable error | Conservative MVP decision: availability failure is not incompatibility. Reconnect transport for subsequent requests, not this operation. |
| Executor committed, denial, nonzero result, lost `Ready` or lost acknowledgment | Return that executor's result or explicit unknown outcome | `255` from a remote command is still a result. Never enter another tier. |

- Local errors: preserve [`dispatch::finish`](../../src/sshshim/dispatch.rs#L48) hard failure `255` for SSH transport/setup. Preserve delegated process status and native remote command status. Map native SCP file errors to SCP-compatible nonzero status, not an unconditional SSH setup error.
- Before commit: only no-effect compatibility queries, key offers and policy checks. After denial or uncertain failure: terminal. Commit before first effect-capable native request or starting the delegated program; never use stderr text to decide whether to retry.
- `--explain`: emit inputs and planned tier without signing, opening a user session, binding, copying or changing trust. If eligibility depends on an encrypted key or later policy check, indicate that condition rather than asserting a successful authorization.

## 6. Native authentication and account policy

### 6.1 Ownership and protocol — W5

| Proposed type / module | Owner | Contents and lifetime |
|---|---|---|
| `IdentityPlan`, `Signer` · `src/sshshim/auth.rs` | Foreground client | Effective account, ordered public-key candidates, file/agent handle, prompt policy. Decrypt locally only when needed. Never serialize private keys, passphrases or agent handles to a daemon or peer. |
| `AuthOffer`, `AuthChallenge`, `AuthProof`, `AuthResult` · `src/protocol.rs` | Versioned wire | Bounded account, key algorithm/blob, nonce, invocation ID, request digest and signature. Validate lengths, state transitions, expiry and trailing bytes. No arbitrary signing API. |
| `AccountContext`, `SshPolicy` · new `src/ssh_auth.rs` and platform adapters | Receiving endpoint | Resolve actual OS principal, groups/token, shell, home and policy sources. Derive restrictions from SSH policy and matching authorized key; no independent permission file. |
| `InvocationLease` · `src/authority.rs` | Receiving endpoint, never client-constructed | Live pair ID/epoch, authenticated device, local target, account, key fingerprint, policy snapshot, operation set, bound transport and cancellation handle. Not a reusable bearer credential. |
| `StreamLease`, `SessionLease`, [`Admission`](../../src/session.rs#L13) | Service and process owner | Require verified invocation for native effects. Recheck peer/epoch and operation at dispatch and control; only backend observations drive process lifecycle. |

```mermaid
sequenceDiagram
    participant C as Shim / local signer
    participant D as Local daemon
    participant P as Paired endpoint
    participant A as OS account and SSH policy
    C->>D: Resolved peer, account, intent, public candidates
    D->>P: Pinned channel, feature and policy preflight
    P->>A: Resolve account and applicable policy, no user operation
    alt Unsupported semantics before execution
        P-->>C: Typed incompatibility through daemon
    else Supported public-key policy
        P-->>D: Fresh challenge bound to transport and request
        D-->>C: Challenge and agreed invocation context
        C->>C: Validate context, select key, sign locally
        C->>D: Public key and signature
        D->>P: Proof on bound channel
        P->>A: Verify key, restrictions and allowed operations
        alt Denied or stale
            P-->>C: Terminal rejection through daemon
        else Authorized
            P->>P: Mint invocation lease and fence legacy opens
            P-->>D: Authenticated invocation ready
            D->>P: Open authorized shell, forwards or copy
        end
    end
```

| Wire change | Implementation rule |
|---|---|
| Current bits | [`features.rs`](../../src/sshshim/features.rs) defines protocol `2`, bits 0–3. [`features_reply`](../../src/remote_shell.rs#L124) advertises `NATIVE_V2`, `SHELL_OPEN_V2`, `KEEPALIVE`, **not** `NATIVE_COPY`. `Frame::Describe` returns a name remotely and build version locally; it is not the old spec's combined capability struct. |
| Version boundary | Allocate a new authenticated native protocol and explicit features for user proof, authenticated forwarding, batch copy and metadata. Version the bridge and forward ALPNs too. Update `run_node` ALPN registration, codecs, [`validate_header`, `decode_control`, `frame_header`, `encode_control`](../../src/protocol.rs), `FeatureSet` and feature requirements together. Never reinterpret an old bit as user proof. |
| Signature | Use maintained SSH key, signature and agent libraries with interoperability vectors. Domain-separate the signed bytes; bind version, both device IDs, fresh nonce, server-side connection binding, invocation ID, account, chosen key, and canonical operation digest. Client validates the requested context before signing. Expire and consume each challenge once. No replayable early data for effects. |
| Multiple streams | Reuse an authenticated QUIC **connection**, not a user's authority. Shell, copy control and each auxiliary connection get invocation-specific association. For the separate forwarding ALPN, bind a one-use attach proof to the negotiated forward connection, peer, epoch and operation digest. Reject cross-invocation reuse. |
| Legacy compatibility | A peer positively known to lack authenticated native execution may use an equivalent real OpenSSH path. Old `Open`, `OpenTerminal`, `Exec`, `ShellOpen`, `ShellOpenV2`, `CopyPut/Get`, forward and synthetic bridge opens must never bypass W5. Refuse stale clients at IPC build handshake. |

### 6.2 Authentication and authorization matrix

| Input | Native contract | If not faithfully enforceable |
|---|---|---|
| Ed25519, RSA/SHA-2, ECDSA | Verify SSH public-key formats and algorithm/signature agreement. RSA SHA-256/512, not SHA-1 fallback. Test all supported key families with file and agent signers. | Unsupported algorithm or mandated mechanism → delegate before effect; invalid proof → deny. |
| `IdentityFile`, repeated `-i`, `IdentitiesOnly`, defaults and agent | Match OpenSSH candidate ordering and deduplication. Restrict agent candidates when `IdentitiesOnly=yes`; allow the agent to sign for a configured matching public key. Respect disabled agent and public-key settings. | Unknown identity provider, certificate policy or agent constraints → compatible OpenSSH. No automatic use of an unrelated key. |
| Encrypted keys and batch | Prompt on controlling terminal, never command stdin/stdout. `BatchMode=yes` and `scp -B` never prompt. Bound attempts; key offers and a final user-authentication denial are different protocol results. | Exhausted candidates, cancelled required prompt, no permitted signer or rejected proof → final failure, not password retry on another tier. |
| Requested account | Use remote OS account lookup. Default user install serves only its actual principal. System install uses an account-scoped worker or delegates. Verify effective UID/groups or Windows token **before** any user-owned operation. | No matching worker is an implementation limitation; a disabled account or policy rejection is denial. Never substitute daemon user, root or LocalSystem. |
| Existing SSH policy | Resolve effective authorized-key locations, ownership/mode rules, account status, key options, expiry and server restrictions. Re-read on new authentication. Authorize according to the matching key, not the union of keys. | `sshd -T -C` can inform effective config where available; it does **not** prove PAM/account acceptance. Unknown `Match`, external key command, MFA, CA, chroot, source restrictions or unreadable policy → system OpenSSH if equivalent. No trustworthy policy source → no native grant. |
| `restrict`, `no-pty`, `no-port-forwarding`, `permitopen`, `permitlisten` | Derive applicable booleans and destination predicates. Enforce PTY, listener and actual target checks server-side, including each SOCKS request. | A known forbidden request is denied, not classified as an unsupported option. |
| Forced command, `ForceCommand`, `internal-sftp`, key environment or constrained subsystems | Only native when the entire required behavior is implemented. Raw exec and direct file access cannot bypass a restricted shell/subsystem. | Route the whole operation to the real SSH service at policy preflight; no forced-command emulation by dropping options. |
| Policy changes | Key removal blocks subsequent authentication without re-pairing. Revalidate source identity/version between preflight and authorization. Device removal immediately cancels all affected work. | Stale proof, stale pair epoch or changed policy during open → reject; no cached user grant across sessions. |

**Implementation constraint:** `swactor_process::ProcessSpec` (`../switchshell-swactor/crates/process/src/types.rs:4–10`) carries command, args, environment, working directory and label, **not credentials**. Set the OS identity at the worker boundary. Setting `USER`, `HOME`, `cwd` or `--shell` is not impersonation. A per-user daemon must not claim it can reproduce inaccessible system policy.

## 7. Executor changes

### 7.1 OpenSSH bridge and direct path — W3

| Seam | Current | Target |
|---|---|---|
| [`bridge::from_environment`](../../src/sshshim/bridge/config.rs#L55) | `SWITCHSHELL_SSH_BRIDGE` opt-in, `$USER`/`$LOGNAME` account list, discovered `sshd` | Probe a fixed, OS-managed SSH service on the paired endpoint. No arbitrary client-selected host/port and no new public listener. Advertise only proven compatibility and availability. |
| [`bridge::peer`](../../src/sshshim/bridge/peer.rs#L319), `bridge::config`, `bridge::key` | `Capability::Shell`; session `authorized_keys`, generated host key and config, per-session `sshd -i` | Replace with pair-gated, bounded opaque relay to the actual system SSH service. Server owns host private keys, account authentication and SSH policy. Remove session-key files, generated configs and managed host pinning. |
| [`delegate::run_bridged`](../../src/sshshim/delegate.rs#L18), `rewrite_argv_with_identity` | Prepends proxy, managed `UserKnownHostsFile`, `-i`, `SWITCHSHELL_BRIDGE_KEY` | Inject only the quoted `ProxyCommand` selecting the pinned device through the sibling `switchshell proxy`. Keep original SSH hostname, account, host-key alias, known-host files, identities and options. No SSH host-key bootstrap via Iroh. |
| [`bridge::Sessions`, `Limits`](../../src/sshshim/bridge/mod.rs#L45) | 4 sessions/peer, 16 total, 10 s handshake, 300 s idle | Preserve bounded admission, backpressure, half-close, disconnect and removal cleanup. Busy or rejected bridge is not permission to retry direct. |
| [`openssh::find_client`, `bridge_support_on`](../../src/sshshim/openssh.rs#L373) | Override → PATH excluding self → platform defaults → bundle; current bridge floor 7.3, Windows disabled | Keep explicit `SWITCHSHELL_SSH_OPENSSH`, role discovery, recursion protection and version checks. Remove bundled clients/server/helpers. Requalify Windows for the new transport; don't simply flip `WINDOWS_BRIDGE_QUALIFIED`. |
| [`exec::run_direct`](../../src/sshshim/exec.rs#L21) | Real program with original argv and fallback warning | Exact system executable for the requested role. Preserve streams, environment, signal/status behavior. Missing/invalid dependency → name role, discovered path/version and remediation. |

**Bridge equivalence gate:** a loopback handoff changes the source address seen by `sshd`. Never assume it preserves `Match Address`, `from=`, host-based access or source-sensitive PAM. Require positive evidence that the service is the intended one and that this transport preserves applicable policy. Otherwise mark bridge incompatible before execution; use permitted direct OpenSSH or fail. No generic pre-authenticated TCP forward.

### 7.2 Shell, command and alternate interfaces — W6

| Entry | Existing seam | Required behavior |
|---|---|---|
| `ssh desktop` | `NativeSession::from_plan`, `requests_terminal`, `shell_spec`, `cli_terminal` | Account login shell, verified home and environment. Compare auto PTY, `-t`, `-tt`, `-T` and redirected streams to system SSH. No prompts or banners in pipes. |
| `ssh desktop uptime` | [`join_command`](../../src/sshshim/native.rs#L318), `shell_command_spec` | Join tokens with one ASCII space and no new quoting. Account shell interprets the string. Reject conflicting `RemoteCommand` semantics or delegate. No auto-PTY for an ordinary command. |
| `ssh -i ~/.ssh/work_key user@server` | `EffectiveHost` → `IdentityPlan` → `InvocationLease` | Verified `user` controls process, environment, home and file/network permissions. Do not use the member service's ambient environment. Apply `SendEnv`/`SetEnv` only under effective server acceptance. |
| `rsync -av project/ desktop:workspace/` | `ssh` selected by rsync; no native rsync protocol | Preserve remote server command and binary pipes. Use existing `W03` with both real rsync endpoints. Likewise verify Git protocol environment and exact stderr. |
| `switchshell connect`, `exec ... -- PROGRAM ARGS`, `cp`, `trace connect/exec` | [`main` client paths](../../src/main.rs#L1000), [`shell_cli::run`](../../src/shell_cli.rs#L346), `file_copy::Command` | If retained, use the same account selection, proof and leases. Keep `exec` literal argv distinct from SSH shell-string execution. No raw legacy open as an alternate authorization path. |
| `ssh -f ...` | [`detach::spawn_if_requested`, `report_ready`](../../src/sshshim/detach.rs) | Finish interactive authentication while prompts are possible, pin the same plan across the child handoff, report success only after required binds and applicable shell `Ready`. No tier reselection after detach. |
| Termination | [`remote_shell::Service::request`](../../src/remote_shell.rs#L570), [`contained`](../../src/remote_shell/contained.rs), [`SessionActor`](../../src/session.rs#L114) | Check `StreamLease::start/effect`, `SessionLease::effect/control` results, not `let _ = …`. Scope resize, signal and cancel to the owning lease. Drain binary stdout/stderr before status; preserve PTY semantics. Seal and reap the owned process tree on disconnect; siblings survive. |

### 7.3 Native forwarding — W6

[Local mux](../../src/sshshim/forward/mux.rs) · [client](../../src/sshshim/forward/client.rs#L808) · [relay](../../src/sshshim/forward/relay.rs) · [wire types](../../src/sshshim/forward/wire.rs#L110) · [peer service](../../src/sshshim/forward/service.rs#L156) · [limits](../../src/sshshim/forward/limits.rs#L14)

| Request | Actor performing the effect | Enforcement point |
|---|---|---|
| `ssh -L 8080:localhost:8080 desktop` | Client listens; peer dials | Authenticate before listeners become usable. Check `ForwardOpen` direction and `permitopen` at peer before dial. |
| `ssh -N -R 0:localhost:8080 desktop` | Peer listens; client dials | Authorize `permitlisten` and bind scope before bind. Return actual allocated port through `Control::Ready`; validate each `Accept` against the lease. |
| `ssh -N -D 1080 desktop` | Client parses SOCKS5; peer dials each target | Check each [`StreamOpen.dial`](../../src/sshshim/forward/wire.rs#L257), not just the SOCKS listener. A failed destination resets only its stream. |
| `ssh -W db:5432 desktop` | Peer dials; client supplies stdio | Authenticate without a shell and preserve byte-exact half-close. No diagnostic text on stdout. |
| Unix sockets, config rules, multiple forwards | OS worker on the side resolving the path or binding | Enforce account filesystem permissions, family, bind rules and `ClearAllForwardings`. Delegate unsupported socket semantics before opening any rule. |
| Mixed shell + forwarding | `native::drive`, `forward::attach`, `run_attached` | Move authorization ahead of today's attach-before-shell sequence. One invocation, one policy. Honor `ExitOnForwardFailure`; unwind listeners on failed setup, shell exit, revocation, cancellation or transport loss. |

- Replace `Capability::Shell` in `serve_connection`, `begin_session`, `begin_stream`, `open`, `serve_data` with pair admission plus bound user lease. `-N` and `-W` must not depend on a shell open.
- Current local rendezvous is Unix-only. Reuse `local_control`'s protected Windows named-pipe pattern for the mux. Until parity is proven, delegate unsupported platform combinations at planning time, not after selecting native.
- Preserve per-session boundaries: 64 forward specs, 64 remote listeners, 256 streams, 10 s dial, 300 s idle. Exercise below/at/above limits and teardown under backpressure.

### 7.4 Native SCP — W7

**Do not change `BUILD_PHASE` to `Four`.** [`D1`–`D8`](../../src/sshshim/capability/mod.rs#L287) group SCP, SFTP and optional flags; [`scan_scp`](../../src/sshshim/capability/mod.rs#L1142) currently groups `-r`, `-p`, `-l` and `-C`. A global phase change would claim unsupported implementations.

| Step | Code change | Acceptance |
|---|---|---|
| Parse | Extend [`TransferInvocation` / `TransferOperand`](../../src/sshshim/types.rs#L163) and [`argv::transfer_operand`](../../src/sshshim/argv.rs#L549). Preserve raw local paths, direction, all remote users/hosts and option semantics. | Disambiguate local `./a:b`, Windows drives, bracketed IPv6, `@` in paths, spaces, Unicode, trailing separators and multiple remote operands. Never convert lossy text into a native filesystem path. |
| Classify | New `src/sshshim/scp.rs`: `CopyPlan { direction, sources, destination, recursive, preserve, binding }`. Split capability rows by implemented behavior. Retire `copy_without_sshd`/D8 as a selection rule. | Native regular upload/download, multiple sources on one side with one peer/account, explicit directories, `-r`, `-p` and combinations. No dependency on an SSH server. |
| Delegate | Keep D4–D6 non-native permanently. Explicitly classify `-O`, remote-to-remote, globs/expansion, alternative server/program, bandwidth/compression options without parity and unsupported link/path semantics. | Whole invocation to system `scp`/`sftp`. Local-to-local and caller transports retain ordinary system behavior. No fallback after partial transfer. |
| Dispatch | Branch by `Role` before [`native::drive`](../../src/sshshim/native.rs#L245) starts a shell. Add authenticated batch features to planner, `features_reply` and installer `Qualification`. Factor `Command::run` into shared transfer operations. | `scp` never becomes a shell login. Optional `switchshell cp` reuses the engine, not the inverse. |
| Batch wire | New bounded `CopyBegin`, directory enter/leave, per-file metadata and final result records. One control stream per invocation, one independently finished stream per file, associated with the invocation and sequence ID. | Stream a bounded traversal, not all file contents or an unbounded manifest. Preserve source order, empty directories, basename and multi-source destination rules. Validate relative components at receiver. |
| Filesystem | [`files::remote_path`, `open_source`, `Destination`](../../src/file_copy/files.rs#L78) use verified account context. Check link/reparse and overwrite semantics, existing-directory requirements, write permissions, ACLs and umask before publication. | No write as daemon principal. Preserve mode and access/modification times for `-p`; apply directory metadata after children. Do not replace protected files merely because the parent is writable. Delegate when semantics cannot match. |
| Completion | Extend [`file_copy::receive`, `complete_payload`](../../src/file_copy.rs#L266) and [`state::State::step`](../../src/file_copy/state.rs#L43). Validate the lease at publication. | Individual file publication, **not** a whole-tree transaction. Report per-path failures on stderr, aggregate unsuccessful status and distinguish unknown publication. No automatic replay. |

```mermaid
flowchart LR
    A["Authorized file and destination"] --> B["Stage in destination directory"]
    B --> C["Exact bytes + CopyDone"]
    C --> D["Clean QUIC FIN"]
    D --> E["Apply metadata and fence epoch"]
    E --> F["BeginPublish / rename"]
    F --> G["Published"]
    G --> H["Acknowledged"]
    C -->|short or extra data| X["Discard staging file"]
    D -->|reset| X
    E -->|denied| X
    F -->|result uncertain| U["Unknown: no retry"]
    G -->|ack lost| U
```

- Retain `copy_exact` backpressure, 128 KiB buffer ceiling, eight copy slots, 30 s progress watchdog and no frame read-ahead over raw data. QUIC requires marker **and** FIN; local IPC uses its validated marker. No claim of a content hash, power-loss durability or resume.
- Resolve incompatible semantics before starting effects when knowable. Late tree changes, unsupported entries discovered after commit, full disk, revoked lease or changed destination → explicit transfer failure, not a second `scp` invocation. Already acknowledged files stay published.

## 8. Connectivity and diagnostics

### 8.1 Headless composition — W2, W8

| Existing startup dependency | Default behavior to implement | Explicit opt-in only |
|---|---|---|
| `run_node` → `DashboardHandle`, `observability_view::registration`, `http_server_with_plugins`, `wait_until_ready` | Readiness = identity/state loaded, endpoint accepting, local control bound, required services started. No HTTP socket, browser auth setup or dashboard readiness dependency. | Construct dashboard, pages and HTTP shutdown branch only when requested. Port `0` is **not** disabled. |
| `NodeTelemetry::new`, `install_stats_hook`, `spawn`, `TELEMETRY_ALPN`, `retain_telemetry_connections` | Do not construct collectors, telemetry workers, retention or generation state. Separate on-demand transport observation from fleet telemetry. | Separate explicit authorization, never implicit with a pair. No manual shell/copy grant API. |
| [`Lifecycle::emit_telemetry`, `schedule_echo`](../../src/lifecycle.rs#L77), `drive_peers` | Do not arm the 1 s telemetry or 100 ms echo timers or require their wake channel. Keep genuine connectivity/rejoin work. | Schedule only enabled effects; gate auxiliary `Echo`, `Sample` and related measurement paths as well as the telemetry ALPN. |
| [`cluster::install`](../../src/cluster.rs#L61), `peer_store::spawn_persistence` | Decouple required peer transport from optional fleet-wide gossip, persistence and periodic observation. Never let a disabled feature strand an ingress queue or block shutdown. | Keep optional fleet data separate from pairing, authorization and CLI routing. |

### 8.2 Connection behavior

| Mechanism | Required change | Evidence |
|---|---|---|
| `RelayMode::Default` / `Custom`, `--relay URL` | Retain public discovery vs isolated custom relay behavior. Use the same pinned endpoint address resolver for shell, forward, bridge, verification and copy. Prefer working direct paths; allow relay when necessary. | N01–N19; actual selected path, not relay configuration. Include NAT, double NAT, carrier NAT, restrictive UDP and overlapping private addresses. |
| [`dial_address`, `filter_family`, `ShellDial`](../../src/remote_shell.rs#L770) | Bound total setup across lookup, feature query, connection attempts, authentication exchange and bridge negotiation. Apply `ConnectTimeout`, `ConnectionAttempts`, `-4`/`-6` without multiplying independent stage timeouts. Separate user prompt time from transport deadlines. | Cold and warm IPv4/IPv6, no route, mixed-stack, never silently switch a required family. N10–N14, N20, N23. |
| [`NodeIn::Peers`, `Effect::Join`](../../src/lifecycle.rs#L138) | Key retry intent by peer and epoch, not an index into a changing list. Recheck admission, bound retries/backoff and discard stale observations. Preserve identity on network change. | N21–N24, R01–R15: network change, mapping expiry, restart, sleep, relay loss, partition, concurrent failures. |
| [`Connections`](../../src/remote_shell/transport.rs), `Keepalive`, driver observer | Invalidate dead generations and pending opens. Reconnect for future work. Keep live sessions only if their underlying transport survives. | No duplicate command, file publication, listener or stale path after reconnect. No transparent session reattachment. |

### 8.3 Operator surfaces

| Command | Required output / check | Source |
|---|---|---|
| `switchshell --version`, `switchshell status` | Client and daemon builds, control compatibility, service scope/readiness, device ID, relay mode, active-pair count | `build_info::VERSION`, `Frame::Describe` / `Version`, admin snapshot. Report mismatched builds even when normal client handshake refuses work. |
| `switchshell peers` | Name, pinned ID, enrollment state, reachability, path freshness; no grant inventory | v2 pair snapshot + live connection observations, not a dump of the distributed map |
| `ssh --explain desktop uptime`, `scp --explain report.pdf desktop:Documents/` | Effective host/account/port, pin, required features, tier, compatibility reason and restrictions on direct fallback | [`plan::explain_lines`](../../src/sshshim/plan.rs#L860) → `explain::emit`; no user operation |
| `switchshell doctor [destination]` | Resolved role links/PATH, recursion, system binaries and versions, package signature, state ownership, service manager, IPC/build mismatch, missing app dependency, optional route probe and last failure class | New `src/doctor.rs`; local checks first. Use [`transport_observer().snapshot()`](../../src/observability.rs#L246) and [`wire_snapshot`](../../src/observability.rs#L618) path selection without starting telemetry. |
| Normal `ssh`, `scp`, `sftp` | No Switchshell success banner, fallback warning or background service output. Preserve requested OpenSSH diagnostics, remote stderr, requested allocation reports and exit status. | `dispatch::finish`, `exec`, `sshshim::log`, forwarded streams |

**Two axes:** `tier = native / bridged / direct` describes the executor. `path = direct / relay / unknown / not-applicable` describes an observed Iroh connection. Report peer, service ALPN, connection generation and path epoch; do not infer shell path from a separate membership connection. Redact codes, key material, signatures, agent traffic, command contents and environment values.

## 9. Installation and upgrades

### 9.1 Existing build and install commands

```sh
# Linux x86-64, native SHA-256 checkout, Git 2.49+; use a disposable install account.
bash tools/setup-swactor.sh
cargo build --locked
cargo run -- --version
cargo switchshell-dist
cargo xtask switchshell-bundle --target x86_64-unknown-linux-gnu \
  --binary target/switchshell-dist/switchshell --out target/switchshell-bundle

# Choose one mode, not all three.
target/switchshell-bundle/bin/switchshell install --user
sudo target/switchshell-bundle/bin/switchshell install --system
target/switchshell-bundle/bin/switchshell install --portable --prefix "$PWD/target/switchshell-bundle"
```

| Current surface | Change / ownership |
|---|---|
| [Cargo aliases](../../.cargo/config.toml), [`xtask/src/lib.rs`](../../xtask/src/lib.rs#L264) | `cargo switchshell-dist` uses the custom profile; bundle without `--binary` builds `--release`. Package and qualify the exact same binary. Bind target triple, ABI, revision, component digests and minimum upgrade version into a signed release manifest. |
| `switchshell-bundle --with-openssh`, `SWITCHSHELL_BUNDLE_OPENSSH`, `SSHD_CONFIG_TEMPLATE`, `KNOWN_HOSTS_MANAGED` | Remove the option, staging/discovery branches, generated SSH assets and corresponding positive fallback assertions. Verify no OpenSSH executables/helpers are shipped. Preserve product and dependency licensing. |
| [`InstallMode::{User,System,Portable}`](../../src/sshshim/install.rs#L31), `parse_args`, `install_into`, `copy_bundle`, `create_links`, `uninstall_at` | `switchshell install` defaults to `--user` instead of requiring a mode. Register the appropriate service and reversible role integration. Manifest owned paths, link targets, service registration and any PATH entry. Never replace a foreign executable or rewrite SSH config. |
| User | Dedicated user shim directory before system roles; use supported user PATH registration or explicit shell activation instructions where PATH cannot be updated safely. Detect shadowing with `doctor`. Do not edit arbitrary profiles. |
| System | System installation is binary/service scope, not permission to run remote work as root. Separate protected management from per-account workers. Preserve default user IPC ownership; refuse scope conflicts. |
| Portable | Run extracted `bin/{switchshell,ssh,scp,sftp}` with managed foreground/session lifetime; no permanent PATH, service or system-file edits. Keep private state outside replaceable binaries. |
| `switchshell uninstall --user`, `--system`, `--portable --prefix DIR` | Stop only owned services, release sockets, remove verified owned artifacts and restore prior resolution. Preserve unrelated files, operator modifications and SSH state. Report retained private state; explicit identity purge must be separate from upgrade and unpairing. |

### 9.2 Platform deliverables — W2, W9

| Target | Current implementation | Package / service work | Native qualification |
|---|---|---|---|
| Linux x86-64, ARM64 | [`linux_service.rs`](../../src/linux_service.rs#L32), [systemd unit](../../packaging/linux/switchshell-remote-access.service) run as root with `--host-admin`; uninstall removes state | Signed distro packages and standalone archive; systemd user service by default, explicit system unit; verify user manager availability and persistence on logout. | PTY, UID/groups, namespaces, `/usr/bin/bwrap` dependency where required, socket ownership, upgrade on both CPUs. Never bypass containment on launch failure. |
| macOS x86-64, ARM64 | `default_state` uses `Library/Application Support`; no macOS installer/service module in this tree | New `packaging/macos/`, LaunchAgent / optional LaunchDaemon, Homebrew distribution, signed and notarized releases | Native PTY, process-group teardown, Keychain/agent constraints, protected files, launchd environment and both CPU builds. |
| Windows x86-64, ARM64 | [`windows_service.rs`](../../src/windows_service.rs), [Windows ZIP](../../packaging/windows/package.sh) targets `x86_64-pc-windows-gnu` and privileged setup | Per-user supervised logon task, optional SCM service with user workers; signed installers, WinGet and portable archive. Role integration must survive upgrades with files in use. | Real Windows ConPTY and Jobs, SID/ACL and named-pipe isolation, Windows SSH agent, path/metadata compatibility and bridge qualification. Wine is additional evidence only. |

### 9.3 Activation transaction

| Checkpoint | Durable action | On interruption / refusal |
|---|---|---|
| Prepare | Exclusive installer lock, ownership/collision check, target/version/signature verification, free-space and service-manager check | No active files changed. Invalid signature, wrong CPU or forbidden downgrade → stop. |
| Stage | Write complete versioned tree beside active tree; verify hashes and role links. Keep private data independent. Record old/new version, service and link ownership. | Discard incomplete owned stage; old service remains usable. |
| Activate | Stop/drain old owned daemon, migrate compatible state, atomically select staged version and update owned service/links. Windows uses a replaceable launcher or deferred file cleanup. | Journal identifies the last complete version and compatible schema. Never mix binary generations or regenerate identity. |
| Health | Start service; check IPC `Version`, local identity, expected registrations, existing pins and background defaults | Restore a compatible version or enter explicit repair state. No rollback to a legacy privilege model. |
| Commit | Mark healthy, remove superseded owned staging files, preserve recovery metadata | Re-running installer is idempotent. Inject interruption at every checkpoint on every supported platform. |

## 10. Verification and release gates

### 10.1 Commands already present in this repository

Run from the repository root against disposable state. These are **implementation gates**, not results from this planning review. Update the affected assertions and fixtures before using them as evidence for the new contract.

| Scope | Command | Required observation |
|---|---|---|
| Resolver and policy rows | `cargo test --locked -p switchshell --bin switchshell sshshim::` | Exact effective values, required features, candidate ordering, terminal errors and delegated argv |
| Real process dispatch | `cargo test --locked -p switchshell --test ssh_shim_dispatch --test ssh_shim_versions --test ssh_shim_detach` | One executor, no credential injection or unexpected output, version/strict/recursion behavior, detach readiness |
| Pair lifecycle | `cargo test --locked -p switchshell --test peering_watcher --test peering_trace --test peering_conformance --test peering_record_map` | Remove/re-pair fencing, no transitive admission, trace/model agreement; prepare Lean dependencies first |
| Process and file paths | `cargo test --locked -p switchshell --test session_containment` | Real production QUIC, process cleanup, stalled sibling, launcher failure, copy safety |
| Copy reducer | `cargo test --locked -p switchshell --bin switchshell file_copy::` | Exact length, marker/FIN, interrupted publish, metadata and batch error semantics |
| Component fault cases | `cargo test --locked -p switchshell --bin switchshell fuzz_ir -- --nocapture` | Stateful IPC, frame, name, access, lifecycle, session, copy and mutation histories |
| Multi-peer behavior | `cargo test --locked -p switchshell --test fleet production_fleet_and_seeded_chaos -- --nocapture` | Real service restart, contention, cancellation, alias conflict and isolation |
| Bridge / installation | `cargo test --locked -p switchshell --test ssh_shim_bridge_limits --test ssh_shim_bundle --test ssh_shim_install` | Resource refusal, system-only artifacts, role resolution, upgrade and uninstall ownership |
| Formal histories | `cargo xtask check-switchshell-session` | [`SessionAuthority.lean`](../../verification/SessionAuthority.lean) and [`FileCopy.lean`](../../verification/FileCopy.lean), shared session/copy histories |
| Peering oracle and bounded core | `bash verification/peering/check.sh` then `bash verification/peering/core-equivalence.sh` | Generated trace/schema/labels match; finite transition table matches, injected mismatch rejected. These scripts regenerate artifacts; use a disposable checkout. |

```sh
# Linux x86-64 release lab: fresh output directory, trusted pre-shim executable.
python3 verification/ssh/qualify.py \
  --prior /path/to/pre-shim/switchshell --out target/ssh-live
```

[Runner](../../verification/ssh/qualify.py#L247) → `target/ssh-live/ledger.json` and job logs. Exit `0` = applicable rows passed; `1` = failure/blocked/unverified; `2` = job error or missing evidence. Requires Docker, Python 3.11+, nested namespaces and network impairment support. The existing runner's `build_bundle` **currently passes `--with-openssh`**; change it with W2, not after removing the flag.

### 10.2 Existing evidence that must change

| Area | Current fixture / row | Replacement or extension |
|---|---|---|
| Routing | [`routing.py`](../../verification/ssh/routing.py), P03, P08, P11–P13, P16–P22, [`ssh_shim_dispatch`](../../tests/ssh_shim_dispatch.rs) | Verify actual signer/account, split SCP from SFTP, replace unconditional warning expectations, distinguish unsupported/denied/unknown. Count created processes and remote effects, not just planned tiers. |
| Config | [`configuration.py`](../../verification/ssh/configuration.py), C01–C19 | Differential against real system `ssh -G`: user/system precedence, includes changed without parent mtime change, `-F none`, `Match`, duplicate identities, alias/host conflict, explicit known-host policy. |
| Trust | [`enrollment.py`](../../verification/ssh/enrollment.py), [`lab.py`](../../verification/ssh/lab.py), A01–A20 | Replace manual grants, managed-key assumptions and temporary bridge credentials. Exercise real SSH bootstrap, pair/join, normal OS host verification, key rotation without pairing, device rotation requiring enrollment, simultaneous removal and held sessions. |
| Sessions and forwarding | S01–S24, F01–F28, L01–L12, B01–B09 boundary triplets, [`ssh_shim_bridge_limits`](../../tests/ssh_shim_bridge_limits.rs) | Valid and restricted keys on the same peer; `-N`, `-W`, SOCKS target rejection, multiple rules, PTY denial, forced command, cancellation, no process or listener after unpair. |
| Transfers and apps | [`T.py`](../../verification/ssh/T.py), T01–T23, W01–W14 | Run eligible cases without `sshd`; compare paths, bytes, modes, times, stderr/status to stock `scp`. Add multi-source, invalid batch member, nested empty tree and lost-ack cases. Prove SFTP/legacy SCP still delegate. |
| Deployment | [`D.py`](../../verification/ssh/D.py), [`versioncase.py`](../../verification/ssh/versioncase.py), D08–D20, [`ssh_shim_versions`](../../tests/ssh_shim_versions.rs) | Replace D09–D11 bundle-success requirements with no bundled programs, missing system program and no credential-template checks. Keep mixed-version denial, invalid override, recovery, identity and ownership cases. |
| Legacy fixtures | [`tools/e2e-fuzz/src/fleet.rs`](../../tools/e2e-fuzz/src/fleet.rs), [`windows.rs`](../../tools/e2e-fuzz/src/windows.rs), [`powershell.sh`](../../tools/e2e-fuzz/src/powershell.sh), [`crates/ssh-shim-support`](../../crates/ssh-shim-support/src/lib.rs) | Replace ACL seeding and dashboard readiness assumptions. Keep shared-source shim tests compiling with new types. Update `src/fuzz_ir/{access,admin,dispatch,frames,ipc,lifecycle,copy}.rs` alongside wire/state changes. |
| Model | [`authority_trace.rs`](../../src/authority_trace.rs), [`peering-support`](../../crates/peering-support/src/support.rs#L104), [`peering-core`](../../crates/peering-core/src/lib.rs), [`verification/peering`](../../verification/peering) | Replace cap masks where modeled with pair epoch, invocation authorization and operation gates. Update `Acl`, `Admission`, `Authority`, `Revocation`, `Abstract`, `Replay`, `Schema`, cases and generated `src/peering_schema.rs` together. Keep OS policy, crypto and scheduling explicitly outside bounded proofs. |

### 10.3 New end-to-end acceptance cases

| ID | Setup / action | Pass condition |
|---|---|---|
| NEW-01 | Existing `ssh aaron@example.com` → `switchshell enroll aaron@example.com` twice → restart → same SSH command | Existing credentials/config work, stable IDs, one pair, correct account. Compare SSH files with stock OpenSSH behavior, including its own host verification. |
| NEW-02 | Two concurrent `join` calls with one code; expired code; daemon restart; A–B and B–C | At most one winning joiner, no expired/replayed use, no A–C access. Pairing alone cannot run `id`. |
| NEW-03 | Encrypted Ed25519, RSA/SHA-2 and ECDSA files, agent-only, wrong `-i`, `IdentitiesOnly=yes`, batch without prompt | Correct key accepted; wrong key denied with zero alternate executor starts. No key, code or passphrase in state or logs. |
| NEW-04 | Remove SSH key while paired; change device key while alias pinned; `switchshell remove desktop` during active shell, forward, bridge and SCP | Next key auth fails independently; changed device never silently rebound; all associated Switchshell resources close. Existing ordinary OpenSSH access remains governed by OpenSSH. |
| NEW-05 | `ssh desktop 'exit 37'`, binary pipes, resize, Ctrl-C, `-L/-R/-D/-W`, simultaneous `-N`, restricted accounts and forced command | Correct exit/bytes, no daemon output, forbidden effects absent, one failing stream does not kill siblings. |
| NEW-06 | `scp report.pdf desktop:Documents/`, `scp a b desktop:Documents/`, `scp -rp project/ desktop:workspace/`, reverse download, `sftp desktop`, `rsync -av project/ desktop:workspace/` | Assert actual executor and resulting tree/status. Disconnect before rename and after publication; distinguish clean failure from unknown result. |
| NEW-07 | Interrupt each install checkpoint, restart after reboot/logoff, uninstall with foreign files and changed links | Signed correct build active or safe repair; unchanged device identity and pins; previous command resolution restored without deleting unrelated data. |
| NEW-08 | Default idle daemon; connect over direct and relay paths; partition during command and transfer | No HTTP listener, fleet collector or periodic echo/telemetry work. Correct observed path and bounded failure; no duplicate effect. |

### 10.4 Release evidence

| Evidence | Required artifact / decision |
|---|---|
| Native, bridge, direct | For each applicable operation: planned tier and reason, actual process/ALPN, account, observed path, exit/status, byte or filesystem comparison, teardown and invocation count. Redacted fixtures only. |
| Network | Existing N01–N24 and R01–R15 plus physical and external evidence. [`network.py::LIMITS`](../../verification/ssh/network.py#L6) explicitly distinguishes simulated LAN, carrier NAT, mobile, public/custom relay and suspend/resume limitations. A working relay is not proof of direct UDP. |
| Platform | Separate signed artifact and runtime evidence per OS × CPU in §9.2. [`distribution.py`](../../verification/ssh/distribution.py) currently marks D20 blocked in Linux Docker. Cross-compile or Wine success does not close that row. |
| Performance | Existing M01–M12 observations: compare stock, native and bridged paths on like-for-like payloads. Add native relay and SCP batch observations, connection setup, first byte, throughput, memory and idle cost. Record measurements, not projected speedups. |
| Cutover | Versioned state, protocol, CLI, installers, assertions, live fixtures and specs move together. No legacy effect path, bundled OpenSSH, implied user grant, hidden service dependency or unverified platform claim. |
