use assert_cmd::Command;
use predicates::prelude::*;
use std::path::Path;

fn make_repo(dir: &Path) {
    let repo = git2::Repository::init(dir).unwrap();
    let sig = git2::Signature::now("Alice", "alice@test.co").unwrap();
    std::fs::write(dir.join("a.txt"), "hello").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("a.txt")).unwrap();
    index.write().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "feat: initial commit", &tree, &[])
        .unwrap();
    // segundo commit
    std::fs::write(dir.join("a.txt"), "hello world\nmore lines\neven more").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("a.txt")).unwrap();
    index.write().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "fix: add more", &tree, &[&parent])
        .unwrap();
    // tag
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.tag("v0.1.0", &head.as_object(), &sig, "release", false)
        .unwrap();
}

#[test]
fn sonify_wav() {
    let dir = tempfile::tempdir().unwrap();
    make_repo(dir.path());
    let outdir = tempfile::tempdir().unwrap();
    let out = outdir.path().join("groove.wav");
    let mut cmd = Command::cargo_bin("gitgroove").unwrap();
    cmd.arg("sonify")
        .arg(dir.path())
        .arg("--format")
        .arg("wav")
        .arg("-o")
        .arg(&out);
    cmd.assert().success();
    let meta = std::fs::metadata(&out).unwrap();
    assert!(meta.len() > 1000, "WAV debe tener contenido");
}

#[test]
fn sonify_midi() {
    let dir = tempfile::tempdir().unwrap();
    make_repo(dir.path());
    let outdir = tempfile::tempdir().unwrap();
    let out = outdir.path().join("groove.mid");
    Command::cargo_bin("gitgroove")
        .unwrap()
        .arg("sonify")
        .arg(dir.path())
        .arg("--format")
        .arg("midi")
        .arg("-o")
        .arg(&out)
        .assert()
        .success();
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(&bytes[0..4], b"MThd"); // header MIDI
}

#[test]
fn timeline_json() {
    let dir = tempfile::tempdir().unwrap();
    make_repo(dir.path());
    let mut cmd = Command::cargo_bin("gitgroove").unwrap();
    cmd.arg("timeline").arg(dir.path());
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("feat: initial commit"))
        .stdout(predicate::str::contains("tempo_bpm"))
        .stdout(predicate::str::contains("v0.1.0"));
}

#[test]
fn authors_list() {
    let dir = tempfile::tempdir().unwrap();
    make_repo(dir.path());
    let mut cmd = Command::cargo_bin("gitgroove").unwrap();
    cmd.arg("authors").arg(dir.path());
    cmd.assert()
        .success()
        .stdout(predicate::str::contains("Alice"))
        .stdout(predicate::str::contains("2 commits"));
}

#[test]
fn deterministic_wav() {
    let dir = tempfile::tempdir().unwrap();
    make_repo(dir.path());
    let outdir = tempfile::tempdir().unwrap();
    let o1 = outdir.path().join("a.wav");
    let o2 = outdir.path().join("b.wav");
    Command::cargo_bin("gitgroove")
        .unwrap()
        .arg("sonify")
        .arg(dir.path())
        .arg("-o")
        .arg(&o1)
        .assert()
        .success();
    Command::cargo_bin("gitgroove")
        .unwrap()
        .arg("sonify")
        .arg(dir.path())
        .arg("-o")
        .arg(&o2)
        .assert()
        .success();
    assert_eq!(std::fs::read(&o1).unwrap(), std::fs::read(&o2).unwrap());
}
