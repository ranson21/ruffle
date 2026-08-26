#!/bin/sh
#
# Rebuild the committed playerglobal and its fingerprint.
#
#     sh tools/regenerate-playerglobal.sh
#
# Needed after a rebase that touches the ActionScript sources — core/build.rs
# stops the build and points here when that happens. Requires a JDK, because
# Ruffle's ActionScript compiler is Java; that cost is paid on a developer's
# machine so the image build does not have to carry it.
#
# This works by restoring upstream's build.rs, building once, taking what it
# produced, and putting ours back.
set -eu

cd "$(dirname "$0")/.."
command -v javac >/dev/null || { echo "a JDK is required" >&2; exit 1; }

OURS=$(mktemp) && cp core/build.rs "$OURS"
trap 'cp "$OURS" core/build.rs; rm -f "$OURS"' EXIT

cat > core/build.rs <<'UPSTREAM'
use std::path::{Path, PathBuf};

fn main() {
    let repo_root = Path::new("../");
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    build_playerglobal::build_avm1_playerglobal(repo_root, &out_dir)
        .expect("Failed to build playerglobal_avm1");
    build_playerglobal::build_avm2_playerglobal(repo_root, &out_dir, cfg!(feature = "known_stubs"))
        .expect("Failed to build playerglobal_avm2");
    println!(
        "cargo:rustc-env=RUFFLE_PLAYERGLOBAL_ABC_PATH={}/playerglobal_import.abc",
        out_dir.to_str().unwrap()
    );
}
UPSTREAM

# The build-dependency has to come back for the duration.
sed -i 's|^# No build-dependencies\.$|[build-dependencies]\nbuild_playerglobal = { path = "build_playerglobal" }\n\n# No build-dependencies.|' core/Cargo.toml
cargo build -p ruffle_core --release

OUT=$(find target/release/build -maxdepth 2 -path '*/ruffle_core-*/out/playerglobal_import.abc' \
      -printf '%h\n' 2>/dev/null | head -1)
[ -n "$OUT" ] || { echo "could not find the built artefacts" >&2; exit 1; }

for f in native_table.rs playerglobal_avm1.swf playerglobal_avm2.swf playerglobal_import.abc; do
    cp "$OUT/$f" "core/prebuilt-playerglobal/$f"
done

( cd core && find src/avm1/globals src/avm2/globals -type f \( -name '*.as' -o -name '*.rs' \) \
    -print0 | sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1 ) \
    > core/prebuilt-playerglobal/SOURCES.sha256

git checkout -- core/Cargo.toml
echo "regenerated; fingerprint now $(cut -c1-16 core/prebuilt-playerglobal/SOURCES.sha256)…"
