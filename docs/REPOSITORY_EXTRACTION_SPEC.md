# Switchshell — Repository Extraction Work Specification

**Status:** Draft  
**Source:** `~/data/swactor`  
**Destination:** `~/data/switchshell`  
**Scope:** Repository separation, dependency disentanglement and rebranding.

## 1. Objective

Extract Switchboard from the Swactor monorepo into an independently maintained application named **Switchshell**.

Switchshell will continue consuming Swactor libraries but will own its application code, development environment, build system, documentation and release infrastructure.

The extraction should preserve existing application behavior. Product development and comprehensive qualification are separate subsequent projects.

## 2. Architectural requirements

- Switchshell is an independent Git repository and Cargo workspace.
- Dependency direction is exclusively Switchshell → Swactor.
- Swactor must build independently of Switchshell.
- Switchshell must not require Swactor workspace membership.
- Shared libraries remain authoritative in Swactor.
- No duplicated implementations of shared libraries.
- No dependency on unrelated Swactor applications.
- Machine is excluded from the migration and disabled in Swactor.
- Preserve existing licensing and relevant source history.

## 3. Repository ownership

### 3.1 Move to Switchshell

| Source | Destination |
|---|---|
| `apps/switchboard/src/` | `src/` |
| `apps/switchboard/tests/` | `tests/` |
| `apps/switchboard/examples/` | `examples/` |
| `apps/switchboard/verification/` | `verification/` |
| `apps/switchboard/fuzz/` | `fuzz/` |
| `apps/switchboard/peering-support/` | `crates/peering-support/` |
| `apps/switchboard/ssh-shim-support/` | `crates/ssh-shim-support/` |
| `crates/peering-core/` | `crates/peering-core/` |
| `tools/switchboard-e2e-fuzz/` | `tools/e2e-fuzz/` |
| Switchboard-specific trace tooling | `tools/` |
| Switchboard platform assets | `packaging/` |
| Switchboard-specific xtask commands | `xtask/` |
| Switchboard documentation and design notes | `docs/` |
| Switchboard-specific workflows | `.forgejo/workflows/` |

Exclude Machine-specific components from these transfers.

### 3.2 Remain in Swactor

| Library | Responsibility |
|---|---|
| `swactor` | Actor runtime |
| `swactor-engine` | Execution engine |
| `swactor-transport` | Transport abstractions |
| `swactor-process` | Process supervision |
| `distribution` | Distributed actor infrastructure |
| `iroh-driver` | Network transport |
| `telemetry` | Reusable telemetry infrastructure |
| `dashboard` | Reusable dashboard infrastructure |

All unrelated applications, including Myelin and the separate Android file-transfer application, remain untouched.

## 4. Target repository layout

```text
switchshell/
├── .cargo/
├── .config/
├── .forgejo/
├── crates/
│   ├── peering-core/
│   ├── peering-support/
│   └── ssh-shim-support/
├── docs/
├── examples/
├── fuzz/
├── packaging/
│   ├── linux/
│   ├── windows/
│   └── wine/
├── src/
├── tests/
├── tools/
│   └── e2e-fuzz/
├── verification/
├── xtask/
├── build.rs
├── Cargo.toml
├── Cargo.lock
├── LICENSE
├── README.md
└── rust-toolchain.toml
```

Preserve the existing internal source organization wherever practical. Avoid unrelated refactoring.

## 5. Work breakdown

### W1 — Establish extraction boundary

- [ ] Select the authoritative source revision.
- [ ] Inventory tracked Switchboard files.
- [ ] Identify external build-time file dependencies.
- [ ] Identify shared versus application-specific tooling.
- [ ] Identify references from the remaining Swactor workspace.
- [ ] Establish an explicit extraction manifest.
- [ ] Exclude generated artifacts, local configuration, identities and runtime state.

### W2 — Park Machine

Machine is out of scope. Do not spend time making it independently functional.

- [ ] Preserve Machine source and associated integration code in Swactor.
- [ ] Remove Machine from active workspace membership.
- [ ] Remove Machine from Switchshell feature declarations and dependencies.
- [ ] Remove Machine-specific module registration and startup integration.
- [ ] Exclude Machine protocol handlers, CLI commands and dashboard resources.
- [ ] Disable Machine-specific CI, lint and test-runner integration.
- [ ] Preserve its historical documentation and qualification material separately.

No Machine replacement application. No new abstraction layer for accommodating Machine.

Previously persisted Machine capability values must not prevent existing Switchshell identities and ACLs from loading or grant any active authority.

### W3 — Establish Swactor dependency consumption

- [ ] Replace monorepo-relative dependency paths.
- [ ] Establish a single pinned Swactor source revision.
- [ ] Preserve required Cargo features and dependency versions.
- [ ] Ensure consistent Swactor dependency resolution across application, tooling and fuzz workspaces.
- [ ] Support local Swactor development through an explicit dependency override.
- [ ] Resolve Cargo compatibility with Swactor's SHA-256 Git repository format.
- [ ] Generate an independent lockfile.

The normal build must not depend on the user's particular filesystem layout.

