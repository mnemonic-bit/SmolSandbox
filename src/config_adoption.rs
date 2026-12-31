use crate::{
    config::{profile_from_marker, Profile},
    platform,
    template_history::{classify, TemplateMatch},
};
use anyhow::{bail, Context, Result};
use fs2::FileExt;
use std::{
    fs::{self, File, Metadata},
    io::{self, BufRead, IsTerminal, Read, Seek, Write},
    path::{Path, PathBuf},
};
use tempfile::{Builder, NamedTempFile};

pub(crate) fn update(path: &Path) -> Result<()> {
    let selected = Snapshot::read(path)?;
    let profile = match classify(&selected.bytes) {
        TemplateMatch::Current(profile) => {
            println!("{} is current for {}.", path.display(), profile.id());
            return Ok(());
        }
        TemplateMatch::Historical(profile) => profile,
        TemplateMatch::Unknown => bail!(
            "The bytes in {} do not match a shipped template. Use smolsbx reset-config to restore shipped defaults.",
            path.display()
        ),
    };
    println!(
        "Updating {} to the shipped {} template.",
        path.display(),
        profile.id()
    );
    selected.show_link_target()?;
    let replacement = selected.stage_replacement(profile.template().as_bytes())?;
    selected.publish(replacement, None)?;
    println!("Updated {} for {}.", path.display(), profile.id());
    show_lifecycle_effect();
    Ok(())
}

pub(crate) fn reset(path: &Path, profile: Profile) -> Result<()> {
    let selected = Snapshot::read(path)?;
    let previous = match classify(&selected.bytes) {
        TemplateMatch::Current(profile) | TemplateMatch::Historical(profile) => Some(profile),
        TemplateMatch::Unknown => std::str::from_utf8(&selected.bytes)
            .ok()
            .and_then(|text| profile_from_marker(path, text).ok()),
    };
    println!(
        "Reset {} to the shipped {} template.",
        path.display(),
        profile.id()
    );
    selected.show_link_target()?;
    if let Some(previous) = previous.filter(|&previous| previous != profile) {
        println!("Switch harness from {} to {}.", previous.id(), profile.id());
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let interactive = stdin.is_terminal() && stdout.is_terminal();
    #[cfg(all(windows, feature = "test-adapter"))]
    let interactive = interactive
        || std::env::var_os("SMOLSBX_TEST_RESET_ALLOW_PIPE").is_some_and(|value| value == "1");
    if !interactive {
        bail!("reset-config requires an interactive terminal for confirmation");
    }
    if !confirm(&mut stdin.lock(), &mut stdout.lock())? {
        println!("Reset cancelled.");
        return Ok(());
    }
    let template = profile.template().as_bytes();
    let changed = selected.bytes != template;
    let replacement = selected.stage_replacement(template)?;
    let backup = selected.stage_backup()?;
    selected.publish(replacement, Some(backup))?;
    println!("Reset {} for {}.", path.display(), profile.id());
    if changed {
        show_lifecycle_effect();
    }
    Ok(())
}

fn confirm(input: &mut impl BufRead, output: &mut impl Write) -> Result<bool> {
    write!(
        output,
        "Replace this definition with the shipped template? [y/N] "
    )?;
    output.flush()?;
    let mut answer = Vec::new();
    input
        .read_until(b'\n', &mut answer)
        .context("cannot read reset confirmation")?;
    Ok(answer.ends_with(b"\n")
        && (answer.trim_ascii().eq_ignore_ascii_case(b"y")
            || answer.trim_ascii().eq_ignore_ascii_case(b"yes")))
}

fn show_lifecycle_effect() {
    println!("The new definition bytes select a new base on the next build or start.");
    println!("An existing workspace machine may require explicit stale replacement with smolsbx repair --replace-stale.");
}

struct Snapshot<'a> {
    path: &'a Path,
    target: PathBuf,
    file: File,
    metadata: Metadata,
    bytes: Vec<u8>,
}

impl<'a> Snapshot<'a> {
    fn read(path: &'a Path) -> Result<Self> {
        Self::read_file(path)
            .with_context(|| format!("cannot read selected Smolfile {}", path.display()))
    }

