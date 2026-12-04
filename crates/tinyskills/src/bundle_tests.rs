use super::*;
use std::sync::Mutex;

static TEST_LOCK: Mutex<()> = Mutex::new(());

static FILES: &[BundledFile] = &[BundledFile {
    path: "SKILL.md",
    contents: "body",
}];

#[test]
fn reports_staging_directory_conflicts() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    let nonce = 31_001;
    TEMP_COUNTER.store(nonce, Ordering::Relaxed);
    let staging = root
        .path()
        .join(format!(".demo.tmp-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&staging)?;
    assert_eq!(
        install(
            root.path(),
            &[BundledSkill {
                dir_name: "demo",
                files: FILES
            }]
        )
        .failed
        .len(),
        1
    );
    Ok(())
}

#[test]
fn reports_backup_directory_conflicts() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    let nonce = 31_002;
    TEMP_COUNTER.store(nonce, Ordering::Relaxed);
    std::fs::create_dir(root.path().join("demo"))?;
    let backup = root
        .path()
        .join(format!(".demo.backup-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&backup)?;
    std::fs::write(backup.join("existing"), "old")?;
    assert_eq!(
        install(
            root.path(),
            &[BundledSkill {
                dir_name: "demo",
                files: FILES
            }]
        )
        .failed
        .len(),
        1
    );
    Ok(())
}

static NESTED: &[BundledFile] = &[
    BundledFile {
        path: "SKILL.md",
        contents: "body",
    },
    BundledFile {
        path: "references/guide.md",
        contents: "guide",
    },
];

fn demo(files: &'static [BundledFile]) -> BundledSkill {
    BundledSkill {
        dir_name: "demo",
        files,
    }
}

#[test]
fn rejects_a_bundle_root_that_is_a_file() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    let file_root = root.path().join("root");
    std::fs::write(&file_root, "x")?;
    let report = install(&file_root, &[demo(FILES)]);
    assert_eq!(report.failed.len(), 1);
    Ok(())
}

#[cfg(unix)]
#[test]
fn rejects_a_symlinked_bundle_root() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    let real = root.path().join("real");
    std::fs::create_dir(&real)?;
    let link = root.path().join("link");
    std::os::unix::fs::symlink(&real, &link)?;
    let report = install(&link, &[demo(FILES)]);
    assert_eq!(report.failed.len(), 1);
    Ok(())
}

#[test]
fn installs_nested_files_and_skips_a_current_tree() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    assert!(install_one(root.path(), demo(NESTED))?);
    assert_eq!(
        std::fs::read_to_string(root.path().join("demo/references/guide.md"))?,
        "guide"
    );
    assert!(!install_one(root.path(), demo(NESTED))?);
    Ok(())
}

#[test]
fn replaces_a_tree_with_an_unexpected_file() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    install_one(root.path(), demo(NESTED))?;
    std::fs::write(root.path().join("demo/extra.md"), "stray")?;
    assert!(install_one(root.path(), demo(NESTED))?);
    assert!(!root.path().join("demo/extra.md").exists());
    Ok(())
}

#[test]
fn replaces_a_tree_with_an_oversized_digest() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    install_one(root.path(), demo(FILES))?;
    std::fs::write(root.path().join("demo/.digest"), "x".repeat(4096))?;
    assert!(install_one(root.path(), demo(FILES))?);
    assert_eq!(
        std::fs::read_to_string(root.path().join("demo/.digest"))?,
        demo(FILES).digest()
    );
    Ok(())
}

#[test]
fn replaces_a_plain_file_at_the_bundle_path() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("demo"), "stray")?;
    assert!(install_one(root.path(), demo(FILES))?);
    assert!(root.path().join("demo/SKILL.md").is_file());
    Ok(())
}

#[cfg(unix)]
#[test]
fn removes_a_symlink_without_following_it() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    let target = root.path().join("target");
    std::fs::write(&target, "keep")?;
    let link = root.path().join("link");
    std::os::unix::fs::symlink(&target, &link)?;
    remove_path(&link)?;
    assert!(!link.exists());
    assert!(target.exists());
    Ok(())
}

#[test]
fn current_materialization_requires_every_expected_file() -> Result<(), Box<dyn std::error::Error>>
{
    let root = tempfile::tempdir()?;
    let missing = root.path().join("missing");
    assert!(!is_current_materialization(&missing, demo(NESTED)));

    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    install_one(root.path(), demo(NESTED))?;
    let dir = root.path().join("demo");
    assert!(is_current_materialization(&dir, demo(NESTED)));

    std::fs::write(dir.join("references/guide.md"), "changed")?;
    assert!(!is_current_materialization(&dir, demo(NESTED)));

    std::fs::remove_file(dir.join("references/guide.md"))?;
    assert!(!is_current_materialization(&dir, demo(NESTED)));

    std::fs::remove_dir_all(dir.join("references"))?;
    assert!(!is_current_materialization(&dir, demo(NESTED)));
    assert!(!is_current_materialization(
        &dir.join("SKILL.md"),
        demo(FILES)
    ));
    Ok(())
}

#[cfg(unix)]
#[test]
fn current_materialization_rejects_symlinks() -> Result<(), Box<dyn std::error::Error>> {
    let _lock = TEST_LOCK.lock().map_err(|_| "test lock poisoned")?;
    let root = tempfile::tempdir()?;
    install_one(root.path(), demo(FILES))?;
    let dir = root.path().join("demo");
    let outside = root.path().join("outside");
    std::fs::write(&outside, "body")?;
    std::os::unix::fs::symlink(&outside, dir.join("link.md"))?;
    assert!(!is_current_materialization(&dir, demo(FILES)));

    std::fs::remove_file(dir.join("link.md"))?;
    std::fs::remove_file(dir.join("SKILL.md"))?;
    std::os::unix::fs::symlink(&outside, dir.join("SKILL.md"))?;
    assert!(!is_current_materialization(&dir, demo(FILES)));

    let linked = root.path().join("linked");
    std::os::unix::fs::symlink(&dir, &linked)?;
    assert!(!is_current_materialization(&linked, demo(FILES)));
    Ok(())
}
