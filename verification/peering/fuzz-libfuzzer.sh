#!/usr/bin/env bash
# Coverage-guided parser lane (libFuzzer). Nightly only; PR gate runs the
# deterministic lanes. Committed corpus: cases/libfuzzer/<target>/.
#
# Usage: fuzz-libfuzzer.sh [target ...]
#   PEERING_LIBFUZZER_SECONDS  per-target budget (default 60)
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ "$#" -gt 0 ]; then
    targets=("$@")
else
    targets=(acl_document admin_request peer_record frame)
fi
for target in "${targets[@]}"; do
    corpus="fuzz/corpus/$target"
    committed="verification/peering/cases/libfuzzer/$target"
    artifacts="fuzz/artifacts/$target"
    mkdir -p "$corpus" "$committed" "$artifacts"
    echo "fuzz-libfuzzer: $target"
    cargo fuzz run --fuzz-dir fuzz "$target" "$committed" "$corpus" -- \
        -max_total_time="${PEERING_LIBFUZZER_SECONDS:-60}" \
        -timeout=15 \
        -rss_limit_mb=4096 \
        -artifact_prefix="$artifacts/"
done