    fn read_file(path: &'a Path) -> Result<Self> {
        let target = fs::canonicalize(path)?;
        if !fs::metadata(&target)?.is_file() {
            bail!("the selected path must resolve to a regular file");
        }
        let mut file = File::open(&target)?;
        let metadata = file.metadata()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        if !same_file_state(&metadata, &file.metadata()?) {
            bail!("the selected file changed while it was read");
        }
        Ok(Self {
            path,
            target,
            file,
            metadata,
            bytes,
        })
    }

    fn show_link_target(&self) -> Result<()> {
        if fs::symlink_metadata(self.path)?.is_symlink() {
            println!("Resolved definition target is {}.", self.target.display());
        }
        Ok(())
    }

    fn directory(&self) -> Result<&Path> {
        self.target
            .parent()
            .context("selected Smolfile has no parent directory")
    }

    fn stage_replacement(&self, bytes: &[u8]) -> Result<NamedTempFile> {
        let stage = || -> Result<NamedTempFile> {
            #[cfg(not(windows))]
            let mut temporary = NamedTempFile::new_in(self.directory()?)?;
            #[cfg(windows)]
            let mut temporary = Builder::new().make_in(self.directory()?, |path| {
                // Stage an ordinary file for publication through std::fs::rename.
                fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(path)
            })?;
            platform::set_private(temporary.path(), false)?;
            temporary.write_all(bytes)?;
            #[cfg(unix)]
            temporary
                .as_file()
                .set_permissions(self.metadata.permissions())?;
            temporary.as_file().sync_all()?;
            Ok(temporary)
        };
        stage().with_context(|| format!("cannot prepare replacement for {}", self.path.display()))
    }

    fn stage_backup(&self) -> Result<NamedTempFile> {
        let stage = || -> Result<NamedTempFile> {
            let mut temporary = Builder::new()
                .prefix(".smolsbx-config-backup-")
                .suffix(".tmp")
                .rand_bytes(12)
                .tempfile_in(self.directory()?)?;
            platform::set_private(temporary.path(), false)?;
            temporary.write_all(&self.bytes)?;
            temporary.as_file().sync_all()?;
            Ok(temporary)
        };
        stage().with_context(|| format!("cannot prepare a backup for {}", self.path.display()))
    }

    fn publish(self, replacement: NamedTempFile, backup: Option<NamedTempFile>) -> Result<()> {
        FileExt::try_lock_exclusive(&self.file).with_context(|| {
            format!(
                "cannot lock selected Smolfile {} for replacement",
                self.path.display()
            )
        })?;
        if let Some(backup) = backup {
            self.recheck()?;
            let backup_path = backup.path().with_extension("smlbx");
            backup
                .persist_noclobber(&backup_path)
                .map_err(|error| error.error)
                .with_context(|| format!("cannot publish backup {}", backup_path.display()))?;
            println!("Saved backup to {}.", backup_path.display());
            platform::sync_directory(self.directory()?)
                .and_then(|()| self.publish_replacement(replacement))
                .with_context(|| format!("backup is at {}", backup_path.display()))
        } else {
            self.publish_replacement(replacement)
        }
    }

    fn publish_replacement(self, replacement: NamedTempFile) -> Result<()> {
        let path = self.path;
        let directory = self.directory()?.to_owned();
        let mut replacement = replacement.into_temp_path();
        self.recheck()?;
        let renamed = fs::rename(&replacement, &self.target);
        #[cfg(windows)]
        let renamed = self.retry_windows_rename(&replacement, renamed);
        #[cfg(not(windows))]
        let renamed = renamed.map_err(anyhow::Error::from);
        renamed.with_context(|| format!("cannot replace {}", path.display()))?;
        replacement.disable_cleanup(true);
        platform::sync_directory(&directory)
            .with_context(|| format!("replaced {} but cannot sync its directory", path.display()))
    }

