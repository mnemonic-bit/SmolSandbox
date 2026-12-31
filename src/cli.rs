use clap::{Args, Parser, Subcommand, ValueEnum};
use std::{ffi::OsString, path::PathBuf};

const HARNESSES: [&str; 5] = ["claude", "codex", "opencode", "hermes", "t3code"];

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    CreateConfig,
    UpdateConfig,
    ResetConfig,
    #[default]
    Build,
    Start,
    List,
    Remove,
    Login,
    Repair,
    Clean,
    Purge,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    #[default]
    #[value(skip)]
    Human,
    Json,
    Yaml,
}

#[derive(Debug, Default)]
pub struct Options {
    pub command: Command,
    pub verbose: bool,
    pub workspace: Option<PathBuf>,
    pub smolfile: Option<String>,
    pub smolvm: Option<PathBuf>,
    pub allow_hosts: Vec<String>,
    pub ports: Vec<String>,
    pub t3_port: Option<String>,
    pub harness_args: Vec<OsString>,
    pub check: bool,
    pub replace_stale: bool,
    pub force: bool,
    pub force_all: bool,
    pub workspace_only: bool,
    pub harness: Option<String>,
    pub file: Option<PathBuf>,
    pub all: bool,
    pub format: OutputFormat,
    pub global: bool,
    pub dry_run: bool,
}

impl Options {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .ports
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            > 64
        {
            return Err("at most 64 distinct --port values may be requested".into());
        }
        Ok(())
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "smolsbx",
    bin_name = "smolsbx",
    version,
    about = "Run a coding-agent harness in a persistent SmolVM sandbox"
)]
pub struct Cli {
    /// Stream runtime diagnostics to stderr while operations run. Routine management output is suppressed by default; application errors and interactive guest I/O remain visible. Use start -- --verbose to pass the flag to the guest instead.
    #[arg(long, global = true, overrides_with = "verbose")]
    verbose: bool,
    #[command(subcommand)]
    command: ParsedCommand,
}

