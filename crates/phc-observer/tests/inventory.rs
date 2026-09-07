use std::{
    fs,
    os::unix::fs::symlink,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use wiptpn_phc::{inventory, metadata::read_label, status::Outcome};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

// Test fixtures never touch /sys or /dev. Keep scratch under the agreed domain.
fn scratch() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.test-agent/phc-observer/inventory-tests");
    let path = root.join(format!(
        "{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn missing_empty_and_non_directory_sysfs_are_different() {
    let root = scratch();
    assert_eq!(
        inventory::list(&root.join("missing"))
            .unwrap_err()
            .raw_os_error(),
        Some(libc::ENOENT)
    );
    assert!(inventory::list(&root).unwrap().is_empty());
    fs::write(root.join("not-a-directory"), "fixture").unwrap();
    assert_eq!(
        inventory::list(&root.join("not-a-directory"))
            .unwrap_err()
            .raw_os_error(),
        Some(libc::ENOTDIR)
    );
}

#[test]
fn identity_links_and_missing_attributes_are_retained() {
    let root = scratch();
    let class = root.join("class");
    let device = root.join("device");
    let driver = root.join("driver");
    fs::create_dir_all(class.join("ptp2")).unwrap();
    fs::create_dir_all(class.join("ptp1")).unwrap();
    fs::create_dir_all(class.join("not-a-phc")).unwrap();
    fs::create_dir_all(&device).unwrap();
    fs::create_dir_all(&driver).unwrap();
    fs::write(class.join("ptp2/clock_name"), "fixture onboard clock\n").unwrap();
    fs::write(class.join("ptp2/dev"), "247:2\n").unwrap();
    symlink(&device, class.join("ptp2/device")).unwrap();
    symlink(&driver, device.join("driver")).unwrap();
    let found = inventory::list(&class).unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].sysfs_name, "ptp1");
    let Outcome::Error { error } = &found[0].clock_name else {
        panic!()
    };
    assert_eq!(error.errno, Some(libc::ENOENT));
    assert_eq!(
        found[1].clock_name.value().unwrap(),
        "fixture onboard clock"
    );
    assert_eq!(
        found[1].device.value().unwrap(),
        &fs::canonicalize(device).unwrap()
    );
    assert_eq!(
        found[1].driver.value().unwrap(),
        &fs::canonicalize(driver).unwrap()
    );
    assert_eq!(found[1].sysfs_device_number.value().unwrap(), "247:2");
    assert_eq!(found[1].expected_device_path, PathBuf::from("/dev/ptp2"));
}

#[test]
fn unreadable_missing_and_empty_labels_never_become_empty_successes() {
    let root = scratch();
    assert_eq!(
        read_label(&root.join("missing"))
            .unwrap_err()
            .raw_os_error(),
        Some(libc::ENOENT)
    );
    fs::write(root.join("empty"), "\n").unwrap();
    assert_eq!(
        read_label(&root.join("empty")).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
    assert!(read_label(&root).is_err()); // EISDIR works even under a privileged test runner.
    fs::write(root.join("non-utf8"), [255]).unwrap();
    assert_eq!(
        read_label(&root.join("non-utf8")).unwrap_err().kind(),
        std::io::ErrorKind::InvalidData
    );
}
