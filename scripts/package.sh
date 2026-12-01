#!/usr/bin/env bash
# Builds out/decky-legion.zip in the layout Decky installs from a zip file.
# Run inside the devenv shell, which provides cargo, pnpm, and zip.
set -euo pipefail
cd "$(dirname "$0")/.."

target=x86_64-unknown-linux-musl
stage=out/decky-legion

# Decky shows the version from package.json, so a release tag must match it.
if [[ "${GITHUB_REF_TYPE:-}" == tag ]]; then
  version=$(node -p 'require("./package.json").version')
  if [[ "$GITHUB_REF_NAME" != "v$version" ]]; then
    echo "tag $GITHUB_REF_NAME does not match package.json version $version" >&2
    exit 1
  fi
fi

cargo test --locked --manifest-path backend/Cargo.toml
cargo build --release --locked --target "$target" --manifest-path backend/Cargo.toml
pnpm install --frozen-lockfile
pnpm build

rm -rf out
mkdir -p "$stage/bin" "$stage/dist"
cp plugin.json package.json main.py LICENSE "$stage/"
cp dist/index.js "$stage/dist/"
cp "backend/target/$target/release/legion-ctl" "$stage/bin/"

(cd out && zip -qr decky-legion.zip decky-legion && sha256sum decky-legion.zip > decky-legion.zip.sha256)
echo "built out/decky-legion.zip"
