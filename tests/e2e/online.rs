//! End-to-end tests against the real dist server.
//!
//! These tests perform a real toolchain download, so keep them minimal: all
//! CLI behavior is already covered by the hermetic `offline.rs` suite. This
//! module only guards what a mock server cannot cover:
//!   - compatibility with the real dist-server index/archive format
//!   - real full-archive extraction and shims
//!   - real `moon` / `moon-lsp` binary output
//!   - GitHub self-update

use serial_test::serial;

use insta_cmd::assert_cmd_snapshot;
use moonup::constant;
use std::fs;

use crate::util::{self, TestWorkspace};

#[test]
#[serial]
fn real_dist_server_smoke() {
    util::apply_common_filters!();

    let ws = TestWorkspace::new();
    let version = "nightly-2026-01-31";
    let spec = format!("+{version}");

    // The `moon-lsp` shim is poured by toolchains shipping `bin/moon-lsp`
    // (e.g. `latest`). The nightly toolchain installed below only ships
    // `bin/moonbit-lsp`, so seed the shim here to keep this test to a single
    // real download. This mirrors `pour_shims` and is setup, not what is tested.
    let bin_dir = ws.moon_home().join("bin");
    fs::create_dir_all(&bin_dir).expect("should create moon bin dir");
    fs::copy(
        insta_cmd::get_cargo_bin("moonup-shim"),
        bin_dir.join(if cfg!(windows) {
            "moon-lsp.exe"
        } else {
            "moon-lsp"
        }),
    )
    .expect("should seed moon-lsp shim");

    // A single real download: exercises the index chain, full archives,
    // checksum verification and shim pouring.
    assert_cmd_snapshot!("moonup_install", ws.cli().arg("install").arg(version));

    // Real `moon` binary executed through the shim.
    assert_cmd_snapshot!(
        "moon_version",
        ws.cmd("moon")
            .env(constant::ENVNAME_MOONUP_DIST_SERVER, util::TEST_DIST_SERVER)
            .arg(&spec)
            .arg("version")
    );

    // With no `+spec` argument, the shim should honour MOONUP_TOOLCHAIN_SPEC.
    // Real `moon` output confirms the env-selected toolchain is actually used.
    assert_cmd_snapshot!(
        "moon_version_from_env_spec",
        ws.cmd("moon")
            .env(constant::ENVNAME_MOONUP_DIST_SERVER, util::TEST_DIST_SERVER)
            .env("MOONUP_TOOLCHAIN_SPEC", version)
            .arg("version")
    );

    // Real `moon-lsp` -> `moonbit-lsp` delegation through a JavaScript runtime.
    if which::which("node").is_ok() {
        assert_cmd_snapshot!(
            "moon_lsp_version",
            ws.cmd("moon-lsp")
                .env(constant::ENVNAME_MOONUP_DIST_SERVER, util::TEST_DIST_SERVER)
                .arg(&spec)
                .arg("-v")
        );
    }

    // No JavaScript runtime available: helpful error instead of a crash.
    assert_cmd_snapshot!(
        "moon_lsp_no_js_runtime",
        ws.cmd("moon-lsp")
            .env(constant::ENVNAME_MOONUP_DIST_SERVER, util::TEST_DIST_SERVER)
            // drop system PATH to avoid picking up any globally installed Node.js or Bun
            .env("PATH", &bin_dir)
            .arg(&spec)
            .arg("--help")
    );

    // GitHub self-update: up-to-date check.
    assert_cmd_snapshot!("moonup_selfupdate", ws.cli().arg("self-update"));

    // Force an actual self-update replacement. Kept last because it replaces
    // the currently running executable.
    temp_env::with_var("MOONUP_TEST_FORCE_SELFUPDATE", Some("1"), || {
        assert_cmd_snapshot!("moonup_selfupdate_forced", ws.cli().arg("self-update"));
    });
}
