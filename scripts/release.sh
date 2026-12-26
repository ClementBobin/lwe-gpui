#!/usr/bin/env bash
# Run by semantic-release: writes the new version into Cargo and builds the release archive.
set -euo pipefail

version=${1:?usage: release.sh <version>}

sed -i "0,/^version = .*/s//version = \"$version\"/" Cargo.toml
sed -i "/^name = \"lwe-gpui\"\$/{n;s/.*/version = \"$version\"/}" Cargo.lock

cargo build --release --locked

name="lwe-gpui-$version-x86_64-linux"
target=${CARGO_TARGET_DIR:-target}/release
rm -rf dist
mkdir -p "dist/$name"
cp "$target/lwe-gpui" README.md "dist/$name/"
cp "$(find "$target/build" -name libsteam_api.so -path '*steamworks-sys*' -print -quit)" "dist/$name/"
tar -C dist -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