#[derive(Debug, Args)]
struct Selection {
    /// Select an exact definition filename or explicit path.
    #[arg(long, value_name = "NAME_OR_PATH")]
    smolfile: Option<String>,
    /// Select the independently installed SmolVM executable.
    #[arg(long, value_name = "PATH")]
    smolvm: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct AdoptionSelection {
    /// Select a filename or path as start does. Defaults to BASE_SMOLFILE or default.smlbx.
    #[arg(long, value_name = "NAME_OR_PATH")]
    smolfile: Option<PathBuf>,
    /// Select the workspace. Defaults to the invocation directory.
    workspace: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum ParsedCommand {
    /// Create a configuration without replacing an existing file.
    CreateConfig {
        #[arg(long, value_parser = HARNESSES)]
        harness: String,
        /// Write to PATH, relative to the current directory. Defaults to ~/.smolsandbox/default.smlbx.
        #[arg(long = "smolfile", alias = "file", value_name = "PATH", value_parser = clap::value_parser!(PathBuf))]
        file: Option<PathBuf>,
    },
    /// Update an exact older shipped definition to the current template.
    #[command(
        long_about = "Update an exact older shipped definition in place. A current definition needs no update. Use reset-config to restore shipped defaults when the selected bytes do not match a shipped template. This command runs offline and requires no SmolVM executable."
    )]
    UpdateConfig(AdoptionSelection),
    /// Restore a shipped definition after interactive confirmation and backup.
    #[command(
        long_about = "Replace the selected definition with the shipped template for --harness after interactive confirmation. Save the original bytes in a sibling backup before replacing the file. This command runs offline and requires no SmolVM executable."
    )]
    ResetConfig {
        #[arg(long, value_parser = HARNESSES)]
        harness: String,
        #[command(flatten)]
        selection: AdoptionSelection,
    },
    /// Build the selected base and prepare persistent machines.
    Build {
        #[command(flatten)]
        selection: Selection,
        /// Select the workspace. The current directory is used when WORKSPACE is omitted.
        workspace: Option<PathBuf>,
    },
    /// Reconcile ports and start the selected guest harness.
    Start {
        #[command(flatten)]
        selection: Selection,
        /// Add a host to the selected definition's network allowlist. Repeat --allow-host HOST or --allow-host=HOST before or after WORKSPACE. Each host must be nonempty, contain no line breaks, and not start with -.
        #[arg(long = "allow-host", value_parser = parse_host)]
        allow_hosts: Vec<String>,
        /// Request an exact TCP port set; omission clears previous mappings. Repeat --port PORT or --port=PORT to publish the same guest and host port. Ports bind to host loopback by default.
        #[arg(long = "port", value_parser = parse_port)]
        ports: Vec<String>,
        /// Select the T3 Code server port (default 3773); requires a matching --port.
        #[arg(long, value_parser = parse_port)]
        t3_port: Option<String>,
        workspace: Option<PathBuf>,
        /// Pass arguments unchanged to the guest harness after --. Use -- --help to request help from the selected harness.
        #[arg(last = true, allow_hyphen_values = true)]
        harness_args: Vec<OsString>,
    },
    /// List workspace machines across profiles and generations without changing application state or taking lifecycle locks.
    #[command(
        long_about = "List managed machines associated with the canonical workspace (the current directory by default), across profiles, generations, policy revisions, and configurations. Use --all to include other workspaces and shared builder/login machines. WORKSPACE still selects the comparison context with --all. Legacy workspace names cannot establish a path association; unassociated candidates are counted and appear only with --all. Assessments compare identity with this invocation, separately from runtime state; they do not authorize deletion or guarantee a successful start. Human output shows full readable workspace paths and harness profiles, plus recorded base inputs and creation options from structured JSON labels. Shared machines display shared. Older machines may show only the reference path inferred from their association hash, or unknown. Metadata records creation requests, not current guest state; malformed or future metadata does not change ownership assessments. Use list --all --format json to filter workspace_path by exact equality or machine_inputs.options by exact array membership. This command takes one inventory snapshot without lifecycle locks, virtualization preflight, or application writes. SmolVM may maintain its own registry while answering queries."
    )]
    List {
        #[command(flatten)]
        selection: Selection,
        /// Include all managed machines, including shared machines and unassociated legacy workspaces.
        #[arg(long)]
        all: bool,
        /// Write one structured report as yaml or json. Human-readable text is the default. Conflicts with --json.
        #[arg(long, value_enum, value_name = "FORMAT", conflicts_with = "json")]
        format: Option<OutputFormat>,
        /// Compatibility alias for --format json. Conflicts with --format.
        #[arg(long, conflicts_with = "format")]
        json: bool,
        /// Extend the reference launch allowlist. Repeat the same additions used by start.
        #[arg(long = "allow-host", value_parser = parse_host)]
        allow_hosts: Vec<String>,
        /// Select the reference workspace. Defaults to the invocation directory, including with --all.
        workspace: Option<PathBuf>,
    },
    /// Remove eligible managed machines and their guest writable state, preserving base artifacts and host harness state.
    #[command(
        long_about = "Remove managed workspace machines whose machine policy revision is older than the executable's current policy revision. The canonical current directory is the default workspace; a repository subdirectory remains a separate workspace. Use --all to include current and newer revisions within the same scope. Use --force to stop selected running machines, verify they stopped, and delete them; without --force, running machines are skipped. Use --global to include all managed workspaces and shared login machines visible to this runtime and user registry; builders are eligible only with --global --all. WORKSPACE conflicts with --global. The flags --all, --force, and --global compose independently. Removal deletes guest writable state without a confirmation prompt. Base artifacts, definitions, generation caches, and persistent host harness state and credentials are preserved. Use --dry-run to preview selection without application writes or lifecycle locks. No definition, artifact, or guest boot is required. Runtime inventory queries and deletion are not an atomic transaction."
    )]
    Remove {
        /// Select the independently installed SmolVM executable. SMOLVM_BIN supplies the default.
        #[arg(long, value_name = "PATH")]
        smolvm: Option<PathBuf>,
        /// Include current and newer policy revisions within the selected scope.
        #[arg(long)]
        all: bool,
        /// Stop and verify selected running machines before deletion.
        #[arg(long)]
        force: bool,
        /// Include all managed workspaces and shared machines in this runtime's user registry.
        #[arg(long, conflicts_with = "workspace")]
        global: bool,
        /// Preview planned actions without stopping, deleting, changing application state, or taking lifecycle locks.
        #[arg(long)]
        dry_run: bool,
        /// Select the canonical workspace directory. Defaults to the invocation directory.
        workspace: Option<PathBuf>,
        #[arg(last = true, hide = true, value_parser = reject_remove_guest_argument)]
        unsupported_guest_args: Vec<OsString>,
    },
    /// Authenticate using the selected harness's supported login workflow. Codex uses device authentication; other harnesses use their own login workflow.
    Login {
        #[command(flatten)]
        selection: Selection,
    },
    /// Inspect reconciliation or replace stale machines after readiness checks.
    #[command(group(clap::ArgGroup::new("mode").required(true).args(["check", "replace_stale"])))]
    Repair {
        #[command(flatten)]
        selection: Selection,
        /// Inspect the selected workspace without replacing stale machines. Choose exactly one of --check or --replace-stale.
        #[arg(long)]
        check: bool,
        /// Replace stale workspace machines after the replacement passes readiness checks.
        #[arg(long)]
        replace_stale: bool,
        /// Permit removal of running stale machines. Use with --replace-stale only.
        #[arg(long, requires = "replace_stale", conflicts_with = "check")]
        force: bool,
        /// Add a host to the workspace network allowlist used by start. Repeat --allow-host HOST or --allow-host=HOST before or after WORKSPACE. Each host must be nonempty, contain no line breaks, and not start with -.
        #[arg(long = "allow-host", value_parser = parse_host)]
        allow_hosts: Vec<String>,
        workspace: Option<PathBuf>,
    },
    /// Remove the current generation or only machines for a workspace. Preserve shared harness state, including credentials and settings.
    Clean {
        #[command(flatten)]
        selection: Selection,
        #[arg(long = "workspace")]
        workspace_only: bool,
        #[arg(requires = "workspace_only")]
        workspace: Option<PathBuf>,
    },
    /// Purge eligible stopped machines and unprotected superseded artifacts. Use the conservative policy when no force option is given. --force and --force-all are mutually exclusive. Preserve running machines and protected artifacts under every policy.
    Purge {
        #[command(flatten)]
        selection: Selection,
        /// Remove eligible stopped custom and legacy machines while preserving the current base's stopped default configurations.
        #[arg(long, conflicts_with = "force_all")]
        force: bool,
        /// Remove every eligible stopped managed machine, including stopped default configurations.
        #[arg(long)]
        force_all: bool,
    },
}

