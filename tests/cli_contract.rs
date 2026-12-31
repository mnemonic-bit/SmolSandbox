use clap::Parser;
use smolsandbox::cli::{Cli, Options};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct OfflineInvocation {
    root: tempfile::TempDir,
}

impl OfflineInvocation {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for name in ["state", "artifacts", "home", "workspace", "no-tools"] {
            fs::create_dir(root.path().join(name)).unwrap();
        }
        for name in ["state", "artifacts", "home"] {
            fs::write(root.path().join(name).join("sentinel"), b"preserve\n").unwrap();
        }
        Self { root }
    }

    fn run(&self, arguments: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_smolsbx"));
        command
            .env_clear()
            .args(arguments)
            .current_dir(self.root.path().join("workspace"))
            .env("PATH", self.root.path().join("no-tools"))
            .env("HOME", self.root.path().join("home"))
            .env("USERPROFILE", self.root.path().join("home"))
            .env("SMOLVM_TEST_HOME", self.root.path().join("home"))
            .env("STATE_ROOT", self.root.path().join("state"))
            .env("ARTIFACTS_DIR", self.root.path().join("artifacts"))
            .env("BASE_SMOLFILE", self.root.path().join("missing.smlbx"))
            .env("SMOLVM_TEST_LOG", self.root.path().join("unexpected.log"));
        #[cfg(windows)]
        if let Some(system_root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", system_root);
        }
        let before = snapshot(self.root.path());
        let output = command.output().unwrap();
        assert_eq!(snapshot(self.root.path()), before, "{arguments:?}");
        output
    }

    fn usage_error(&self, arguments: &[&str]) -> String {
        let output = self.run(arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{arguments:?}: {output:?}");
        assert!(!output.stderr.is_empty(), "{arguments:?}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        if stderr.lines().any(|line| line.starts_with("Usage:")) {
            assert_usage_identity(&stderr, None);
        }
        stderr
    }
}

fn assert_usage_identity(output: &str, subcommand: Option<&str>) {
    let usage = output
        .lines()
        .find_map(|line| line.strip_prefix("Usage: "))
        .unwrap_or_else(|| panic!("missing usage: {output}"));
    let mut words = usage.split_whitespace();
    assert_eq!(words.next(), Some("smolsbx"), "{output}");
    if let Some(subcommand) = subcommand {
        assert_eq!(words.next(), Some(subcommand), "{output}");
    }
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn visit(root: &Path, directory: &Path, entries: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_owned();
            if path.is_dir() {
                entries.insert(relative, None);
                visit(root, &path, entries);
            } else {
                entries.insert(relative, Some(fs::read(path).unwrap()));
            }
        }
    }
    let mut entries = BTreeMap::new();
    visit(root, root, &mut entries);
    entries
}

fn parse(arguments: &[String]) -> Options {
    Cli::try_parse_from(std::iter::once("smolsbx").chain(arguments.iter().map(String::as_str)))
        .unwrap()
        .into_options()
}

#[test]
fn usage_identity_is_independent_of_executable_suffix() {
    for executable in ["smolsbx", "smolsbx.exe"] {
        for flag in ["--version", "-V"] {
            let error = Cli::try_parse_from([executable, flag]).unwrap_err();
            assert_eq!(error.kind(), clap::error::ErrorKind::DisplayVersion);
            assert_eq!(
                error.to_string(),
                format!("smolsbx {}\n", env!("CARGO_PKG_VERSION")),
            );
        }
        for subcommand in [
            "create-config",
            "update-config",
            "reset-config",
            "build",
            "start",
            "list",
            "remove",
            "login",
            "repair",
            "clean",
            "purge",
        ] {
            let error = Cli::try_parse_from([executable, subcommand, "--help"]).unwrap_err();
            assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);
            assert_usage_identity(&error.to_string(), Some(subcommand));
        }
        for (arguments, subcommand) in [
            (vec!["--help"], None),
            (vec!["start", "--help"], Some("start")),
            (vec![], None),
            (vec!["unknown"], None),
            (vec!["start", "--unknown"], Some("start")),
        ] {
            let error =
                Cli::try_parse_from(std::iter::once(executable).chain(arguments)).unwrap_err();
            assert_usage_identity(&error.to_string(), subcommand);
        }
    }
}

