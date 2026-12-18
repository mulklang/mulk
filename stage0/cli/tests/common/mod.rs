//! Helpers shared by the integration test binaries.

use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

/// Stdout of one successful `mulk selfhost --diag=json` run.
///
/// The check takes over a minute and several tests assert on different parts of its report, so it
/// runs once per test binary. CI runs it once for all of them and passes the report's path in
/// `MULK_SELFHOST_REPORT`; leave that unset locally to always test the current build.
pub fn selfhost_report(mulk: &str, root: &Path) -> &'static str {
    static REPORT: OnceLock<String> = OnceLock::new();
    REPORT.get_or_init(|| {
        if let Some(path) = std::env::var_os("MULK_SELFHOST_REPORT").filter(|p| !p.is_empty()) {
            return std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("cannot read MULK_SELFHOST_REPORT {path:?}: {e}"));
        }
        let out = Command::new(mulk)
            .current_dir(root)
            .args(["selfhost", "--diag=json"])
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "mulk selfhost failed:\nstdout={stdout}\nstderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        stdout
    })
}
