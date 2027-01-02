use std::fs;
use std::process::Command;
use tempfile::tempdir;

fn fiches_bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_fiches-cli"))
}

#[test]
fn cli_links_syncs_detects_move_and_relinks_project() {
    let dir = tempdir().unwrap();
    let library = dir.path().join("library");
    let bib_path = dir.path().join("paper/refs.bib");
    fs::create_dir_all(bib_path.parent().unwrap()).unwrap();
    fs::write(
        &bib_path,
        "@article{wiles1995,\n  author = {Wiles, Andrew},\n  title = {Modular elliptic curves},\n  journal = {Annals of Mathematics},\n  year = {1995},\n  pages = {443-551},\n  doi = {10.2307/2118559}\n}\n",
    )
    .unwrap();

    // Link and import the project `.bib`.
    let link_out = fiches_bin()
        .args(["--library"])
        .arg(&library)
        .args(["link"])
        .arg(&bib_path)
        .args(["--name", "Paper", "--import", "--json"])
        .output()
        .unwrap();
    assert!(
        link_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&link_out.stderr)
    );
    let project: serde_json::Value = serde_json::from_slice(&link_out.stdout).unwrap();
    assert_eq!(project["name"].as_str(), Some("Paper"));
    assert_eq!(project["mappings"].as_object().unwrap().len(), 1);

    // Doctor reports healthy.
    let doctor_ok = fiches_bin()
        .args(["--library"])
        .arg(&library)
        .args(["doctor"])
        .output()
        .unwrap();
    assert!(doctor_ok.status.success());

    // Edit the `.bib` file in the project: sync by project name detects pull_from_project = 1.
    fs::write(
        &bib_path,
        "@article{wiles1995,\n  author = {Wiles, Andrew},\n  title = {Modular elliptic curves},\n  journal = {Annals of Mathematics},\n  year = {1995},\n  pages = {443-552},\n  doi = {10.2307/2118559}\n}\n",
    )
    .unwrap();
    let sync_out = fiches_bin()
        .args(["--library"])
        .arg(&library)
        .args(["sync", "--project", "Paper", "--json"])
        .output()
        .unwrap();
    assert!(sync_out.status.success());
    let plan: serde_json::Value = serde_json::from_slice(&sync_out.stdout).unwrap();
    assert_eq!(plan["summary"]["pull_from_project"], 1);

    // Apply the sync plan and verify a follow-up sync reports everything unchanged.
    let apply_out = fiches_bin()
        .args(["--library"])
        .arg(&library)
        .args(["sync", "--project", "Paper", "--apply", "--json"])
        .output()
        .unwrap();
    assert!(apply_out.status.success());
    let applied: serde_json::Value = serde_json::from_slice(&apply_out.stdout).unwrap();
    assert_eq!(applied["applied"]["library_updated"], 1);
    assert_eq!(applied["applied"]["bases_updated"], 1);

    let re_sync = fiches_bin()
        .args(["--library"])
        .arg(&library)
        .args(["sync", "--project", "Paper", "--json"])
        .output()
        .unwrap();
    assert!(re_sync.status.success());
    let re_plan: serde_json::Value = serde_json::from_slice(&re_sync.stdout).unwrap();
    assert_eq!(re_plan["summary"]["unchanged"], 1);

    // Move the project `.bib`: doctor reports an issue (exit code 1).
    let moved_bib = dir.path().join("archive/paper/refs.bib");
    fs::create_dir_all(moved_bib.parent().unwrap()).unwrap();
    fs::rename(&bib_path, &moved_bib).unwrap();
    let doctor_bad = fiches_bin()
        .args(["--library"])
        .arg(&library)
        .args(["doctor"])
        .output()
        .unwrap();
    assert!(!doctor_bad.status.success());

    // Relink by project name preserves the mapping and restores health.
    let relink_out = fiches_bin()
        .args(["--library"])
        .arg(&library)
        .args(["relink"])
        .arg(&moved_bib)
        .args(["--project", "Paper"])
        .output()
        .unwrap();
    assert!(relink_out.status.success());

    let doctor_fixed = fiches_bin()
        .args(["--library"])
        .arg(&library)
        .args(["doctor"])
        .output()
        .unwrap();
    assert!(doctor_fixed.status.success());
}

#[test]
fn cli_link_infers_parent_directory_name_for_relative_bib_path() {
    let dir = tempdir().unwrap();
    let library = dir.path().join("library");
    let project_dir = dir.path().join("my-article");
    fs::create_dir_all(&project_dir).unwrap();
    fs::write(project_dir.join("bib.bib"), "").unwrap();

    let link_out = fiches_bin()
        .current_dir(&project_dir)
        .args(["--library"])
        .arg(&library)
        .args(["link", "./bib.bib", "--json"])
        .output()
        .unwrap();
    assert!(link_out.status.success());
    let project: serde_json::Value = serde_json::from_slice(&link_out.stdout).unwrap();
    assert_eq!(project["name"].as_str(), Some("my-article"));
}
