//! Runs the real binary inside a temporary folder.
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn keel(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_keel"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

/// A folder holding a project "p" and a bystander "outside".
fn yard() -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let root = std::env::temp_dir().join(format!("keel-test-{}-{n}", std::process::id()));
    fs::create_dir_all(root.join("outside")).unwrap();
    fs::write(root.join("outside/x"), "x").unwrap();
    assert!(keel(&root, &["init", "p"]).status.success());
    root
}

#[test]
fn prune_stays_inside_the_project() {
    let root = yard();
    let p = root.join("p");
    let absolute = root.join("outside");
    let mut bad = vec![
        "",
        ".",
        "..",
        "../outside",
        "agents/..",
        "agents/../../outside",
    ];
    bad.extend(["./agents", ".keel", ".keel/keel.toml", "refits"]);
    bad.push(absolute.to_str().unwrap());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&root, p.join("up")).unwrap();
        bad.push("up/outside");
    }
    for target in bad {
        let out = keel(&p, &["prune", target, "r"]);
        assert!(!out.status.success(), "{target:?} was accepted");
        assert!(root.join("outside/x").exists(), "{target:?}");
        assert!(p.join("agents/lookout").exists(), "{target:?}");
        assert!(p.join(".keel/keel.toml").exists(), "{target:?}");
    }
    // A link is removed, what it points to is not.
    #[cfg(unix)]
    {
        assert!(keel(&p, &["prune", "up", "r"]).status.success());
        assert!(root.join("outside/x").exists());
        assert!(!p.join("up").exists());
    }
    assert!(keel(&p, &["prune", "agents/lookout/", "r"])
        .status
        .success());
    assert!(!p.join("agents/lookout").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn quotes_survive_launch_and_init() {
    let root = yard();
    let p = root.join("p");
    let message = "say \"go\" \\ now";
    let out = keel(&p, &["launch", "-m", message]);
    let splash = fs::read_to_string(p.join("refits/splash.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&splash).unwrap();
    assert_eq!(json["message"], message);
    assert!(String::from_utf8_lossy(&out.stdout).contains("On the ways: 0 days"));

    assert!(keel(&root, &["init", "q", "-d", "the \"far\" side"])
        .status
        .success());
    let field = fs::read_to_string(root.join("q/field.toml")).unwrap();
    let field: toml::Value = toml::from_str(&field).unwrap();
    assert_eq!(field["keel"]["heading"].as_str(), Some("the \"far\" side"));
    assert!(!keel(&root, &["init", ""]).status.success());
    fs::remove_dir_all(root).unwrap();
}
