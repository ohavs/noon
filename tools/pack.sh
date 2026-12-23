#!/bin/bash
# Puts everything a release needs into dist/out: the program, its page for updates, and a zip for people.
set -euo pipefail
cd "$(dirname "$0")/.."
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf dist/out dist/Noon && mkdir -p dist/out dist/Noon
cp target/x86_64-pc-windows-gnu/release/noon.exe dist/out/Noon.exe
printf 'version %s\nfile Noon.exe\nsize %s\nsha256 %s\n' "$v" "$(stat -c %s dist/out/Noon.exe)" "$(sha256sum dist/out/Noon.exe | cut -d' ' -f1)" > dist/out/latest.txt
cp dist/out/Noon.exe docs/licenses.txt dist/Noon/
{ printf '\xef\xbb\xbf'; sed 's/\r$//; s/$/\r/' docs/README.txt; } > "dist/Noon/קרא אותי.txt"
(cd dist && python3 -c "import shutil,sys; shutil.make_archive('out/Noon-' + sys.argv[1], 'zip', '.', 'Noon')" "$v")
cat dist/out/latest.txt