    #[cfg(windows)]
    fn retry_windows_rename(self, replacement: &Path, renamed: io::Result<()>) -> Result<()> {
        const ERROR_ACCESS_DENIED: i32 = 5;
        const ERROR_SHARING_VIOLATION: i32 = 32;
        let Err(error) = renamed else {
            return Ok(());
        };
        if !matches!(
            error.raw_os_error(),
            Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION)
        ) {
            return Err(error.into());
        }
        // Windows filesystems that require a closed destination cannot keep the
        // snapshot lock through publication. Verify the live file before retrying.
        let id = windows_file_id(&self.file)?;
        drop(self.file);
        let current = Self::read(self.path)?;
        if current.target != self.target
            || current.bytes != self.bytes
            || !same_file_state(&self.metadata, &current.metadata)
            || windows_file_id(&current.file)? != id
        {
            bail!("the selected file changed since it was read");
        }
        current.check_path_state()?;
        drop(current);
        fs::rename(replacement, &self.target)?;
        Ok(())
    }

    fn recheck(&self) -> Result<()> {
        let verify = || -> Result<()> {
            self.check_path_state()?;
            let mut file = &self.file;
            let mut current = Vec::new();
            file.rewind()?;
            file.read_to_end(&mut current)?;
            if current != self.bytes || !same_file_state(&self.metadata, &file.metadata()?) {
                bail!("the selected file changed since it was read");
            }
            self.check_path_state()
        };
        verify()
            .with_context(|| format!("cannot verify {} before replacement", self.path.display()))
    }

    fn check_path_state(&self) -> Result<()> {
        let target = fs::canonicalize(self.path)?;
        if target != self.target || !same_file_state(&self.metadata, &fs::metadata(&target)?) {
            bail!("the selected file changed since it was read");
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;

            const FILE_READ_ATTRIBUTES: u32 = 0x80;
            let current = fs::OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES)
                .open(target)?;
            if windows_file_id(&self.file)? != windows_file_id(&current)? {
                bail!("the selected file changed since it was read");
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
#[derive(PartialEq, Eq)]
#[repr(C)]
struct WindowsFileId {
    volume_serial_number: u64,
    file_id: [u8; 16],
}

#[cfg(windows)]
fn windows_file_id(file: &File) -> io::Result<WindowsFileId> {
    use std::{ffi::c_void, mem::MaybeUninit, os::windows::io::AsRawHandle};

    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandleEx(
            file: *mut c_void,
            information_class: i32,
            information: *mut WindowsFileId,
            buffer_size: u32,
        ) -> i32;
    }
    const FILE_ID_INFO_CLASS: i32 = 0x12;
    let mut id = MaybeUninit::<WindowsFileId>::uninit();
    // FileIdInfo writes a FILE_ID_INFO value to the aligned output buffer.
    let result = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FILE_ID_INFO_CLASS,
            id.as_mut_ptr(),
            size_of::<WindowsFileId>() as u32,
        )
    };
    if result == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(unsafe { id.assume_init() })
}

