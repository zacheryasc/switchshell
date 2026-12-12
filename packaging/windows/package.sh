#!/usr/bin/env bash
set -euo pipefail
[[ $# == 2 ]] || { echo 'usage: bash package.sh BOOTSTRAP.json OUTPUT.zip' >&2; exit 2; }
bootstrap=$(realpath -e -- "$1")
output=$(realpath -m -- "$2")
cd "$(git -C "$(dirname -- "$0")" rev-parse --show-toplevel)"
[[ -z $(git status --porcelain) ]] || { echo 'Build from a clean release checkout' >&2; exit 1; }
revision=$(git rev-parse HEAD)
bash tools/setup-swactor.sh
swactor_revision=$(git -C ../switchshell-swactor rev-parse HEAD)
target=x86_64-pc-windows-gnu
cargo switchshell-dist --target "$target"
binary=${CARGO_TARGET_DIR:-target}/$target/switchshell-dist/switchshell.exe
stage=$(mktemp -d -- "$(dirname -- "$output")/.switchshell.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
prefix="switchshell-$revision/switchshell/"
git archive --format=tar --prefix="$prefix" "$revision" > "$stage/source.tar"
git -C ../switchshell-swactor archive --format=tar --prefix="switchshell-$revision/switchshell-swactor/" "$swactor_revision" > "$stage/swactor.tar"
tar --concatenate --file="$stage/source.tar" "$stage/swactor.tar"
gzip -c "$stage/source.tar" > "$stage/switchshell-source.tar.gz"
python3 - "$bootstrap" "$binary" "$stage" "$output" <<'PY'
from pathlib import Path
import os
import sys
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile

bootstrap, binary, stage, output = map(Path, sys.argv[1:])
assets = Path('packaging/windows')
archive = stage / 'release.zip'
with ZipFile(archive, 'x', ZIP_DEFLATED, compresslevel=9) as bundle:
    bundle.write(binary, 'switchshell.exe')
    bundle.write(bootstrap, 'bootstrap.json')
    bundle.write('LICENSE', 'LICENSE.txt')
    bundle.write(stage / 'switchshell-source.tar.gz', 'switchshell-source.tar.gz', ZIP_STORED)
    for name in ('Install Switchshell.cmd', 'Uninstall Switchshell.cmd', 'READ ME.txt'):
        text = (assets / name).read_text(encoding='ascii')
        bundle.writestr(name, text.replace('\n', '\r\n').encode('ascii'))
os.replace(archive, output)
PY
sha256sum -- "$output"