We do not need to publish the Swactor crates to a public registry as part of this migration.

### W4 — Create independent repository

- [ ] Create `~/data/switchshell`.
- [ ] Extract relevant source history without importing unrelated application history where practical.
- [ ] Establish the new Cargo workspace.
- [ ] Move application source and supporting packages.
- [ ] Transfer relevant platform assets.
- [ ] Establish independent Git ignore rules.
- [ ] Preserve licensing and attribution.
- [ ] Remove assumptions about the Swactor repository root.

### W5 — Rebrand

| Existing | Replacement |
|---|---|
| Switchboard | Switchshell |
| `switchboard` | `switchshell` |
| `switchboard-dist` | `switchshell-dist` |
| `switchboard-*` packages | `switchshell-*` |
| `SWITCHBOARD_*` environment variables | `SWITCHSHELL_*` |
| Switchboard Remote Access | Switchshell Remote Access |
| `ssh`, `scp`, `sftp` | Unchanged |

Apply the rename throughout:

- [ ] Cargo packages and Rust imports.
- [ ] Executables and internal invocation paths.
- [ ] CLI help and diagnostics.
- [ ] Environment variables.
- [ ] Installation and state directory conventions.
- [ ] Service definitions.
- [ ] Dashboard branding.
- [ ] Packaging metadata.
- [ ] Development commands.
- [ ] Documentation and examples.

**Do not blindly rename protocol identifiers, serialized fields or persistent data formats.** Those are compatibility contracts rather than branding. Preserve them through extraction unless a deliberate migration is necessary.

Do not modify existing live installations as part of this work.

### W6 — Extract build infrastructure

- [ ] Independent Cargo configuration.
- [ ] Independent Rust toolchain configuration.
- [ ] Distribution optimization profile.
- [ ] Build provenance derived from the Switchshell repository.
- [ ] Embedded trace-report assets.
- [ ] Application-specific xtask commands.
- [ ] Platform packaging scripts.
- [ ] Service installation assets.
- [ ] Independent dependency and build metadata.

The resulting repository should support familiar commands:

```sh
cargo build --locked
cargo run -- --version
cargo switchshell-dist
```

No Swactor application builds should be required.

### W7 — Preserve development and verification assets

Transfer existing material rather than redesigning it.

- [ ] Unit and integration tests.
- [ ] Fuzz targets and committed regression corpora.
- [ ] Formal verification models.
- [ ] SSH qualification fixtures.
- [ ] Platform qualification scripts.
- [ ] Relevant development policies.
- [ ] Existing specifications and design documents.

Only perform mechanical changes required by repository relocation and compilation.

**No coverage campaigns, qualification expansion, proof redevelopment or existing behavioral gap resolution during extraction.** Keep workflows that require further adaptation inactive until the subsequent verification project.

### W8 — Clean up Swactor

After the independent repository is functional:

- [ ] Remove extracted application packages from workspace membership.
- [ ] Remove extracted support packages and tools.
- [ ] Remove Switchboard distribution profiles and aliases.
- [ ] Remove Switchboard-specific xtask commands.
- [ ] Remove obsolete CI workflows.
- [ ] Remove application-specific test-runner configuration.
- [ ] Remove obsolete lint-policy entries.
- [ ] Update Swactor documentation to reflect the extraction.
- [ ] Refresh the Swactor lockfile.
- [ ] Eliminate remaining build-time dependencies on Switchboard.

Swactor should have no active dependency on Switchshell or the parked Machine implementation.

## 6. Explicit non-goals

The following work is deferred:

- Native SSH authentication redesign.
- SSH authorization and system account integration.
- Enrollment improvements.
- Native `scp` integration.
- Optional feature isolation.
- Dashboard and telemetry redesign.
- OpenSSH fallback changes.
- Installer redesign.
- Performance optimization.
- Public distribution.
- Comprehensive verification and coverage.
- Machine development.

Existing functionality moves as-is, except where separation or rebranding requires changes.

## 7. Execution order

```mermaid
flowchart TD
    A["W1 · Inventory and extraction manifest"]
    A --> B["W2 · Park Machine"]
    A --> C["W3 · Swactor dependency boundary"]
    B --> D["W4 · Independent repository"]
    C --> D
    D --> E["W5 · Rebrand"]
    E --> F["W6 · Build infrastructure"]
    F --> G["W7 · Preserve verification assets"]
    G --> H["Independent build acceptance"]
    H --> I["W8 · Clean up Swactor"]
    I --> J["Migration complete"]
```

## 8. Definition of done

Migration is complete when:

- Switchshell exists as an independent source repository.
- Both repositories build independently.
- Switchshell consumes pinned Swactor libraries.
- Switchshell builds its application and distribution executable.
- The application identifies itself as Switchshell.
- Existing SSH invocation roles remain available.
- Machine is absent from Switchshell and inactive in Swactor.
- No required source file is accidentally supplied by the old workspace.
- Existing product source, documentation and verification assets are accounted for.
- Neither repository requires unrelated applications to build.

Only basic compilation and smoke checks are required for migration acceptance. This is not a product release qualification.
