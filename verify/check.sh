#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
sha256sum --quiet --strict -c SHA256SUMS
cargo fmt --all -- --check
cargo fmt --manifest-path hardware/xiao-s3/Cargo.toml -- --check
cargo test --offline --locked --manifest-path hardware/xiao-s3/Cargo.toml --lib --target-dir target/board-tests
cargo build --offline --locked --manifest-path hardware/xiao-s3/Cargo.toml --lib --target-dir target/board-tests --target wasm32-unknown-unknown
cargo clippy --workspace --locked --offline --all-targets -- -D warnings
cargo test --workspace --locked --offline --release
rustc --edition 2024 --test listen/tools/stellar_light.rs -o target/test-stellar-light
./target/test-stellar-light
cargo build --locked --offline --release -p observatory -p obs-listen
cargo build --locked --offline --release -p observatory -p obs-listen --lib --target wasm32-unknown-unknown
for platform in nodejs web; do
  wasm-bindgen target/wasm32-unknown-unknown/release/listen_globe.wasm --out-dir "dist/$platform" --out-name listen_globe --target "$platform"
  wasm-bindgen target/wasm32-unknown-unknown/release/observatory_engine.wasm --out-dir "dist/$platform" --out-name observatory --target "$platform"
done
./target/release/observatory web --lang "${1:-en}"
node verify/parity.cjs
cd formal
pin=$(sed -n 's/^rev = "\(.*\)"/\1/p' lakefile.toml)
test "$(git -C .lake/packages/mathlib rev-parse HEAD)" = "$pin"
lake env lean -DwarningAsError=true Observatory.lean