fn same_file_state(original: &Metadata, current: &Metadata) -> bool {
    if !current.is_file()
        || original.len() != current.len()
        || original.modified().ok() != current.modified().ok()
        || original.permissions() != current.permissions()
    {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        original.dev() == current.dev()
            && original.ino() == current.ino()
            && original.ctime() == current.ctime()
            && original.ctime_nsec() == current.ctime_nsec()
    }
    #[cfg(not(unix))]
    {
        original.created().ok() == current.created().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_confirmation_accepts_only_affirmative_answers() {
        for (answer, expected) in [
            (&b"y\n"[..], true),
            (b"yes\r\n", true),
            (b"\n", false),
            (b"no\n", false),
            (b"yes", false),
            (b"\xff\n", false),
            (b"", false),
        ] {
            let mut output = Vec::new();
            assert_eq!(confirm(&mut &*answer, &mut output).unwrap(), expected);
            assert_eq!(
                output,
                b"Replace this definition with the shipped template? [y/N] "
            );
        }
    }

    #[test]
    fn backup_publication_failure_preserves_both_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("user.smlbx");
        fs::write(&path, b"definition").unwrap();
        let selected = Snapshot::read(&path).unwrap();
        let replacement = selected.stage_replacement(b"replacement").unwrap();
        let backup = selected.stage_backup().unwrap();
        let existing = backup.path().with_extension("smlbx");
        fs::write(&existing, b"existing backup").unwrap();
        let error = selected
            .publish(replacement, Some(backup))
            .unwrap_err()
            .to_string();
        assert!(error.contains("cannot publish backup"), "{error}");
        assert_eq!(fs::read(path).unwrap(), b"definition");
        assert_eq!(fs::read(existing).unwrap(), b"existing backup");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
    }

    #[test]
    fn confirmed_reset_refuses_a_changed_definition_before_publishing_backup() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("user.smlbx");
        fs::write(&path, b"first").unwrap();
        let selected = Snapshot::read(&path).unwrap();
        fs::write(&path, b"other").unwrap();
        let replacement = selected.stage_replacement(b"replacement").unwrap();
        let backup = selected.stage_backup().unwrap();
        let error = format!(
            "{:#}",
            selected.publish(replacement, Some(backup)).unwrap_err()
        );
        assert!(error.contains("changed since it was read"), "{error}");
        assert_eq!(fs::read(path).unwrap(), b"other");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn concurrent_replacement_refuses_contention_and_a_stale_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("user.smlbx");
        fs::write(&path, b"definition").unwrap();
        let first = Snapshot::read(&path).unwrap();
        let contender = Snapshot::read(&path).unwrap();
        let stale = Snapshot::read(&path).unwrap();
        FileExt::try_lock_exclusive(&first.file).unwrap();

        let replacement = contender
            .stage_replacement(b"contending replacement")
            .unwrap();
        let error = contender
            .publish(replacement, None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("cannot lock selected Smolfile"), "{error}");
        FileExt::unlock(&first.file).unwrap();

        let replacement = first.stage_replacement(b"first replacement").unwrap();
        first.publish(replacement, None).unwrap();
        let replacement = stale.stage_replacement(b"stale replacement").unwrap();
        let error = format!("{:#}", stale.publish(replacement, None).unwrap_err());
        assert!(error.contains("cannot verify"), "{error}");
        assert_eq!(fs::read(path).unwrap(), b"first replacement");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn replacement_failure_preserves_the_definition_and_reports_the_backup() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("user.smlbx");
        fs::write(&path, b"definition").unwrap();
        let selected = Snapshot::read(&path).unwrap();
        let replacement = selected.stage_replacement(b"replacement").unwrap();
        fs::remove_file(replacement.path()).unwrap();
        let backup = selected.stage_backup().unwrap();
        let backup_path = backup.path().with_extension("smlbx");
        let error = format!(
            "{:#}",
            selected.publish(replacement, Some(backup)).unwrap_err()
        );
        assert!(error.contains("cannot replace"), "{error}");
        assert!(error.contains(&*backup_path.to_string_lossy()), "{error}");
        assert_eq!(fs::read(path).unwrap(), b"definition");
        assert_eq!(fs::read(backup_path).unwrap(), b"definition");
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
    }

    #[cfg(windows)]
    #[test]
    fn windows_replacement_retries_a_sharing_violation() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("user.smlbx");
        fs::write(&path, b"definition").unwrap();
        let selected = Snapshot::read(&path).unwrap();
        FileExt::try_lock_exclusive(&selected.file).unwrap();
        let replacement = selected
            .stage_replacement(b"replacement")
            .unwrap()
            .into_temp_path();
        selected
            .retry_windows_rename(&replacement, Err(io::Error::from_raw_os_error(32)))
            .unwrap();
        assert_eq!(fs::read(path).unwrap(), b"replacement");
    }

    #[cfg(unix)]
    #[test]
    fn replacement_follows_symlinks_and_detects_retargeting() {
        use std::os::unix::fs::symlink;

        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("user.smlbx");
        let target = directory.path().join("actual.smlbx");
        let other = directory.path().join("another.smlbx");
        fs::write(&target, b"definition").unwrap();
        fs::write(&other, b"replacement target").unwrap();
        symlink(&target, &path).unwrap();

        let selected = Snapshot::read(&path).unwrap();
        let replacement = selected.stage_replacement(b"replacement").unwrap();
        selected.publish(replacement, None).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"replacement");
        assert!(path.is_symlink());

        let selected = Snapshot::read(&path).unwrap();
        let replacement = selected.stage_replacement(b"another replacement").unwrap();
        fs::remove_file(&path).unwrap();
        symlink(&other, &path).unwrap();
        assert!(selected.publish(replacement, None).is_err());
        assert_eq!(fs::read(target).unwrap(), b"replacement");
        assert_eq!(fs::read(other).unwrap(), b"replacement target");
    }
}