#[test]
fn help_is_complete_and_does_not_require_tools_configuration_or_mutation() {
    let invocation = OfflineInvocation::new();
    let cases: &[(&[&str], &[&str])] = &[
        (
            &["--help"],
            &[
                "Run a coding-agent harness in a persistent SmolVM sandbox",
                "Usage:",
                "Commands:",
                "create-config",
                "update-config",
                "reset-config",
                "build",
                "start",
                "list",
                "remove",
                "login",
                "repair",
                "clean",
                "purge",
            ],
        ),
        (
            &["create-config", "--help"],
            &[
                "without replacing an existing file",
                "--harness",
                "--smolfile",
                "claude",
                "codex",
                "opencode",
                "hermes",
                "t3code",
            ],
        ),
        (
            &["update-config", "--help"],
            &[
                "Update an exact older shipped definition in place",
                "reset-config",
                "--smolfile",
                "BASE_SMOLFILE",
                "[WORKSPACE]",
            ],
        ),
        (
            &["reset-config", "--help"],
            &[
                "interactive confirmation",
                "sibling backup",
                "--harness",
                "--smolfile",
                "[WORKSPACE]",
                "claude",
                "codex",
                "opencode",
                "hermes",
                "t3code",
            ],
        ),
        (
            &["build", "--help"],
            &[
                "Build the selected base",
                "current directory is used when WORKSPACE is omitted",
                "[WORKSPACE]",
                "--smolfile",
                "--smolvm",
            ],
        ),
        (
            &["start", "--help"],
            &[
                "Reconcile ports",
                "[WORKSPACE]",
                "HARNESS_ARGS",
                "--allow-host",
                "Repeat --allow-host HOST or --allow-host=HOST before or after WORKSPACE",
                "Each host must be nonempty, contain no line breaks, and not start with -",
                "--port",
                "omission clears previous mappings",
                "Repeat --port PORT or --port=PORT",
                "same guest and host port",
                "Ports bind to host loopback by default",
                "Pass arguments unchanged",
                "Use -- --help to request help from the selected harness",
                "--smolfile",
                "--smolvm",
            ],
        ),
        (
            &["list", "--help"],
            &[
                "List managed machines",
                "full readable workspace paths",
                "structured JSON labels",
                "reference path inferred",
                "not current guest state",
                "exact array membership",
                "--all",
                "--json",
                "--allow-host",
                "--smolfile",
                "--smolvm",
            ],
        ),
        (
            &["login", "--help"],
            &[
                "Authenticate",
                "supported login workflow",
                "Codex uses device authentication",
                "other harnesses use their own login workflow",
                "--smolfile",
                "--smolvm",
            ],
        ),
        (
            &["remove", "--help"],
            &[
                "machine policy revision is older",
                "canonical current directory",
                "repository subdirectory remains a separate workspace",
                "--all",
                "--force",
                "--global",
                "--dry-run",
                "--smolvm",
                "[WORKSPACE]",
                "running machines are skipped",
                "builders are eligible only with --global --all",
                "compose independently",
                "deletes guest writable state without a confirmation prompt",
                "Base artifacts, definitions, generation caches",
                "host harness state and credentials are preserved",
                "without application writes or lifecycle locks",
                "No definition, artifact, or guest boot is required",
                "not an atomic transaction",
            ],
        ),
        (
            &["repair", "--help"],
            &[
                "readiness checks",
                "--check",
                "--replace-stale",
                "--force",
                "--allow-host",
                "workspace network allowlist used by start",
                "Repeat --allow-host HOST or --allow-host=HOST before or after WORKSPACE",
                "Each host must be nonempty, contain no line breaks, and not start with -",
                "Choose exactly one of --check or --replace-stale",
                "Use with --replace-stale only",
                "[WORKSPACE]",
            ],
        ),
        (
            &["clean", "--help"],
            &[
                "current generation",
                "only machines for a workspace",
                "Preserve shared harness state, including credentials and settings",
                "--workspace",
                "[WORKSPACE]",
            ],
        ),
        (
            &["purge", "--help"],
            &[
                "eligible stopped machines",
                "unprotected superseded artifacts",
                "--force",
                "--force-all",
                "conservative policy when no force option is given",
                "--force and --force-all are mutually exclusive",
                "Preserve running machines and protected artifacts under every policy",
                "preserving the current base's stopped default configurations",
                "including stopped default configurations",
            ],
        ),
    ];
    for (arguments, expected) in cases {
        for verbose in [false, true] {
            let mut actual = arguments.to_vec();
            if verbose {
                actual.insert(0, "--verbose");
            }
            let output = invocation.run(&actual);
            assert!(output.status.success(), "{arguments:?}: {output:?}");
            assert!(output.stderr.is_empty(), "{arguments:?}: {output:?}");
            let stdout = String::from_utf8(output.stdout).unwrap();
            assert_usage_identity(
                &stdout,
                arguments.first().copied().filter(|arg| *arg != "--help"),
            );
            let normalized = stdout.split_whitespace().collect::<Vec<_>>().join(" ");
            for text in expected
                .iter()
                .chain(["Usage:", "Options:", "--help", "--verbose"].iter())
            {
                assert!(
                    normalized.contains(text),
                    "{arguments:?}: missing {text}: {stdout}"
                );
            }
        }
    }
}

