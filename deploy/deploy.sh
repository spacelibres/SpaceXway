#!/bin/sh
set -eu
rm -f /var/lib/sxhook/queue/main
cd /var/lib/sxbuild/repo
git fetch --depth=1 --no-tags https://github.com/spacelibres/SpaceXway.git refs/heads/main
git checkout --detach FETCH_HEAD
sha256sum --strict --quiet --check SHA256SUMS
cargo test --locked --release -p obs-listen
cargo build --locked --release -p obs-listen --bin obs-listen
test "$(target/release/obs-listen --languages | wc -l)" -eq 23
dest=/var/lib/spacexway
install -m755 target/release/obs-listen "$dest/obs-listen.new"
printf '{"commit":"%s"}\n' "$(git rev-parse HEAD)" >"$dest/version.new"
if [ -f "$dest/obs-listen" ]; then
  cp -p "$dest/obs-listen" "$dest/previous"
  cp -p "$dest/version.json" "$dest/previous.json"
fi
mv -f "$dest/obs-listen.new" "$dest/obs-listen"
mv -f "$dest/version.new" "$dest/version.json"
