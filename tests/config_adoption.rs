use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

const HISTORICAL: &[u8] = include_bytes!("data/template-history/codex-v0.13.0.smlbx");
const CURRENT: &[u8] = include_bytes!("../templates/codex.smlbx");

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
    invocation: PathBuf,
    home: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        #[cfg(windows)]
        let root = {
            let path = root.to_str().unwrap();
            if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
                PathBuf::from(format!(r"\\{unc}"))
            } else {
                PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(path))
            }
        };
        let invocation = root.join("invocation with spaces");
        let home = root.join("home");
        fs::create_dir(&invocation).unwrap();
        fs::create_dir(&home).unwrap();
        Self {
            _temp: temp,
            root,
            invocation,
            home,
        }
    }

    fn offline(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_smolsbx"));
        command
            .current_dir(&self.invocation)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("SMOLVM_TEST_HOME", &self.home)
            .env_remove("SMOLSBX_TEST_RESET_ALLOW_PIPE")
            .env_remove("BASE_SMOLFILE")
            .env_remove("ARTIFACTS_DIR")
            .env_remove("STATE_ROOT")
            .env_remove("CODEX_HOME_DIR")
            .env_remove("OPENAI_API_KEY")
            .env("SMOLVM_BIN", self.root.join("missing-smolvm"))
            .env("PATH", "")
            .env("SMOLVM_TEST_LOG", self.root.join("calls.log"));
        command
    }

    #[cfg(feature = "test-adapter")]
    fn lifecycle(&self) -> Command {
        let mut command = self.offline();
        command
            .env("SMOLVM_BIN", env!("CARGO_BIN_EXE_smolvm-test-double"))
            .env("SMOLVM_TEST_VERSION", SMOLVM_VERSION)
            .env("SMOLVM_TEST_ARGV_LOG", self.root.join("argv.jsonl"))
            .env(
                "SMOLVM_TEST_INVENTORY_FILE",
                self.root.join("inventory.json"),
            )
            .env("SMOLVM_TEST_ALLOW_CREATE", "1")
            .env("SMOLVM_TEST_ALLOW_LIFECYCLE", "1")
            .env("SMOLVM_TEST_ALLOW_CLEANUP", "1");
        command
    }

    fn assert_no_lifecycle(&self) {
        assert!(!self.root.join("calls.log").exists());
        assert!(!self.home.join(".smolsandbox/locks").exists());
        assert!(!self.home.join(".smolsandbox/artifacts").exists());
        assert!(!self.home.join(".smolsandbox/state").exists());
    }
}

