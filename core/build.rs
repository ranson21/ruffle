//! Install a prebuilt playerglobal instead of compiling one.
//!
//! Upstream this script runs `build_playerglobal`, which compiles Ruffle's
//! ActionScript standard library from `.as` sources. Apex cannot use it, for
//! two reasons that are unrelated to each other and both fatal:
//!
//!   * it needs a **JDK at build time** — the compiler is Java — and Buildroot
//!     would have to carry host-openjdk-bin to build a games console;
//!
//!   * `build_playerglobal` depends on `rascal`, which depends on the
//!     *published* `swf 0.2.2`, while everything else in the graph uses
//!     Ruffle's own `swf 0.2.2`. Two packages with one name and one version
//!     from two sources: `cargo build` tolerates it, **`cargo vendor` refuses
//!     outright**, and Buildroot vendors. The desktop build stays green and
//!     the image build fails.
//!
//! So the four artefacts are committed, in `prebuilt-playerglobal/`, and this
//! copies them where the crate already expects to find them. Nothing else about
//! how they are consumed changes: `avm1/globals.rs` and `avm2/globals.rs` still
//! `include_bytes!` and `include!` out of `OUT_DIR`.
//!
//! ## The obvious risk, and the guard for it
//!
//! A committed build artefact goes stale the moment its sources change, and
//! silently — the playerglobal would simply be one rebase out of date, with no
//! error anywhere and a handful of ActionScript methods quietly missing.
//!
//! So the fingerprint of the ActionScript this was built from is committed
//! beside it, and checked here. Rebasing onto a newer Ruffle changes those
//! sources, this notices, and the build stops with the command that fixes it.
//! Regenerating needs a JDK, which is the honest cost of the arrangement and is
//! paid on a developer's machine rather than in the image build.

use std::path::{Path, PathBuf};
use std::process::Command;

const PREBUILT: &str = "prebuilt-playerglobal";
const ARTEFACTS: [&str; 4] = [
    "native_table.rs",
    "playerglobal_avm1.swf",
    "playerglobal_avm2.swf",
    "playerglobal_import.abc",
];

/// Hash the ActionScript and the native tables the playerglobal is built from.
///
/// Shells out to `sha256sum` over a sorted file list so that this matches what
/// the regeneration script writes, byte for byte. Doing it in Rust would mean
/// two implementations of one hash agreeing by inspection.
fn fingerprint(root: &Path) -> Option<String> {
    let out = Command::new("sh")
        .arg("-c")
        .arg(
            "find src/avm1/globals src/avm2/globals -type f \\( -name '*.as' -o -name '*.rs' \\) \
             -print0 | sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1",
        )
        .current_dir(root)
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let here = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let prebuilt = here.join(PREBUILT);

    for f in ARTEFACTS {
        let from = prebuilt.join(f);
        assert!(
            from.exists(),
            "{PREBUILT}/{f} is missing. Regenerate it with \
             `sh tools/regenerate-playerglobal.sh` (needs a JDK)."
        );
        std::fs::copy(&from, out_dir.join(f))
            .unwrap_or_else(|e| panic!("copying {f} into OUT_DIR: {e}"));
    }

    // Stale-artefact guard. A missing file is a loud failure; a stale one would
    // not be, which is why this is here rather than left to a reader noticing.
    if let (Ok(recorded), Some(actual)) = (
        std::fs::read_to_string(prebuilt.join("SOURCES.sha256")),
        fingerprint(&here),
    ) {
        let recorded = recorded.trim();
        if !recorded.is_empty() && !actual.is_empty() && recorded != actual {
            panic!(
                "The ActionScript sources have changed since \
                 {PREBUILT}/ was generated.\n\
                 \n  recorded {recorded}\n  actual   {actual}\n\n\
                 The committed playerglobal is stale. Regenerate it with \
                 `sh tools/regenerate-playerglobal.sh` (needs a JDK), which \
                 rewrites the artefacts and this fingerprint together."
            );
        }
    }

    println!(
        "cargo:rustc-env=RUFFLE_PLAYERGLOBAL_ABC_PATH={}/playerglobal_import.abc",
        out_dir.to_str().unwrap()
    );
    println!("cargo:rerun-if-changed={PREBUILT}");
    println!("cargo:rerun-if-changed=src/avm1/globals/");
    println!("cargo:rerun-if-changed=src/avm2/globals/");
}
