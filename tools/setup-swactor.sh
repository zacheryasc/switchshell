#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
repo=../switchshell-swactor
rev=$(python3 -c 'import tomllib
with open(".cargo/config.toml", "rb") as config:
    print(tomllib.load(config)["env"]["SWITCHSHELL_SWACTOR_REV"]["value"])')
if [[ ! -e $repo ]]; then
    # Git parses --revision before negotiating the remote's object format.
    GIT_DEFAULT_HASH=sha1 git clone --no-local --depth=1 --revision="$rev" -- \
        "${SWACTOR_SOURCE:-https://github.com/zacheryasc/swactor.git}" "$repo"
fi
if [[ ! -e $repo/.git ]] || ! head=$(git -C "$repo" rev-parse HEAD) ||
    ! changes=$(git -C "$repo" status --porcelain) || [[ $head != "$rev" || -n $changes ]]; then
    echo "Expected a clean $repo at $rev; existing checkout left untouched." >&2
    exit 1
fi
