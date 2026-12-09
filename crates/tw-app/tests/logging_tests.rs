use tw_app::logging::{files_to_prune, format_log_filename};

#[test]
fn log_filename_formats_yyyymmdd() {
    assert_eq!(format_log_filename(2026, 4, 7), "tw-20260407.log");
    assert_eq!(format_log_filename(2026, 12, 31), "tw-20261231.log");
}

#[test]
fn log_rotation_prunes_oldest_beyond_seven() {
    let entries = vec![
        "tw-20260101.log".to_string(),
        "tw-20260102.log".to_string(),
        "tw-20260103.log".to_string(),
        "tw-20260104.log".to_string(),
        "tw-20260105.log".to_string(),
        "tw-20260106.log".to_string(),
        "tw-20260107.log".to_string(),
        "tw-20260108.log".to_string(),
        "tw-20260109.log".to_string(),
        "notes.txt".to_string(),
        "tw-badname.log".to_string(),
    ];
    let pruned = files_to_prune(&entries, 7);
    assert_eq!(
        pruned,
        vec!["tw-20260101.log".to_string(), "tw-20260102.log".to_string()]
    );
    assert!(files_to_prune(&entries[..7], 7).is_empty());
}