#[test]
fn usage_errors_exit_two_on_stderr_before_any_lifecycle_work() {
    let invocation = OfflineInvocation::new();
    for arguments in [
        vec![],
        vec!["unknown"],
        vec!["build", "one", "two"],
        vec!["start", "--unknown"],
        vec!["login", "extra"],
        vec!["repair"],
        vec!["repair", "--check", "--replace-stale"],
        vec!["repair", "--check", "--force"],
        vec!["clean", "unexpected"],
        vec!["clean", "--workspace", "one", "two"],
        vec!["purge", "--force", "--force-all"],
        vec!["create-config"],
    ] {
        for verbose in [false, true] {
            let mut actual = arguments.clone();
            if verbose {
                actual.insert(0, "--verbose");
            }
            let stderr = invocation.usage_error(&actual);
            assert_usage_identity(&stderr, None);
        }
    }
    invocation.usage_error(&["create-config", "--harness", "unknown"]);
    invocation.usage_error(&["create-config", "--harness", "claude", "--smolfile"]);
    invocation.usage_error(&["create-config", "--harness", "claude", "--smolfile", ""]);
}

#[test]
fn builtin_help_accepts_global_verbose_at_every_position_without_tools_or_state() {
    let invocation = OfflineInvocation::new();
    for path in [
        None,
        Some("create-config"),
        Some("update-config"),
        Some("reset-config"),
        Some("build"),
        Some("start"),
        Some("list"),
        Some("remove"),
        Some("login"),
        Some("repair"),
        Some("clean"),
        Some("purge"),
        Some("help"),
    ] {
        let mut arguments = vec!["help"];
        arguments.extend(path);
        let baseline = invocation.run(&arguments);
        assert!(baseline.status.success(), "{arguments:?}: {baseline:?}");
        assert!(baseline.stderr.is_empty(), "{arguments:?}: {baseline:?}");
        assert_usage_identity(&String::from_utf8_lossy(&baseline.stdout), path);
        for index in 0..=arguments.len() {
            for repeated in [false, true] {
                let mut verbose = arguments.clone();
                verbose.insert(index, "--verbose");
                if repeated {
                    verbose.insert(0, "--verbose");
                    verbose.push("--verbose");
                }
                let output = invocation.run(&verbose);
                assert!(output.status.success(), "{verbose:?}: {output:?}");
                assert!(output.stderr.is_empty(), "{verbose:?}: {output:?}");
                assert_eq!(output.stdout, baseline.stdout, "{verbose:?}");
            }
        }
    }
    for arguments in [
        vec!["help", "unknown"],
        vec!["help", "start", "unknown"],
        vec!["help", "help", "start"],
    ] {
        invocation.usage_error(&arguments);
        for index in 0..=arguments.len() {
            let mut verbose = arguments.clone();
            verbose.insert(index, "--verbose");
            verbose.insert(0, "--verbose");
            verbose.push("--verbose");
            let error = invocation.usage_error(&verbose);
            assert!(
                error.contains("unrecognized subcommand"),
                "{verbose:?}: {error}"
            );
        }
    }
}

