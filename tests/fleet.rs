//! Production-binary fleet regression, shared with saved-plan replay and fuzzing.
#![cfg(target_os = "linux")]

#[test]
fn production_fleet_and_seeded_chaos() {
    switchshell_e2e_fuzz::integration(env!("CARGO_BIN_EXE_switchshell"));
}
