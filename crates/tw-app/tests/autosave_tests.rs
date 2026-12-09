use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use tw_app::autosave::{atomic_write, read_sidecar, should_recover, sidecar_path};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tw_autosave_test_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn sidecar_path_for_saved_and_untitled() {
    let appdata = Path::new(r"C:\Users\Test\AppData\Roaming");
    let saved = sidecar_path(Some(Path::new(r"C:\docs\note.txt")), appdata);
    assert_eq!(saved, PathBuf::from(r"C:\docs\note.txt.tw-autosave"));

    let untitled = sidecar_path(None, appdata);
    assert_eq!(
        untitled,
        appdata
            .join("TranslatorWriter")
            .join("autosave")
            .join("untitled.txt")
    );
}

#[test]
fn should_recover_when_sidecar_newer_than_original() {
    let dir = temp_dir("newer");
    let orig = dir.join("doc.txt");
    let sidecar = sidecar_path(Some(&orig), &dir);

    fs::write(&orig, "old content").unwrap();
    thread::sleep(Duration::from_millis(25));
    atomic_write(&sidecar, "recovered content").unwrap();

    assert!(should_recover(Some(&orig), &sidecar));
    assert_eq!(read_sidecar(&sidecar).as_deref(), Some("recovered content"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn should_recover_false_when_older_and_true_when_original_missing() {
    let dir = temp_dir("older_or_missing");
    let orig = dir.join("doc.txt");
    let sidecar = sidecar_path(Some(&orig), &dir);

    atomic_write(&sidecar, "stale sidecar").unwrap();
    assert!(should_recover(Some(&orig), &sidecar));
    assert!(should_recover(None, &sidecar));

    thread::sleep(Duration::from_millis(25));
    fs::write(&orig, "fresh original").unwrap();
    assert!(!should_recover(Some(&orig), &sidecar));

    let missing_sidecar = dir.join("absent.tw-autosave");
    assert!(!should_recover(None, &missing_sidecar));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn atomic_write_creates_and_overwrites_without_leaving_tmp() {
    let dir = temp_dir("atomic");
    let target = dir.join("nested").join("note.txt.tw-autosave");
    let tmp = PathBuf::from(format!("{}.tmp", target.display()));

    atomic_write(&target, "v1").unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "v1");
    assert!(!tmp.exists());

    atomic_write(&target, "v2 overwritten").unwrap();
    assert_eq!(fs::read_to_string(&target).unwrap(), "v2 overwritten");
    assert!(!tmp.exists());

    let _ = fs::remove_dir_all(&dir);
}
