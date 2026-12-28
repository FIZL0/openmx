//! B184: `tools/release-check.sh`, what agent-runner asks (runner.toml's `release_check`) after a release task lands.
//! A release task that rightly releases nothing is not a failed release; one that leaves shipped changes behind is.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// When the stand-in release was published.
const PUBLISHED: u64 = 1_700_000_000;
const HOUR: u64 = 3600;

struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Repo {
    /// A repo with one release, v1.0.0, and a `gh` that knows it.
    fn new(name: &str) -> Repo {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("release_check_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = Repo(dir);
        repo.put("tools/release-check.sh", include_str!("../../../tools/release-check.sh"));
        repo.put("crates/openmx/src/main.rs", "v1");
        repo.git(PUBLISHED - HOUR, &["init", "-q", "-b", "main"]);
        repo.commit(PUBLISHED - HOUR);
        repo.git(PUBLISHED - HOUR, &["tag", "v1.0.0"]);
        repo.gh(&format!("echo 'v1.0.0 {PUBLISHED}'"));
        repo
    }

    fn put(&self, file: &str, text: &str) {
        let file = self.0.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn gh(&self, script: &str) {
        self.put(".git/bin/gh", &format!("#!/bin/sh\n{script}\n"));
        let mode = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(self.0.join(".git/bin/gh"), mode).unwrap();
    }

    fn git(&self, at: u64, args: &[&str]) {
        let date = format!("{at} +0000");
        let ok = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
            .args(args)
            .current_dir(&self.0)
            .env("GIT_AUTHOR_DATE", &date)
            .env("GIT_COMMITTER_DATE", &date)
            .status()
            .unwrap();
        assert!(ok.success(), "git {args:?}");
    }

    fn commit(&self, at: u64) {
        self.git(at, &["add", "-A"]);
        self.git(at, &["commit", "-q", "-m", "work"]);
    }

    /// The script's exit code for a release task that finished at `since`: 0 nothing to fix, 75 no release yet.
    fn check(&self, since: u64) -> i32 {
        let path = format!("{}:{}", self.0.join(".git/bin").display(), std::env::var("PATH").unwrap());
        let out = Command::new("bash")
            .args(["tools/release-check.sh", &since.to_string()])
            .current_dir(&self.0)
            .env("PATH", path)
            .output()
            .unwrap();
        out.status.code().unwrap()
    }
}

#[test]
fn a_release_that_came_out_passes() {
    let repo = Repo::new("out");
    repo.put("crates/openmx/src/main.rs", "v2");
    repo.commit(PUBLISHED - 60);
    // published just before its task finished, as tools/release.sh does it
    assert_eq!(repo.check(PUBLISHED + 200), 0);
}

#[test]
fn nothing_shipped_since_the_release_needs_none() {
    let repo = Repo::new("none_due");
    for file in ["journal/a/README.md", "plan/DONE.md", "research/oracle.txt", "RELEASE_NOTES.md", "ps2kit/run.py", "crates/game-sim/tests/replay.rs"] {
        repo.put(file, "changed");
    }
    repo.commit(PUBLISHED + HOUR);
    assert_eq!(repo.check(PUBLISHED + 2 * HOUR), 0);
    // work that lands after the release task is the next release's
    repo.put("crates/openmx/src/main.rs", "v2");
    repo.commit(PUBLISHED + 3 * HOUR);
    assert_eq!(repo.check(PUBLISHED + 2 * HOUR), 0);
}

#[test]
fn a_shipped_change_left_behind_is_still_reported() {
    for file in ["crates/openmx/src/main.rs", "web/index.html", "Cargo.lock", "tools/build.sh"] {
        let repo = Repo::new("left_behind");
        repo.put(file, "v2");
        repo.commit(PUBLISHED + HOUR);
        assert_eq!(repo.check(PUBLISHED + 2 * HOUR), 75, "{file}");
    }
}

#[test]
fn no_answer_from_github_is_not_a_pass() {
    let repo = Repo::new("offline");
    repo.gh("exit 1");
    assert_eq!(repo.check(PUBLISHED + 2 * HOUR), 75);
    repo.gh("exit 0");
    assert_eq!(repo.check(PUBLISHED + 2 * HOUR), 75);
}