#[test]
fn version_reports_manifest_identity_without_tools_configuration_or_mutation() {
    let invocation = OfflineInvocation::new();
    for flag in ["--version", "-V"] {
        for arguments in [vec![flag], vec!["--verbose", flag], vec![flag, "--verbose"]] {
            let output = invocation.run(&arguments);
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            assert!(output.stderr.is_empty(), "{output:?}");
            assert_eq!(
                String::from_utf8(output.stdout).unwrap(),
                format!("smolsbx {}\n", env!("CARGO_PKG_VERSION")),
            );
        }
    }
}

#[test]
fn invalid_hosts_fail_before_tools_or_state_access() {
    let invocation = OfflineInvocation::new();
    for command in ["start", "repair"] {
        let mut prefix = vec![command];
        if command == "repair" {
            prefix.push("--check");
        }
        let mut missing = prefix.clone();
        missing.push("--allow-host");
        invocation.usage_error(&missing);
        for host in ["", "-host", "bad\nhost", "bad\rhost"] {
            let option = format!("--allow-host={host}");
            let mut arguments = prefix.clone();
            arguments.push(&option);
            invocation.usage_error(&arguments);
        }
    }
}

#[test]
fn invalid_ports_fail_before_tools_or_state_access() {
    let invocation = OfflineInvocation::new();
    invocation.usage_error(&["start", "--port"]);
    for value in [
        "",
        "+1",
        "-1",
        " 1",
        "1 ",
        "0",
        "00000",
        "65536",
        "1:1",
        "1-2",
        "1/tcp",
        "１２",
        "1\n",
        "1\r",
        "999999999999999999999999999999999999",
    ] {
        invocation.usage_error(&["start", &format!("--port={value}")]);
    }
    let mut too_many = vec!["start".to_owned()];
    too_many.extend((1..=65).map(|port| format!("--port={port}")));
    invocation.usage_error(&too_many.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn port_limit_counts_distinct_normalized_values() {
    let mut arguments = vec!["start".to_owned()];
    arguments.extend((10001..=10064).map(|port| format!("--port={port}")));
    let maximum = parse(&arguments);
    assert!(maximum.validate().is_ok());
    assert_eq!(maximum.ports.len(), 64);
    for _ in 0..100 {
        arguments.extend(["--port=010001".to_owned(), "--port=10064".to_owned()]);
    }
    let duplicates = parse(&arguments);
    assert!(duplicates.validate().is_ok());
    assert_eq!(duplicates.ports.iter().collect::<BTreeSet<_>>().len(), 64);
    arguments.push("--port=65535".to_owned());
    assert!(parse(&arguments).validate().is_err());
    assert_eq!(
        parse(&["start".into(), "--port=00001".into(), "--port=65535".into()]).ports,
        ["1", "65535"]
    );
}

#[test]
fn repeated_options_and_argument_boundaries_preserve_exact_values() {
    let arguments: Vec<_> = [
        "start",
        "--allow-host=z.example",
        "workspace with spaces",
        "--allow-host",
        "a.example",
        "--allow-host=a.example",
        "--port=05173",
        "--port",
        "3000",
        "--",
        "--help",
        "--port",
        "9000",
        "a b",
        "",
        "--allow-host=guest.example",
        "semi;dollar$quote'",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let options = parse(&arguments);
    assert_eq!(
        options.workspace,
        Some(PathBuf::from("workspace with spaces"))
    );
    assert_eq!(options.allow_hosts, ["z.example", "a.example", "a.example"]);
    assert_eq!(options.ports, ["5173", "3000"]);
    let expected: Vec<OsString> = [
        "--help",
        "--port",
        "9000",
        "a b",
        "",
        "--allow-host=guest.example",
        "semi;dollar$quote'",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    assert_eq!(options.harness_args, expected);
    let repair = parse(&[
        "repair".into(),
        "--replace-stale".into(),
        "--allow-host=z.example".into(),
        "--allow-host".into(),
        "a.example".into(),
    ]);
    assert_eq!(repair.allow_hosts, ["z.example", "a.example"]);
}

#[test]
fn verbose_is_global_idempotent_and_stops_at_the_guest_boundary() {
    for arguments in [
        vec!["create-config", "--harness", "codex"],
        vec!["build"],
        vec!["build", "workspace with spaces"],
        vec!["start"],
        vec!["start", "workspace with spaces"],
        vec!["login"],
        vec!["repair", "--check", "workspace with spaces"],
        vec!["repair", "--replace-stale", "workspace with spaces"],
        vec!["list", "--all", "--json", "workspace with spaces"],
        vec![
            "remove",
            "--all",
            "--force",
            "workspace with spaces",
            "--dry-run",
        ],
        vec!["remove", "--global", "--all", "--force", "--dry-run"],
        vec!["clean"],
        vec!["clean", "--workspace", "workspace with spaces"],
        vec!["purge"],
    ] {
        let base: Vec<String> = arguments.iter().map(|arg| (*arg).to_owned()).collect();
        assert!(!parse(&base).verbose);
        for index in 0..=base.len() {
            // An option value cannot be separated from the option that consumes it.
            if index > 0 && arguments[index - 1] == "--harness" {
                continue;
            }
            let mut flags = base.clone();
            flags.insert(index, "--verbose".into());
            flags.insert(0, "--verbose".into());
            flags.push("--verbose".into());
            let options = parse(&flags);
            let original = parse(&base);
            assert!(options.verbose, "{flags:?}");
            assert_eq!(options.command, original.command);
            assert_eq!(options.workspace, original.workspace);
            assert_eq!(options.harness, original.harness);
            assert_eq!(options.all, original.all);
            assert_eq!(options.format, original.format);
            assert_eq!(options.global, original.global);
            assert_eq!(options.dry_run, original.dry_run);
            assert_eq!(options.force, original.force);
            assert_eq!(options.check, original.check);
            assert_eq!(options.replace_stale, original.replace_stale);
        }
    }
    for application_verbose in [false, true] {
        let mut args = vec!["start", "workspace", "--", "--verbose", "--help", "", "a b"];
        if application_verbose {
            args.insert(0, "--verbose");
        }
        let options = parse(&args.into_iter().map(str::to_owned).collect::<Vec<_>>());
        assert_eq!(options.verbose, application_verbose);
        assert_eq!(options.harness_args, ["--verbose", "--help", "", "a b"]);
    }
    let invocation = OfflineInvocation::new();
    invocation.usage_error(&["start", "-v"]);
    invocation.usage_error(&["start", "--quiet"]);
    invocation.usage_error(&["start", "--verbose=true"]);
}

#[test]
fn verbose_create_config_is_offline_and_preserves_template_bytes() {
    for verbose in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let definition = root.path().join("codex.smlbx");
        let mut command = Command::new(env!("CARGO_BIN_EXE_smolsbx"));
        command
            .env_clear()
            .env("PATH", "")
            .env("SMOLVM_BIN", root.path().join("missing"))
            .arg("create-config")
            .args(["--harness", "codex", "--smolfile"])
            .arg(&definition);
        #[cfg(windows)]
        if let Some(system_root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", system_root);
        }
        if verbose {
            command.arg("--verbose");
        }
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        assert_eq!(
            fs::read(definition).unwrap(),
            include_bytes!("../templates/codex.smlbx")
        );
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
}

#[test]
fn remove_scope_revision_running_and_preview_options_compose_independently() {
    for global in [false, true] {
        for all in [false, true] {
            for force in [false, true] {
                for dry_run in [false, true] {
                    for workspace_first in [false, true] {
                        let mut arguments = vec!["remove".to_owned()];
                        if workspace_first && !global {
                            arguments.push("workspace with spaces".into());
                        }
                        for (enabled, flag) in [
                            (global, "--global"),
                            (all, "--all"),
                            (force, "--force"),
                            (dry_run, "--dry-run"),
                        ] {
                            if enabled {
                                arguments.push(flag.into());
                            }
                        }
                        arguments.extend(["--smolvm".into(), "runtime with spaces".into()]);
                        if !workspace_first && !global {
                            arguments.push("workspace with spaces".into());
                        }
                        let options = parse(&arguments);
                        assert_eq!(options.command, smolsandbox::cli::Command::Remove);
                        assert_eq!(options.global, global);
                        assert_eq!(options.all, all);
                        assert_eq!(options.force, force);
                        assert_eq!(options.dry_run, dry_run);
                        assert_eq!(
                            options.workspace,
                            (!global).then(|| PathBuf::from("workspace with spaces"))
                        );
                        assert_eq!(options.smolvm, Some(PathBuf::from("runtime with spaces")));
                        assert!(options.smolfile.is_none());
                        assert!(options.harness_args.is_empty());
                    }
                }
            }
        }
    }
    let default = parse(&["remove".into()]);
    assert_eq!(default.command, smolsandbox::cli::Command::Remove);
    assert!(default.workspace.is_none());
    assert!(default.smolvm.is_none());
    assert!(!default.global && !default.all && !default.force && !default.dry_run);
}

#[test]
fn remove_rejects_launch_cleanup_and_guest_arguments_before_runtime_access() {
    let invocation = OfflineInvocation::new();
    for arguments in [
        vec!["remove", "--global", "workspace"],
        vec!["remove", "workspace", "--global"],
        vec!["remove", "one", "two"],
        vec!["remove", "--", "guest"],
        vec!["remove", "--", "--help"],
        vec!["remove", "workspace", "--", "guest"],
        vec!["remove", "--smolfile", "missing.smlbx"],
        vec!["remove", "--allow-host", "example.com"],
        vec!["remove", "--port", "3000"],
        vec!["remove", "--replace-stale"],
        vec!["remove", "--check"],
        vec!["remove", "--workspace"],
        vec!["remove", "--force-all"],
        vec!["remove", "--json"],
        vec!["remove", "--smolvm"],
    ] {
        invocation.usage_error(&arguments);
    }
}

#[test]
fn list_format_argument_errors_are_offline_and_specific_to_list() {
    let invocation = OfflineInvocation::new();
    for arguments in [
        vec!["list", "--format"],
        vec!["list", "--format="],
        vec!["list", "--format", ""],
        vec!["list", "--format", "text"],
        vec!["list", "--format", "JSON"],
        vec!["list", "--format", "YAML"],
        vec!["list", "--format", "xml"],
        vec!["list", "--format", "json", "--format", "json"],
        vec!["list", "--format=yaml", "--format=yaml"],
        vec!["list", "--format=json", "--format=yaml"],
        vec!["list", "--json", "--format=json"],
        vec!["list", "--format=json", "--json"],
        vec!["list", "--json", "--format=yaml"],
        vec!["list", "--format=yaml", "--json"],
        vec!["list", "--format=yaml", "--port=3000"],
        vec!["list", "--format=yaml", "--force"],
        vec!["list", "--format=yaml", ".", "--", "guest"],
    ] {
        invocation.usage_error(&arguments);
    }
    for command in [
        "build",
        "start",
        "login",
        "repair",
        "remove",
        "clean",
        "purge",
        "create-config",
    ] {
        invocation.usage_error(&[command, "--format=json"]);
    }
    let output = invocation.run(&["list", "missing-workspace", "--help"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let help = String::from_utf8(output.stdout)
        .unwrap()
        .to_ascii_lowercase();
    for phrase in [
        "--format", "yaml", "json", "text", "default", "--json", "alias", "conflict",
    ] {
        assert!(help.contains(phrase), "missing {phrase}: {help}");
    }
}