fn parse_host(raw: &str) -> Result<String, String> {
    if raw.is_empty() || raw.starts_with('-') || raw.contains(['\r', '\n']) {
        return Err("a host must be nonempty, contain no line breaks, and not start with -".into());
    }
    Ok(raw.to_owned())
}

fn reject_remove_guest_argument(_: &str) -> Result<OsString, String> {
    Err("remove does not accept guest command arguments".into())
}

fn parse_port(raw: &str) -> Result<String, String> {
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return Err("a port must be an ASCII decimal integer from 1 through 65535".into());
    }
    let trimmed = raw.trim_start_matches('0');
    let value = trimmed.parse::<u16>().ok().filter(|value| *value != 0);
    value
        .map(|v| v.to_string())
        .ok_or_else(|| "a port must be from 1 through 65535".into())
}

impl Cli {
    pub fn parse_application() -> Self {
        let mut arguments: Vec<OsString> = std::env::args_os().collect();
        let command = arguments
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, argument)| *argument != "--verbose");
        if let Some((help_index, argument)) = command {
            if argument == "help" {
                // Clap treats every token after built-in help as a command path.
                // Move only this global flag before help, preserving Clap's path validation.
                let tail = arguments.split_off(help_index);
                let mut before_boundary = true;
                let mut verbose = false;
                for argument in tail {
                    if argument == "--" {
                        before_boundary = false;
                    }
                    if before_boundary && argument == "--verbose" {
                        verbose = true;
                    } else {
                        arguments.push(argument);
                    }
                }
                if verbose {
                    arguments.insert(1, "--verbose".into());
                }
            }
        }
        Self::parse_from(arguments)
    }

    pub fn into_options(self) -> Options {
        let mut result = Options {
            verbose: self.verbose,
            ..Options::default()
        };
        let selection = match self.command {
            ParsedCommand::CreateConfig { harness, file } => {
                result.command = Command::CreateConfig;
                result.harness = Some(harness);
                result.file = file;
                None
            }
            ParsedCommand::UpdateConfig(selection) => {
                result.command = Command::UpdateConfig;
                result.workspace = selection.workspace;
                result.file = selection.smolfile;
                None
            }
            ParsedCommand::ResetConfig { harness, selection } => {
                result.command = Command::ResetConfig;
                result.harness = Some(harness);
                result.workspace = selection.workspace;
                result.file = selection.smolfile;
                None
            }
            ParsedCommand::Build {
                selection,
                workspace,
            } => {
                result.command = Command::Build;
                result.workspace = workspace;
                Some(selection)
            }
            ParsedCommand::Start {
                selection,
                workspace,
                allow_hosts,
                ports,
                t3_port,
                harness_args,
            } => {
                result.command = Command::Start;
                result.workspace = workspace;
                result.allow_hosts = allow_hosts;
                result.ports = ports;
                result.t3_port = t3_port;
                result.harness_args = harness_args;
                Some(selection)
            }
            ParsedCommand::Login { selection } => {
                result.command = Command::Login;
                Some(selection)
            }
            ParsedCommand::List {
                selection,
                workspace,
                allow_hosts,
                all,
                format,
                json,
            } => {
                result.command = Command::List;
                result.workspace = workspace;
                result.allow_hosts = allow_hosts;
                result.all = all;
                result.format = if json {
                    OutputFormat::Json
                } else {
                    format.unwrap_or_default()
                };
                Some(selection)
            }
            ParsedCommand::Remove {
                smolvm,
                workspace,
                all,
                force,
                global,
                dry_run,
                unsupported_guest_args: _,
            } => {
                result.command = Command::Remove;
                result.smolvm = smolvm;
                result.workspace = workspace;
                result.all = all;
                result.force = force;
                result.global = global;
                result.dry_run = dry_run;
                None
            }
            ParsedCommand::Repair {
                selection,
                workspace,
                check,
                replace_stale,
                force,
                allow_hosts,
            } => {
                result.command = Command::Repair;
                result.workspace = workspace;
                result.check = check;
                result.replace_stale = replace_stale;
                result.force = force;
                result.allow_hosts = allow_hosts;
                Some(selection)
            }
            ParsedCommand::Clean {
                selection,
                workspace_only,
                workspace,
            } => {
                result.command = Command::Clean;
                result.workspace = workspace;
                result.workspace_only = workspace_only;
                Some(selection)
            }
            ParsedCommand::Purge {
                selection,
                force,
                force_all,
            } => {
                result.command = Command::Purge;
                result.force = force;
                result.force_all = force_all;
                Some(selection)
            }
        };
        if let Some(selection) = selection {
            result.smolfile = selection.smolfile;
            result.smolvm = selection.smolvm;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delimiter_preserves_harness_arguments() {
        let options = Cli::try_parse_from([
            "smolsbx", "start", "--port", "00080", ".", "--", "--help", "a b", "",
        ])
        .unwrap()
        .into_options();
        assert_eq!(options.ports, ["80"]);
        assert_eq!(options.harness_args, ["--help", "a b", ""]);
    }

    #[test]
    fn rejects_invalid_usage() {
        for args in [
            vec!["login", "extra"],
            vec!["repair"],
            vec!["repair", "--check", "--force"],
            vec!["repair", "--check", "--replace-stale"],
            vec!["purge", "--force", "--force-all"],
            vec!["start", "--port", "65536"],
            vec!["start", "--port", "0"],
            vec!["start", "--port", "１２"],
            vec!["start", "--allow-host", "bad\nhost"],
            vec!["create-config", "--harness", "other"],
            vec!["create-config"],
            vec!["clean", "somewhere"],
        ] {
            assert!(
                Cli::try_parse_from(std::iter::once("smolsbx").chain(args.clone())).is_err(),
                "{args:?}"
            );
        }
    }
}
