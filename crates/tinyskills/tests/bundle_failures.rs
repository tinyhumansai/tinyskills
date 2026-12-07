//! Failure paths of bundle materialization.

use std::error::Error;
use std::fs;

use tinyskills::{BundledFile, BundledSkill, install, is_current_materialization};

static SKILL: BundledFile = BundledFile {
    path: "SKILL.md",
    contents: "body",
};

static FILE_THEN_CHILD: &[BundledFile] = &[
    SKILL,
    BundledFile {
        path: "notes",
        contents: "x",
    },
    BundledFile {
        path: "notes/inner.md",
        contents: "y",
    },
];

static CHILD_THEN_FILE: &[BundledFile] = &[
    SKILL,
    BundledFile {
        path: "notes/inner.md",
        contents: "y",
    },
    BundledFile {
        path: "notes",
        contents: "x",
    },
];

static PLAIN: &[BundledFile] = &[SKILL];

#[test]
fn a_file_blocking_a_nested_path_fails_only_that_bundle() -> Result<(), Box<dyn Error>> {
    let root = tempfile::tempdir()?;
    let report = install(
        root.path(),
        &[
            BundledSkill {
                dir_name: "blocked",
                files: FILE_THEN_CHILD,
            },
            BundledSkill {
                dir_name: "fine",
                files: PLAIN,
            },
        ],
    );
    assert_eq!(report.written, vec!["fine".to_owned()]);
    assert_eq!(report.failed.len(), 1);
    let (name, message) = &report.failed[0];
    assert_eq!(name, "blocked");
    assert!(message.starts_with("failed to create"), "{message}");
    assert!(!root.path().join("blocked").exists());
    Ok(())
}

#[test]
fn a_directory_blocking_a_file_path_fails_the_write() -> Result<(), Box<dyn Error>> {
    let root = tempfile::tempdir()?;
    let report = install(
        root.path(),
        &[BundledSkill {
            dir_name: "blocked",
            files: CHILD_THEN_FILE,
        }],
    );
    assert_eq!(report.written, Vec::<String>::new());
    assert_eq!(report.failed.len(), 1);
    assert!(
        report.failed[0].1.starts_with("failed to write"),
        "{}",
        report.failed[0].1
    );
    assert!(!root.path().join("blocked").exists());
    Ok(())
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn set_mode(path: &Path, mode: u32) -> std::io::Result<()> {
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
    }

    fn lockable(path: &Path) -> bool {
        fs::read_dir(path).is_err()
    }

    #[test]
    fn an_unreadable_extra_directory_is_not_a_current_materialization() -> Result<(), Box<dyn Error>>
    {
        let root = tempfile::tempdir()?;
        let bundle = BundledSkill {
            dir_name: "demo",
            files: PLAIN,
        };
        assert_eq!(install(root.path(), &[bundle]).written, vec!["demo"]);
        let dir = root.path().join("demo");
        assert!(is_current_materialization(&dir, bundle));

        let hidden = dir.join("hidden");
        fs::create_dir(&hidden)?;
        set_mode(&hidden, 0o000)?;
        let unreadable = lockable(&hidden);
        let current = is_current_materialization(&dir, bundle);
        set_mode(&hidden, 0o755)?;
        if unreadable {
            assert!(!current);
        }
        Ok(())
    }

    #[test]
    fn a_stale_copy_that_cannot_be_removed_is_reported_after_the_new_one_lands()
    -> Result<(), Box<dyn Error>> {
        let root = tempfile::tempdir()?;
        let stale = root.path().join("demo");
        let locked = stale.join("locked");
        fs::create_dir_all(&locked)?;
        fs::write(locked.join("old"), "old")?;
        set_mode(&locked, 0o000)?;
        let unreadable = lockable(&locked);

        let report = install(
            root.path(),
            &[BundledSkill {
                dir_name: "demo",
                files: PLAIN,
            }],
        );

        for entry in fs::read_dir(root.path())? {
            let path = entry?.path();
            let nested = path.join("locked");
            if nested.exists() {
                set_mode(&nested, 0o755)?;
            }
        }
        if !unreadable {
            return Ok(());
        }
        assert_eq!(report.written, Vec::<String>::new());
        assert_eq!(report.failed.len(), 1);
        assert!(
            report.failed[0]
                .1
                .starts_with("failed to remove old bundle"),
            "{}",
            report.failed[0].1
        );
        assert_eq!(fs::read_to_string(stale.join("SKILL.md"))?, "body");
        Ok(())
    }
}
