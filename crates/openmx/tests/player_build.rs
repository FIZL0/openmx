//! P262: the builds players download run the native sim (openmx's `native-sim`, F15), and the gate's do not.
//! Player builds come out of tools/build.sh (Linux, the Steam Deck's, Windows), tools/web.sh (the page),
//! tools/ios-ipa.sh (the iPhone app, the release's alone), tools/apk.sh (the Android app, P308), tools/macos-app.sh (the Mac app, the release's alone, P351), and .github/workflows/pages.yml (main's check builds, deployed
//! nowhere since P392, which build Linux and Windows with build.sh too, B115); tools/release.sh runs the first three. Plain `cargo build`/`cargo run`, the ./kit check gate,
//! ci.yml and `tools/web.sh --check` (the tests' page) stay exact.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// What `tools/build.sh features [flag]` says the cargo arguments of a player build are.
fn build_features(flag: Option<&str>) -> String {
    let mut cmd = Command::new("bash");
    cmd.arg(repo().join("tools/build.sh")).arg("features");
    if let Some(flag) = flag {
        cmd.arg(flag);
    }
    let out = cmd.output().expect("tools/build.sh must be runnable");
    assert!(out.status.success(), "tools/build.sh features: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// tools/build.sh's default build (linux, windows, all: the release's and the Deck's) is native-sim, and
/// --exact-sim builds without it; both are `ship` (P312: no dev variables in a player's build).
#[test]
fn the_default_player_build_is_native_and_exact_sim_is_not() {
    assert_eq!(build_features(None), "--features ship,native-sim");
    assert_eq!(build_features(Some("--native-sim")), "--features ship,native-sim", "F15's flag still means native");
    assert_eq!(build_features(Some("--exact-sim")), "--features ship");
    // and the builds use what it says
    let build = read("tools/build.sh");
    assert!(build.contains("-e FEATURES=\"$features\"") && build.contains("--bin openmx $FEATURES'"), "the linux build drops the features");
    assert!(build.contains("--target $t $features"), "the windows build drops the features");
}

/// The other player builds: the page and the iPhone app. pages.yml's Linux and Windows jobs and the release go
/// through build.sh with no --exact-sim.
#[test]
fn the_page_the_app_and_mains_builds_are_native() {
    let web = read("tools/web.sh");
    assert!(web.contains("features=\"--features ship,native-sim\""), "tools/web.sh's release page is not native, or not ship");
    assert!(web.contains("--check) check=1 features= ;;"), "tools/web.sh --check (the tests' page) must stay exact");
    assert!(web.contains("--target \"$target\" $features"), "tools/web.sh drops the features");

    let ipa = read("tools/ios-ipa.sh");
    assert!(ipa.contains("features=\"--features ship,native-sim\""), "the iPhone app is not native, or not ship");
    assert!(ipa.contains("--exact-sim) features=\"--features ship\" ;;"), "the iPhone app's exact build is not ship");
    assert!(ipa.contains("--bin openmx $features"), "tools/ios-ipa.sh drops the features");

    // P308: the Android app, native and with `ship` (B492: no dev variables on a phone); build.sh android passes
    // --exact-sim on, and nothing else (P284: it once passed `--features native-sim`, which apk.sh refuses)
    let apk = read("tools/apk.sh");
    assert!(apk.contains("features=\"--features android,ship,native-sim\""), "the Android app is not native, or not ship");
    assert!(apk.contains("--example openmx $features"), "tools/apk.sh drops the features");
    assert!(read("tools/build.sh").contains("android) tools/apk.sh ${exact:+--exact-sim} ;;"), "build.sh android drops --exact-sim");

    // P351: the Mac app, as the iPhone app; build.sh macos passes --exact-sim on
    let mac = read("tools/macos-app.sh");
    assert!(mac.contains("features=\"--features ship,native-sim\""), "the Mac app is not native, or not ship");
    assert!(mac.contains("--exact-sim) features=\"--features ship\" ;;"), "the Mac app's exact build is not ship");
    assert!(mac.contains("--bin openmx $features"), "tools/macos-app.sh drops the features");
    assert!(read("tools/build.sh").contains("openmx-macos-arm64.dmg ${exact:+--exact-sim} ;;"), "build.sh macos drops --exact-sim");

    let pages = read(".github/workflows/pages.yml");
    assert!(pages.contains("tools/build.sh linux\n"), "pages.yml's Linux build is not build.sh's default");
    // B115: no job `container:` (GitHub pulls it before any step, three tries in seconds, and Valve's registry goes
    // down for hours); tools/sniper-image.sh retries and falls back to repo.steampowered.com, and build.sh linux runs it
    assert!(!pages.lines().any(|l| l.trim_start().starts_with("container:")),"pages.yml's Linux job pulls its image as a job container again");
    assert!(pages.contains("run: tools/sniper-image.sh\n"), "pages.yml's Linux job does not get the sniper image itself");
    let build = read("tools/build.sh");
    let linux = &build[build.find("\nlinux() {").expect("build.sh has linux()")..];
    let get = linux.find("tools/sniper-image.sh").expect("build.sh linux does not run tools/sniper-image.sh");
    assert!(get < linux.find("docker run").expect("build.sh linux has a docker run"), "build.sh linux gets the image after it runs it");
    let image = read("tools/sniper-image.sh");
    assert!(image.contains("repo.steampowered.com") && image.contains("sha256sum -c"), "tools/sniper-image.sh has no checked fallback");
    assert!(pages.contains("tools/build.sh windows\n"), "pages.yml's Windows build is not build.sh's default");
    assert!(pages.contains("tools/web.sh\n"), "pages.yml's page is not web.sh's default");
    assert!(!pages.contains("--exact-sim"), "a pages.yml build asks for the exact sim");
    // P392: no beta: nothing on main's pushes is deployed, and openmx.dev still gets each published release
    assert!(!pages.contains("beta.") && !pages.contains("/dispatches"), "pages.yml still deploys the beta site");
    assert!(pages.contains("actions/deploy-pages@") && pages.contains("github.event_name == 'release'"), "pages.yml no longer deploys the site");
    // B125: v0.29.0's site deploy found no upload half a second after it (GitHub's artifact list lags): try twice
    assert!(
        pages.matches("actions/deploy-pages@").count() == 2
            && pages.contains("continue-on-error: true")
            && pages.contains("steps.deployment.outcome == 'failure'"),
        "pages.yml's site deploy no longer tries again when the first try fails"
    );
    // and a re-run's deploy finds only its own attempt's upload
    assert_eq!(pages.matches("github-pages-${{ github.run_attempt }}").count(), 3, "pages.yml's site upload is not named per attempt");

    let release = read("tools/release.sh");
    assert!(release.contains("tools/build.sh all\n") && release.contains("tools/web.sh\n"), "the release does not take the default builds");
    assert!(release.contains("native sim"), "the release notes do not say which sim");
    assert!(release.contains("tools/build.sh android\n") && release.contains("openmx-android.apk"), "the release has no Android app");
    assert!(!release.contains("--exact-sim\n") && !release.contains("ios-ipa.sh \"$out/openmx-ios.ipa\" --exact-sim"));
    // P312: and refuses a player build script that drops `ship` (opentennis's release.sh grep)
    assert!(release.contains("tools/build.sh macos\n") && release.contains("openmx-macos-arm64.dmg"), "the release has no Mac app");
    assert!(release.contains("for f in tools/build.sh tools/apk.sh tools/ios-ipa.sh tools/macos-app.sh tools/web.sh; do"), "the release does not check the builds are ship");
}

/// The gate's builds are exact: native-sim is no default feature of openmx (nor ps2-float's native of
/// anything's), ci.yml asks for neither, and gate.toml's only native build is F18's tolerance variant.
/// This test binary is one of the gate's, so it is exact too.
#[test]
fn the_gates_build_is_exact() {
    assert!(!ps2_float::NATIVE, "this test build runs the native sim: the gate must build without native-sim");
    for path in ["crates/openmx/Cargo.toml", "crates/ps2-float/Cargo.toml", "crates/game-sim/Cargo.toml", "Cargo.toml"] {
        for line in read(path).lines().map(str::trim) {
            if line.starts_with("default") && line.contains('=') {
                assert!(!line.contains("native"), "{path}: '{line}' makes the native sim a default");
            }
        }
    }
    let ci = read(".github/workflows/ci.yml");
    assert!(!ci.contains("native"), "ci.yml builds the native sim");
    let gate = read("gate.toml");
    let native = gate.lines().filter(|l| !l.trim_start().starts_with('#') && l.contains("native")).collect::<Vec<_>>();
    assert_eq!(native, ["features = \"ps2-float/native\"", "target_dir = \"target/native\"", "filter = \"native_tolerance\""], "gate.toml builds native beyond F18's variant");
}

/// B174: a build names its source files (a panic prints them), and those of the dependencies sit in the builder's home
/// folder: v0.33.0's openmx.exe had that user name 3,216 times. Every player build hands rustc tools/remap-paths.sh's flags.
#[test]
fn the_player_builds_leave_out_the_builders_home_folder() {
    let flags = |home: &str| {
        let out = Command::new(repo().join("tools/remap-paths.sh")).env("HOME", home).output().expect("tools/remap-paths.sh must be runnable");
        assert!(out.status.success(), "tools/remap-paths.sh: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let checkout = repo().canonicalize().unwrap();
    let checkout = format!("--remap-path-prefix={}=openmx", checkout.display());
    // the checkout last: rustc takes the last one that fits, and the checkout is mostly inside the home folder
    assert_eq!(flags("/nowhere/pat"), format!("--remap-path-prefix=/nowhere/pat=~ {checkout}"));
    // a container's HOME may be /, which every path starts with
    assert_eq!(flags("/"), checkout);

    // and each build passes them on, in the variable that build sets its rustc flags with (cargo reads only one: RUSTFLAGS hides a target's own)
    let build = read("tools/build.sh");
    let (linux, windows) = build.split_once("\nwindows() {").expect("build.sh has windows()");
    assert!(linux.contains("remap=$(tools/remap-paths.sh)") && linux.contains("RUSTFLAGS=\"$RUSTFLAGS $remap\" /cache/cargo/bin/cargo build"), "the linux build keeps the paths");
    assert!(windows.contains("RUSTFLAGS=\"-C target-feature=+crt-static $remap\""), "the windows build keeps the paths");
    for (path, uses) in [
        ("tools/apk.sh", "RUSTFLAGS=\"${RUSTFLAGS:-} $remap\""),
        ("tools/web.sh", "RUSTFLAGS=\"${RUSTFLAGS:-} $remap\""),
        ("tools/macos-build.sh", "-C link-arg=--ld-path=$lld $remap\""),
        ("tools/ios-build.sh", "-C link-arg=--ld-path=$lld $remap\""),
        // and on a Mac, where Xcode links it
        ("tools/ios-build.sh", "RUSTFLAGS=\"${RUSTFLAGS:-} $remap\""),
    ] {
        let script = read(path);
        assert!(script.contains("remap-paths.sh") && script.contains(uses), "{path} keeps the builder's paths");
    }
    // the apps go through those two
    assert!(read("tools/macos-app.sh").contains("tools/macos-build.sh build --release") && read("tools/ios-ipa.sh").contains("tools/ios-build.sh build --release"));
}