fn write_definition(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn entries(directory: &Path) -> BTreeSet<PathBuf> {
    fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_ok(output: &Output) {
    assert!(
        output.status.success(),
        "status {}\nstdout {}\nstderr {}",
        output.status,
        stdout(output),
        stderr(output)
    );
}

#[test]
fn create_config_file_alias_matches_smolfile() {
    let fixture = Fixture::new();
    let path = fixture.invocation.join("selected file.smlbx");
    let create = |flag| {
        fixture
            .offline()
            .args(["create-config", "--harness", "codex", flag])
            .arg(&path)
            .output()
            .unwrap()
    };

    let canonical = create("--smolfile");
    assert_ok(&canonical);
    assert_eq!(fs::read(&path).unwrap(), CURRENT);
    fs::remove_file(&path).unwrap();

    let alias = create("--file");
    assert_ok(&alias);
    assert_eq!(alias.stdout, canonical.stdout);
    assert_eq!(alias.stderr, canonical.stderr);
    assert_eq!(fs::read(&path).unwrap(), CURRENT);
    assert_eq!(entries(&fixture.invocation), BTreeSet::from([path]));
    fixture.assert_no_lifecycle();
}

#[test]
fn t3code_template_is_current_offline() {
    let fixture = Fixture::new();
    let path = fixture.invocation.join("t3code.smlbx");
    let create = fixture
        .offline()
        .args(["create-config", "--harness", "t3code", "--smolfile"])
        .arg(&path)
        .output()
        .unwrap();
    assert_ok(&create);
    let bytes = include_bytes!("../templates/t3code.smlbx");
    assert_eq!(fs::read(&path).unwrap(), bytes);
    let update = fixture
        .offline()
        .args(["update-config", "--smolfile"])
        .arg(&path)
        .output()
        .unwrap();
    assert_ok(&update);
    assert!(stdout(&update).contains("current"));
    assert_eq!(fs::read(&path).unwrap(), bytes);
    fixture.assert_no_lifecycle();
}

#[test]
fn update_adopts_historical_bytes_and_leaves_current_or_unknown_bytes_untouched_offline() {
    use std::time::{Duration, UNIX_EPOCH};

    let fixture = Fixture::new();
    let path = fixture.invocation.join("codex selected.smlbx");
    let update = || {
        fixture
            .offline()
            .args(["update-config", "--smolfile"])
            .arg(&path)
            .output()
            .unwrap()
    };
    write_definition(&path, HISTORICAL);
    let original_entries = entries(&fixture.invocation);
    let result = update();
    assert_ok(&result);
    let report = stdout(&result);
    assert!(report.contains(path.to_str().unwrap()));
    assert!(report.to_ascii_lowercase().contains("codex"));
    assert!(report.contains("new base"));
    assert!(report.contains("stale"));
    assert_eq!(fs::read(&path).unwrap(), CURRENT);
    assert_eq!(entries(&fixture.invocation), original_entries);

    let create = fixture
        .offline()
        .args(["create-config", "--harness", "hermes", "--smolfile"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(!create.status.success());
    assert_eq!(fs::read(&path).unwrap(), CURRENT);

    let mut unknown = CURRENT.to_vec();
    unknown.extend_from_slice(b"\n# User settings\n");
    for (bytes, expected_success, expected_message) in [
        (CURRENT, true, "current"),
        (unknown.as_slice(), false, "reset-config"),
    ] {
        write_definition(&path, bytes);
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_times(
            fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000_000)),
        )
        .unwrap();
        let modified = file.metadata().unwrap().modified().unwrap();
        drop(file);
        let result = update();
        assert_eq!(result.status.success(), expected_success, "{result:?}");
        assert!(format!("{}{}", stdout(&result), stderr(&result)).contains(expected_message));
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(entries(&fixture.invocation), original_entries);
    }
    fixture.assert_no_lifecycle();
}

#[cfg(target_os = "linux")]
#[test]
fn update_accepts_an_explicit_path_with_non_utf8_bytes() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let fixture = Fixture::new();
    let selected = fixture
        .invocation
        .join(OsStr::from_bytes(b"selected \xff.smlbx"));
    write_definition(&selected, HISTORICAL);
    let output = fixture
        .offline()
        .args(["update-config", "--smolfile"])
        .arg(&selected)
        .output()
        .unwrap();
    assert_ok(&output);
    assert_eq!(fs::read(selected).unwrap(), CURRENT);
    fixture.assert_no_lifecycle();
}

#[test]
fn reset_refuses_missing_or_invalid_harness_and_piped_affirmative_input() {
    use std::io::Write;

    let fixture = Fixture::new();
    let path = fixture.invocation.join("selected.smlbx");
    write_definition(&path, b"local definition bytes\n");
    let files = entries(&fixture.invocation);
    for extra in [&[][..], &["--harness", "other"]] {
        let result = fixture
            .offline()
            .args(["reset-config", "--smolfile"])
            .arg(&path)
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        assert!(stderr(&result).contains("--harness"));
    }
    let mut command = fixture.offline();
    #[cfg(all(windows, not(feature = "test-adapter")))]
    command.env("SMOLSBX_TEST_RESET_ALLOW_PIPE", "1");
    let mut child = command
        .args(["reset-config", "--harness", "claude", "--smolfile"])
        .arg(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Err(error) = child.stdin.take().unwrap().write_all(b"y\n") {
        assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
    }
    let result = child.wait_with_output().unwrap();
    assert!(!result.status.success(), "{result:?}");
    assert!(stderr(&result).contains("interactive"));
    assert_eq!(fs::read(&path).unwrap(), b"local definition bytes\n");
    assert_eq!(entries(&fixture.invocation), files);
    fixture.assert_no_lifecycle();
}

#[cfg(any(unix, feature = "test-adapter"))]
fn check_selection(operation: &str, mut approve: impl FnMut(Command) -> Output) {
    let fixture = Fixture::new();
    let repo = fixture.root.join("repository");
    let workspace = repo.join("workspace");
    let home_config = fixture.home.join(".smolsandbox");
    let repo_config = repo.join(".smolsandbox");
    fs::create_dir_all(&workspace).unwrap();
    fs::create_dir(repo.join(".git")).unwrap();

    let home_default = home_config.join("default.smlbx");
    let repo_default = repo_config.join("default.smlbx");
    let home_named = home_config.join("named.smlbx");
    let repo_named = repo_config.join("named.smlbx");
    let home_only = home_config.join("home-only.smlbx");
    let env_path = fixture.invocation.join("named.smlbx");
    let relative = fixture.invocation.join("config").join("local file.smlbx");
    let other_relative = workspace.join("config").join("local file.smlbx");
    let choices = [
        &home_default,
        &repo_default,
        &home_named,
        &repo_named,
        &home_only,
        &env_path,
        &relative,
        &other_relative,
    ];
    let command = || {
        let mut command = fixture.offline();
        command.arg(operation);
        if operation == "reset-config" {
            command.args(["--harness", "codex"]);
        }
        command
    };
    let selection_prefix = if operation == "reset-config" {
        "Reset "
    } else {
        "Updating "
    };
    let mut verify = |command, selected: &Path| {
        for candidate in choices {
            write_definition(candidate, HISTORICAL);
        }
        let result = approve(command);
        assert_ok(&result);
        let report = stdout(&result);
        let reported_path = report.lines().find_map(|line| {
            line.strip_prefix(selection_prefix)?
                .strip_suffix(" to the shipped codex template.")
                .map(Path::new)
        });
        assert_eq!(
            reported_path,
            Some(selected),
            "Expected selected path {selected:?} in command output {report:?}"
        );
        for candidate in choices {
            let expected = if candidate == selected {
                CURRENT
            } else {
                HISTORICAL
            };
            assert_eq!(fs::read(candidate).unwrap(), expected, "{candidate:?}");
        }
    };

    verify(command(), &home_default);
    let mut repo_invocation = command();
    repo_invocation
        .current_dir(&workspace)
        .env("BASE_SMOLFILE", "");
    verify(repo_invocation, &repo_default);
    let mut workspace_argument = command();
    workspace_argument.arg(&workspace);
    verify(workspace_argument, &repo_default);
    let mut named = command();
    named
        .env("BASE_SMOLFILE", "named.smlbx")
        .args(["--smolfile", "named.smlbx"])
        .arg(&workspace);
    verify(named, &repo_named);
    let mut named_home = command();
    named_home
        .args(["--smolfile", "home-only.smlbx"])
        .arg(&workspace);
    verify(named_home, &home_only);
    for value in ["named.smlbx", "./named.smlbx"] {
        let mut env_relative = command();
        env_relative.env("BASE_SMOLFILE", value).arg(&workspace);
        verify(env_relative, &env_path);
    }
    let mut explicit_relative = command();
    explicit_relative
        .env("BASE_SMOLFILE", "named.smlbx")
        .args(["--smolfile", "config/local file.smlbx"])
        .arg(&workspace);
    verify(explicit_relative, &relative);

    let mut missing = command();
    missing
        .env("BASE_SMOLFILE", "named.smlbx")
        .args(["--smolfile", "missing.smlbx"])
        .arg(&workspace);
    let result = missing.output().unwrap();
    assert!(!result.status.success());
    assert!(stderr(&result).contains("missing.smlbx"));
    for parent in [&repo_config, &home_config, &fixture.invocation] {
        assert!(!parent.join("missing.smlbx").exists());
    }

    fs::remove_file(&repo_named).unwrap();
    fs::create_dir(&repo_named).unwrap();
    let result = command()
        .args(["--smolfile", "named.smlbx"])
        .arg(&workspace)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(stderr(&result).contains(repo_named.to_str().unwrap()));
    assert!(repo_named.is_dir());
    for candidate in choices.into_iter().filter(|path| **path != repo_named) {
        let expected = if candidate == &relative {
            CURRENT
        } else {
            HISTORICAL
        };
        assert_eq!(fs::read(candidate).unwrap(), expected);
    }
    fixture.assert_no_lifecycle();
}

#[cfg(any(unix, feature = "test-adapter"))]
#[test]
fn update_uses_start_selection_precedence() {
    check_selection("update-config", |mut command| command.output().unwrap());
}

#[cfg(any(unix, all(windows, feature = "test-adapter")))]
mod terminal {
    use super::*;
    use std::io::Write;
    #[cfg(unix)]
    use std::{
        io::{self, Read},
        os::fd::{AsRawFd, FromRawFd},
        ptr,
    };

    const PROMPT: &str = "Replace this definition with the shipped template? [y/N]";

    #[cfg(unix)]
    fn open_terminal() -> (fs::File, fs::File) {
        let mut master = -1;
        let mut slave = -1;
        // openpty initializes two owned descriptors when it succeeds.
        let status = unsafe {
            libc::openpty(
                &mut master,
                &mut slave,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        assert_eq!(status, 0, "openpty failed: {}", io::Error::last_os_error());
        let files = unsafe { (fs::File::from_raw_fd(master), fs::File::from_raw_fd(slave)) };
        for file in [&files.0, &files.1] {
            let status = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
            assert_eq!(status, 0, "fcntl failed: {}", io::Error::last_os_error());
        }
        files
    }

    #[cfg(unix)]
    pub(super) fn confirm(mut command: Command, answer: &[u8]) -> Output {
        let (mut terminal, slave) = open_terminal();
        let mut child = command
            .stdin(Stdio::from(slave.try_clone().unwrap()))
            .stdout(Stdio::from(slave.try_clone().unwrap()))
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(command);
        let mut shown = Vec::new();
        let mut buffer = [0; 2048];
        while !String::from_utf8_lossy(&shown).contains(PROMPT) {
            let mut fd = libc::pollfd {
                fd: terminal.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            let ready = unsafe { libc::poll(&mut fd, 1, 10_000) };
            if ready <= 0 || fd.revents & libc::POLLIN == 0 {
                let _ = child.kill();
                let output = child.wait_with_output().unwrap();
                panic!("Reset prompt was unavailable. Output {shown:?} {output:?}");
            }
            let count = terminal.read(&mut buffer).unwrap();
            assert!(count > 0, "Reset exited before displaying the prompt.");
            shown.extend_from_slice(&buffer[..count]);
        }
        terminal.write_all(answer).unwrap();
        let mut output = child.wait_with_output().unwrap();
        // macOS can discard unread output when the last slave descriptor closes.
        let fd = terminal.as_raw_fd();
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        assert_ne!(flags, -1, "F_GETFL failed: {}", io::Error::last_os_error());
        let status = unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) };
        assert_eq!(status, 0, "F_SETFL failed: {}", io::Error::last_os_error());
        let result = terminal.read_to_end(&mut shown);
        if let Err(error) = result {
            assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
        }
        drop(slave);
        output.stdout = shown;
        output
    }

    #[cfg(windows)]
    pub(super) fn confirm(mut command: Command, answer: &[u8]) -> Output {
        let mut child = command
            .env("SMOLSBX_TEST_RESET_ALLOW_PIPE", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(answer).unwrap();
        child.wait_with_output().unwrap()
    }

    #[test]
    fn reset_adopts_t3code_offline_and_preserves_backup() {
        let fixture = Fixture::new();
        let path = fixture.invocation.join("selected.smlbx");
        write_definition(&path, CURRENT);
        let before = entries(&fixture.invocation);
        let mut command = fixture.offline();
        command
            .args(["reset-config", "--harness", "t3code", "--smolfile"])
            .arg(&path);
        let output = confirm(command, b"yes\n");
        assert_ok(&output);
        assert_eq!(
            fs::read(&path).unwrap(),
            include_bytes!("../templates/t3code.smlbx")
        );
        let after = entries(&fixture.invocation);
        let backups = after.difference(&before).collect::<Vec<_>>();
        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(backups[0]).unwrap(), CURRENT);
        fixture.assert_no_lifecycle();
    }

    #[test]
    fn reset_uses_start_selection_precedence() {
        check_selection("reset-config", |command| confirm(command, b"yes\n"));
    }

    #[test]
    fn reset_cancels_without_writes_and_backs_up_exact_bytes_after_terminal_confirmation() {
        let fixture = Fixture::new();
        let selected = fixture.invocation.join("selected file.smlbx");
        let existing = fixture.invocation.join(".smolsbx-config-backup-existing");
        write_definition(&existing, b"existing backup");
        write_definition(&selected, CURRENT);
        let original_files = entries(&fixture.invocation);
        let reset = || {
            let mut command = fixture.offline();
            command
                .args(["reset-config", "--harness", "hermes", "--smolfile"])
                .arg(&selected);
            command
        };
        for answer in [b"\n".as_slice(), b"no\n", b"\x04"] {
            let result = confirm(reset(), answer);
            assert_ok(&result);
            let report = stdout(&result);
            let plan = report.split_once(PROMPT).unwrap().0;
            assert!(plan.contains(selected.to_str().unwrap()));
            assert!(plan.to_ascii_lowercase().contains("codex"));
            assert!(plan.to_ascii_lowercase().contains("hermes"));
            assert_eq!(fs::read(&selected).unwrap(), CURRENT);
            assert_eq!(fs::read(&existing).unwrap(), b"existing backup");
            assert_eq!(entries(&fixture.invocation), original_files);
        }

        let target = include_bytes!("../templates/hermes.smlbx");
        for original in [CURRENT, b"# codex-sandbox-harness: unusable\r\n\xff\x00"] {
            write_definition(&selected, original);
            let before = entries(&fixture.invocation);
            let result = confirm(reset(), b"y\n");
            assert_ok(&result);
            let after = entries(&fixture.invocation);
            let backups: Vec<_> = after.difference(&before).collect();
            assert_eq!(backups.len(), 1);
            assert_eq!(fs::read(backups[0]).unwrap(), original);
            let report = stdout(&result);
            let backup_path = report
                .split_once("Saved backup to ")
                .and_then(|(_, rest)| rest.lines().next())
                .and_then(|line| line.strip_suffix('.'))
                .and_then(|path| fs::canonicalize(path).ok());
            assert_eq!(
                backup_path,
                Some(fs::canonicalize(backups[0]).unwrap()),
                "Expected backup path {:?} in terminal output {report:?}",
                backups[0]
            );
            assert!(report.contains("new base"));
            assert!(report.contains("stale"));
            assert_eq!(fs::read(&selected).unwrap(), target);
            assert_eq!(fs::read(&existing).unwrap(), b"existing backup");
        }
        fixture.assert_no_lifecycle();
    }
}

#[cfg(feature = "test-adapter")]
const SMOLVM_VERSION: &str = "smolvm test 1.19.2";

#[cfg(feature = "test-adapter")]
mod lifecycle {
    use super::*;
    use serde_json::Value;
    use sha2::{Digest, Sha256};

    fn digest(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn base_id(bytes: &[u8]) -> String {
        let mut input = format!("{SMOLVM_VERSION}\n").into_bytes();
        input.extend_from_slice(bytes);
        digest(&input)[..12].to_owned()
    }

    fn run(fixture: &Fixture, operation: &str, path: &Path) -> Output {
        fixture
            .lifecycle()
            .args([operation, "--smolfile"])
            .arg(path)
            .output()
            .unwrap()
    }

    fn inventory(fixture: &Fixture) -> Value {
        serde_json::from_slice(&fs::read(fixture.root.join("inventory.json")).unwrap()).unwrap()
    }

    fn check_workspace(fixture: &Fixture, path: &Path, bytes: &[u8]) {
        let inventory = inventory(fixture);
        let base = base_id(bytes);
        let labels = inventory
            .as_array()
            .unwrap()
            .iter()
            .map(|row| &row["labels"])
            .find(|labels| {
                labels["SmolSandbox.kind"] == "workspace" && labels["SmolSandbox.base-id"] == base
            })
            .unwrap_or_else(|| panic!("Missing workspace for base {base} in {inventory}"));
        let inputs: Value =
            serde_json::from_str(labels["SmolSandbox.base-inputs"].as_str().unwrap()).unwrap();
        assert_eq!(inputs["definition_sha256"], digest(bytes));
        assert_eq!(inputs["definition_path"], path.to_str().unwrap());
        assert_eq!(inputs["harness"], "codex");
        let name = format!("codex-devtools-{base}.smolmachine");
        assert!(fixture
            .home
            .join(".smolsandbox/artifacts")
            .join(name)
            .is_file());
    }

    #[test]
    fn build_and_start_warn_once_only_for_historical_bytes_and_use_the_selected_file() {
        let mut customized = CURRENT.to_vec();
        customized.extend_from_slice(b"\n# User settings\n");
        for operation in ["build", "start"] {
            for (bytes, historical) in [
                (HISTORICAL, true),
                (CURRENT, false),
                (customized.as_slice(), false),
            ] {
                let fixture = Fixture::new();
                fs::write(fixture.root.join("inventory.json"), b"[]").unwrap();
                let selected = fixture.invocation.join("user's selected file.smlbx");
                write_definition(&selected, bytes);
                let result = run(&fixture, operation, &selected);
                assert_ok(&result);
                assert_eq!(fs::read(&selected).unwrap(), bytes);
                check_workspace(&fixture, &selected, bytes);
                let calls = fs::read_to_string(fixture.root.join("argv.jsonl")).unwrap();
                let expected_smolfile = ["--smolfile", selected.to_str().unwrap()];
                assert!(calls.lines().any(|line| {
                    let args = serde_json::from_str::<Vec<String>>(line).unwrap();
                    args.starts_with(&["machine".into(), "create".into()])
                        && args.windows(2).any(|pair| pair == expected_smolfile)
                }));
                let diagnostics = stderr(&result);
                assert_eq!(
                    diagnostics
                        .matches("matches an older shipped template")
                        .count(),
                    usize::from(historical),
                    "{diagnostics}"
                );
                if historical {
                    assert!(diagnostics.to_ascii_lowercase().contains("codex"));
                    assert!(diagnostics.contains(selected.to_str().unwrap()));
                    let path = selected
                        .to_str()
                        .unwrap()
                        .replace('\'', if cfg!(windows) { "''" } else { "'\"'\"'" });
                    assert!(
                        diagnostics.contains(&format!("smolsbx update-config --smolfile '{path}'")),
                        "{diagnostics}"
                    );
                }
            }
            let fixture = Fixture::new();
            let selected = fixture.invocation.join("broken.smlbx");
            write_definition(&selected, b"# codex-sandbox-harness: codex\n[broken");
            let result = run(&fixture, operation, &selected);
            assert!(!result.status.success());
            assert!(stderr(&result).contains("selected Smolfile"));
            assert!(!stderr(&result).contains("matches an older shipped template"));
            fixture.assert_no_lifecycle();
        }
    }

    fn check_adoption_lifecycle(adopt: impl FnOnce(&Fixture, &Path) -> Output) {
        let fixture = Fixture::new();
        fs::write(fixture.root.join("inventory.json"), b"[]").unwrap();
        let selected = fixture.invocation.join("selected.smlbx");
        write_definition(&selected, HISTORICAL);
        assert_ok(&run(&fixture, "start", &selected));
        check_workspace(&fixture, &selected, HISTORICAL);
        let previous_inventory = inventory(&fixture);
        let calls = fs::read(fixture.root.join("calls.log")).unwrap();
        let cache = fixture.home.join(".smolsandbox/state/base-id");
        let previous_base = fs::read(&cache).unwrap();

        let result = adopt(&fixture, &selected);
        assert_ok(&result);
        assert_eq!(fs::read(&selected).unwrap(), CURRENT);
        assert_eq!(fs::read(fixture.root.join("calls.log")).unwrap(), calls);
        assert_eq!(inventory(&fixture), previous_inventory);
        assert_eq!(fs::read(&cache).unwrap(), previous_base);

        assert_ok(&run(&fixture, "start", &selected));
        check_workspace(&fixture, &selected, CURRENT);
        check_workspace(&fixture, &selected, HISTORICAL);
        assert_eq!(fs::read_to_string(&cache).unwrap().trim(), base_id(CURRENT));

        let mut with_stale = inventory(&fixture);
        let current = base_id(CURRENT);
        let workspace = with_stale
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| {
                row["labels"]["SmolSandbox.kind"] == "workspace"
                    && row["labels"]["SmolSandbox.base-id"] == current
            })
            .unwrap();
        let desired_name = workspace["name"].as_str().unwrap().to_owned();
        let stale_name = desired_name.replacen("-r7-", "-r6-", 1);
        assert_ne!(stale_name, desired_name);
        workspace["name"] = Value::String(stale_name.clone());
        workspace["labels"]["SmolSandbox.revision"] = Value::String("6".into());
        fs::write(
            fixture.root.join("inventory.json"),
            serde_json::to_vec(&with_stale).unwrap(),
        )
        .unwrap();
        for operation in ["build", "start"] {
            let result = run(&fixture, operation, &selected);
            assert!(!result.status.success());
            assert!(stderr(&result).contains("explicit replacement is required"));
            assert_eq!(inventory(&fixture), with_stale);
            assert_eq!(fs::read_to_string(&cache).unwrap().trim(), current);
        }
        let result = fixture
            .lifecycle()
            .args(["repair", "--replace-stale", "--smolfile"])
            .arg(&selected)
            .output()
            .unwrap();
        assert_ok(&result);
        check_workspace(&fixture, &selected, CURRENT);
        check_workspace(&fixture, &selected, HISTORICAL);
        assert_eq!(fs::read_to_string(cache).unwrap().trim(), current);
        let machines = inventory(&fixture);
        let machines = machines.as_array().unwrap();
        assert!(machines.iter().any(|row| row["name"] == desired_name));
        assert!(machines.iter().all(|row| row["name"] != stale_name));
        assert_ok(&run(&fixture, "start", &selected));
    }

    #[test]
    fn update_preserves_workspace_until_explicit_stale_replacement() {
        check_adoption_lifecycle(|fixture, selected| {
            fixture
                .offline()
                .args(["update-config", "--smolfile"])
                .arg(selected)
                .output()
                .unwrap()
        });
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn reset_preserves_workspace_until_explicit_stale_replacement() {
        check_adoption_lifecycle(|fixture, selected| {
            let mut command = fixture.offline();
            command
                .args(["reset-config", "--harness", "codex", "--smolfile"])
                .arg(selected);
            super::terminal::confirm(command, b"yes\n")
        });
    }
}
