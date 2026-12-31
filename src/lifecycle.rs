use crate::{
    cli::{Command, Options},
    config::{Config, Profile},
    config_adoption,
    domain::{self, Category, Identity, Inventory, Machine, PurgePolicy},
    platform::{atomic_write, private_dir, FileLock},
    ports::{self, PortAction},
    smolvm::Smolvm,
    template_history::{classify, TemplateMatch},
};
use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::Serialize;
use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

pub(crate) const REVISION: &str = "7";
const MEMORY: &str = "12288";
const CPUS: &str = "4";

struct CreationInputs {
    workspace_path: Option<String>,
    options: Vec<String>,
}

impl CreationInputs {
    fn workspace(
        artifact: &Path,
        home: &str,
        workspace: &str,
        profile: Profile,
        memory: &str,
        cpus: &str,
        hosts: &[String],
    ) -> Self {
        let mut options = vec![
            format!("--from={}", artifact.display()),
            format!("--mem={memory}"),
            format!("--cpus={cpus}"),
            format!("--volume={home}:{}", profile.guest_home()),
            format!("--volume={workspace}:/workspace/myrepo"),
        ];
        options.extend(hosts.iter().map(|host| format!("--allow-host={host}")));
        Self {
            workspace_path: Some(workspace.to_owned()),
            options,
        }
    }

    fn append_arguments(&self, values: &mut Vec<OsString>) {
        for option in &self.options {
            let (flag, value) = option.split_once('=').expect("resolved creation option");
            pair(values, flag, value);
        }
    }

    fn metadata(&self) -> Result<String> {
        #[derive(Serialize)]
        struct Metadata<'a> {
            version: u8,
            workspace_path: &'a Option<String>,
            options: Vec<String>,
        }
        Ok(serde_json::to_string(&Metadata {
            version: 1,
            workspace_path: &self.workspace_path,
            options: domain::canonical_set(&self.options),
        })?)
    }
}

fn args(values: &[&str]) -> Vec<OsString> {
    values.iter().map(OsString::from).collect()
}

fn pair(values: &mut Vec<OsString>, flag: &str, value: impl Into<OsString>) {
    values.push(flag.into());
    values.push(value.into());
}

fn shell_argument(value: &str, powershell: bool) -> String {
    let escaped = if powershell {
        let mut escaped = String::with_capacity(value.len());
        for character in value.chars() {
            escaped.push(character);
            if matches!(character, '\'' | '‘' | '’' | '‚' | '‛') {
                escaped.push(character);
            }
        }
        escaped
    } else {
        value.replace('\'', "'\"'\"'")
    };
    format!("'{escaped}'")
}

fn shell_path_argument(path: &Path) -> String {
    if let Some(value) = path.to_str() {
        return shell_argument(value, cfg!(windows));
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;

        let mut remaining = path.as_os_str().as_bytes();
        let mut argument = String::new();
        while !remaining.is_empty() {
            match std::str::from_utf8(remaining) {
                Ok(value) => {
                    argument.push_str(&shell_argument(value, false));
                    break;
                }
                Err(error) => {
                    let (valid, invalid) = remaining.split_at(error.valid_up_to());
                    if !valid.is_empty() {
                        argument.push_str(&shell_argument(
                            std::str::from_utf8(valid).expect("valid UTF-8 prefix"),
                            false,
                        ));
                    }
                    let invalid_len = error.error_len().unwrap_or(invalid.len());
                    // Separate invalid bytes so command substitution cannot trim path newlines.
                    for byte in &invalid[..invalid_len] {
                        argument.push_str(&format!("\"$(printf '\\{byte:03o}')\""));
                    }
                    remaining = &invalid[invalid_len..];
                }
            }
        }
        argument
    }
    #[cfg(not(unix))]
    shell_argument(&path.to_string_lossy(), cfg!(windows))
}

fn override_value(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

fn regular_nonempty(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !metadata.file_type().is_file() || metadata.len() == 0 {
                bail!(
                    "artifact is empty or not a regular file: {}",
                    path.display()
                );
            }
            Ok(true)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => {
            Err(error).with_context(|| format!("could not inspect artifact {}", path.display()))
        }
    }
}

fn regular_artifact_candidate(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => Ok(metadata.file_type().is_file()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error)
            .with_context(|| format!("could not inspect artifact candidate {}", path.display())),
    }
}

fn remove_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("could not remove {}", path.display())),
    }
}

struct Lifecycle<'a> {
    config: &'a Config,
    smolvm: &'a Smolvm,
    identity: Identity,
    artifact_base: PathBuf,
    artifact: PathBuf,
    builder: String,
    login: String,
    path_hash: String,
    workspace_inputs: CreationInputs,
    configuration: &'static str,
}

impl<'a> Lifecycle<'a> {
    fn new(config: &'a Config, smolvm: &'a Smolvm, options: &Options) -> Result<Self> {
        let base_id = base_id(&smolvm.version, &config.definition.bytes);
        let artifact_base = config
            .artifacts_dir
            .join(format!("codex-devtools-{base_id}"));
        let artifact = artifact_base.with_extension("smolmachine");
        artifact.to_str().context("artifact path is not UTF-8")?;
        config
            .definition
            .path
            .to_str()
            .context("definition path is not UTF-8")?;
        let mut hosts: BTreeSet<String> = config.definition.allow_hosts.iter().cloned().collect();
        let configuration = if options.allow_hosts.iter().any(|host| !hosts.contains(host)) {
            "custom"
        } else {
            "default"
        };
        hosts.extend(options.allow_hosts.iter().cloned());
        let hosts: Vec<String> = hosts.into_iter().collect();
        let workspace = config
            .workspace
            .to_str()
            .context("workspace path is not UTF-8")?;
        let home = config
            .harness_home
            .to_str()
            .context("harness home path is not UTF-8")?;
        let workspace_inputs = CreationInputs::workspace(
            &artifact,
            home,
            workspace,
            config.definition.profile,
            MEMORY,
            CPUS,
            &hosts,
        );
        let workspace_hash = domain::hash_set(&workspace_inputs.options);
        let workspace_id = workspace_hash[..12].to_owned();
        let explicit = override_value("CODEX_MACHINE");
        let desired_name = explicit
            .clone()
            .unwrap_or_else(|| format!("codex-workspace-{base_id}-r{REVISION}-{workspace_id}"));
        let builder =
            override_value("BUILDER_MACHINE").unwrap_or_else(|| format!("codex-builder-{base_id}"));
        let login = override_value("LOGIN_MACHINE")
            .unwrap_or_else(|| format!("codex-login-{base_id}-r{REVISION}"));
        Ok(Self {
            config,
            smolvm,
            artifact_base,
            artifact,
            builder,
            login,
            path_hash: domain::hash_bytes(workspace.as_bytes()),
            workspace_inputs,
            configuration,
            identity: Identity {
                base_id,
                revision: REVISION.into(),
                workspace_hash,
                workspace_id,
                desired_name,
                override_name: explicit.is_some(),
            },
        })
    }

    fn command(&self, values: Vec<OsString>) -> Result<()> {
        self.smolvm.run(&values).map(|_| ())
    }

    fn machine(&self, operation: &str, name: &str) -> Result<()> {
        let mut values = args(&["machine", operation, "--name", name]);
        if operation == "delete" {
            values.push("--force".into());
        }
        self.command(values)
    }

    fn unchanged_base(&self) -> Result<()> {
        let bytes = fs::read(&self.config.definition.path).with_context(|| {
            format!(
                "could not reread definition {}",
                self.config.definition.path.display()
            )
        })?;
        let output = self.smolvm.capture(&args(&["--version"]))?;
        if !output.status.success() {
            bail!("could not refresh SmolVM version: exit status {}. Use --verbose to display runtime output.", crate::smolvm::exit_code(output.status));
        }
        let version = std::str::from_utf8(&output.stdout)
            .context("SmolVM version is not UTF-8. Use --verbose to display runtime output.")?;
        if base_id(version, &bytes) != self.identity.base_id {
            bail!("the sandbox definition or SmolVM version changed; retry the command");
        }
        Ok(())
    }

    fn locks(&self) -> Result<(FileLock, FileLock)> {
        let purge = FileLock::acquire(&self.config.locks_dir.join("artifacts.lock"))?;
        validate_generation(&self.config.state_root)?;
        self.unchanged_base()?;
        let workspace = FileLock::acquire(
            &self
                .config
                .locks_dir
                .join(format!("workspace-{}.lock", self.path_hash)),
        )?;
        Ok((purge, workspace))
    }

    fn label(values: &mut Vec<OsString>, key: &str, value: &str) {
        pair(values, "--label", format!("SmolSandbox.{key}={value}"));
    }

    fn creation_arguments(
        &self,
        values: &mut Vec<OsString>,
        inputs: &CreationInputs,
    ) -> Result<()> {
        #[derive(Serialize)]
        struct BaseInputs<'a> {
            version: u8,
            smolvm_version: &'a str,
            definition_sha256: String,
            definition_path: &'a str,
            harness: &'a str,
        }
        let base_inputs = serde_json::to_string(&BaseInputs {
            version: 1,
            smolvm_version: self.smolvm.version.trim_end_matches(['\r', '\n']),
            definition_sha256: domain::hash_bytes(&self.config.definition.bytes),
            definition_path: self
                .config
                .definition
                .path
                .to_str()
                .context("definition path is not UTF-8")?,
            harness: self.config.definition.profile.id(),
        })?;
        Self::label(values, "base-inputs", &base_inputs);
        Self::label(values, "machine-inputs", &inputs.metadata()?);
        inputs.append_arguments(values);
        Ok(())
    }

    fn ensure_base(&self, inventory: &Inventory) -> Result<()> {
        private_dir(&self.config.harness_home)?;
        fs::create_dir_all(&self.config.artifacts_dir)?;
        if regular_nonempty(&self.artifact)? {
            println!("Reusing cached base generation {}.", self.identity.base_id);
            return Ok(());
        }
        println!(
            "Building base generation {} ({}).",
            self.identity.base_id,
            self.smolvm.version.trim()
        );
        if let Some(machine) = inventory
            .iter()
            .find(|machine| machine.name == self.builder)
        {
            machine.ensure_ownership_consistent()?;
        } else {
            let mut values = args(&["machine", "create", "--name", &self.builder]);
            Self::label(&mut values, "kind", "builder");
            Self::label(&mut values, "base-id", &self.identity.base_id);
            self.creation_arguments(
                &mut values,
                &CreationInputs {
                    workspace_path: None,
                    options: vec![format!(
                        "--smolfile={}",
                        self.config.definition.path.display()
                    )],
                },
            )?;
            self.command(values)?;
        }
        if let Err(error) = self.machine("stop", &self.builder) {
            eprintln!(
                "WARNING: could not stop builder {}: {error:#}",
                self.builder
            );
        }
        self.machine("start", &self.builder)?;
        self.machine("stop", &self.builder)?;
        let staging = tempfile::Builder::new()
            .prefix(".codex-build-")
            .tempdir_in(&self.config.artifacts_dir)?;
        let temporary_base = staging.path().join("artifact");
        let mut values = args(&["pack", "create", "--from-vm", &self.builder, "-o"]);
        values.push(temporary_base.as_os_str().to_owned());
        self.command(values)?;
        let temporary_artifact = temporary_base.with_extension("smolmachine");
        if !regular_nonempty(&temporary_artifact)? {
            bail!("SmolVM pack produced no artifact; the previous cache was preserved");
        }
        let has_manifest = temporary_base.exists();
        if has_manifest && !regular_nonempty(&temporary_base)? {
            bail!("SmolVM produced an invalid artifact manifest");
        }
        fs::rename(&temporary_artifact, &self.artifact)
            .context("could not publish prepared artifact")?;
        if has_manifest {
            fs::rename(&temporary_base, &self.artifact_base)
                .context("could not publish artifact manifest")?;
        }
        Ok(())
    }

    fn ensure_login(&self, inventory: &Inventory) -> Result<()> {
        if self.config.definition.profile.login().is_none() {
            return Ok(());
        }
        if let Some(machine) = inventory.iter().find(|machine| machine.name == self.login) {
            machine.ensure_ownership_consistent()?;
            return Ok(());
        }
        let mut values = args(&["machine", "create", "--name", &self.login]);
        Self::label(&mut values, "kind", "login");
        Self::label(&mut values, "base-id", &self.identity.base_id);
        Self::label(&mut values, "revision", REVISION);
        let mut options = vec![
            format!("--from={}", self.artifact.display()),
            format!(
                "--volume={}:{}",
                self.config.harness_home.display(),
                self.config.definition.profile.guest_home()
            ),
        ];
        for host in self.config.definition.profile.login_hosts() {
            options.push(format!("--allow-host={host}"));
        }
        self.creation_arguments(
            &mut values,
            &CreationInputs {
                workspace_path: None,
                options,
            },
        )?;
        self.command(values)
    }

    fn create_workspace(&self) -> Result<()> {
        let mut values = args(&["machine", "create", "--name", &self.identity.desired_name]);
        for (key, value) in [
            ("kind", "workspace"),
            ("base-id", &self.identity.base_id),
            ("revision", REVISION),
            ("workspace-sha256", &self.identity.workspace_hash),
            ("workspace-path-sha256", &self.path_hash),
            ("configuration", self.configuration),
        ] {
            Self::label(&mut values, key, value);
        }
        self.creation_arguments(&mut values, &self.workspace_inputs)?;
        self.command(values)
    }

    fn caches(&self) -> Result<()> {
        fs::create_dir_all(&self.config.state_root)?;
        let generation = serde_json::json!({"version": 1, "base_id": self.identity.base_id, "revision": REVISION});
        atomic_write(
            &self.config.state_root.join("generation.json"),
            &serde_json::to_vec(&generation)?,
        )?;
        atomic_write(
            &self.config.state_root.join("base-id"),
            format!("{}\n", self.identity.base_id).as_bytes(),
        )?;
        atomic_write(
            &self.config.state_root.join("machine-revision"),
            format!("{REVISION}\n").as_bytes(),
        )?;
        Ok(())
    }

    fn remove_builders(&self) -> Result<()> {
        let inventory = self.smolvm.inventory()?;
        let pattern = Regex::new(r"^codex-builder-([0-9a-f]{12})$")?;
        for machine in inventory {
            machine.ensure_ownership_consistent()?;
            let artifact = if machine.name == self.builder {
                self.artifact.clone()
            } else if let Some(found) = pattern.captures(&machine.name) {
                self.config
                    .artifacts_dir
                    .join(format!("codex-devtools-{}.smolmachine", &found[1]))
            } else {
                continue;
            };
            if machine.state.eq_ignore_ascii_case("running") {
                continue;
            }
            if !regular_nonempty(&artifact)? {
                continue;
            }
            if let Err(error) = self.machine("stop", &machine.name) {
                eprintln!(
                    "WARNING: could not stop builder {} before deletion: {error:#}",
                    machine.name
                );
            }
            self.machine("delete", &machine.name)?;
            ports::remove(&self.config.state_root, &machine.name)?;
        }
        Ok(())
    }

    fn recovery_command(&self, options: &Options, action: &str, mode: Option<&str>) -> String {
        let quote = |value: &str| shell_argument(value, cfg!(windows));
        let mut command = format!("smolsbx {action}");
        if let Some(mode) = mode {
            command.push(' ');
            command.push_str(mode);
        }
        command.push_str(&format!(
            " --smolfile {} --smolvm {}",
            quote(
                self.config
                    .definition
                    .path
                    .to_str()
                    .expect("validated definition path")
            ),
            shell_path_argument(&self.smolvm.path)
        ));
        for host in &options.allow_hosts {
            command.push_str(&format!(" --allow-host {}", quote(host)));
        }
        if action == "start" && self.config.definition.profile == Profile::T3Code {
            let port = options.t3_port.as_deref().unwrap_or("3773");
            command.push_str(&format!(" --t3-port {port} --port {port}"));
        }
        command.push(' ');
        command.push_str(&quote(
            self.config
                .workspace
                .to_str()
                .expect("validated workspace path"),
        ));
        command
    }

    fn upgrade_guidance(&self) -> String {
        format!(
            "Executable updates preserve the selected definition; replacement uses that definition unchanged.\nTemplate adoption is separate: follow RUST-APPLICATION.md#template-adoption to generate the {} profile into a new, nonexisting file, compare it with {}, then explicitly select or edit the desired definition.",
            self.config.definition.profile.id(),
            self.config.definition.path.display()
        )
    }

    fn replacement_plan(&self, desired_exists: bool, stale: &[&domain::Classified]) {
        println!(
            "Replacement plan: {} desired workspace machine {}.",
            if desired_exists { "reuse" } else { "create" },
            self.identity.desired_name
        );
        for item in stale {
            println!(
                "Eligible stale deletion candidate: {} ({}).",
                item.machine.name, item.machine.state
            );
        }
        if stale.is_empty() {
            println!("No stale machines are scheduled for deletion.");
        } else {
            println!("Replacement readiness is verified before deleting stale machines. Deletion discards guest-local writable disk state; mounted project files, the selected definition, and the persistent harness home remain.");
        }
    }

    fn reconcile(&self, options: &Options, requested_ports: &[u16]) -> Result<()> {
        let inventory = self.smolvm.inventory()?;
        let classification = domain::classify(&inventory, &self.identity);
        let desired = classification
            .iter()
            .find(|item| item.category == Category::Desired);
        let stale: Vec<_> = classification
            .iter()
            .filter(|item| item.category == Category::Stale)
            .collect();
        let ambiguous: Vec<_> = classification
            .iter()
            .filter(|item| item.category == Category::Ambiguous)
            .collect();
        if options.check {
            println!("Desired workspace machine: {}", self.identity.desired_name);
            println!(
                "Selected: {}",
                desired
                    .map(|item| item.machine.name.as_str())
                    .unwrap_or("none")
            );
            for item in stale.iter().chain(ambiguous.iter()) {
                println!(
                    "  {} ({}, {}): {}",
                    item.machine.name, item.machine.state, item.source, item.reason
                );
            }
            if !ambiguous.is_empty() {
                println!("Replacement is blocked by ambiguous ownership; inspect the conflicting machine names and ownership labels in SmolVM inventory. Resolve the ownership conflict before replacement.");
            } else if !stale.is_empty() {
                self.replacement_plan(desired.is_some(), &stale);
                if stale.iter().any(|item| item.machine.running()) {
                    println!("Running stale machines require stopping first or explicit --force authorization.");
                    println!(
                        "After stopping the stale machines: {}",
                        self.recovery_command(options, "repair", Some("--replace-stale"))
                    );
                    println!(
                        "To authorize stopping them during replacement: {}",
                        self.recovery_command(options, "repair", Some("--replace-stale --force"))
                    );
                } else {
                    println!(
                        "Next: {}",
                        self.recovery_command(options, "repair", Some("--replace-stale"))
                    );
                }
            } else {
                println!("No stale workspace machines require replacement.");
                println!("Next: {}", self.recovery_command(options, "start", None));
            }
            println!("{}", self.upgrade_guidance());
            return Ok(());
        }
        for item in stale.iter().chain(ambiguous.iter()) {
            eprintln!(
                "Workspace candidate: {} ({}, {}): {}",
                item.machine.name, item.machine.state, item.source, item.reason
            );
        }
        if !options.replace_stale {
            if desired.is_none() && (!stale.is_empty() || !ambiguous.is_empty()) {
                eprintln!("{}", self.upgrade_guidance());
                eprintln!(
                    "Read-only inspection: run {}",
                    self.recovery_command(options, "repair", Some("--check"))
                );
                if !ambiguous.is_empty() {
                    bail!("no machine matches the selected workspace identity; resolve ambiguous ownership before replacement; no machines were created or deleted");
                }
                bail!("no machine matches the selected workspace identity; explicit replacement is required to preserve existing machines until the desired replacement passes readiness checks; no machines were created or deleted");
            }
            if let Some(desired) = desired {
                if options.command == Command::Start {
                    ports::prepare(
                        &self.config.state_root,
                        &desired.machine,
                        &self.identity.workspace_hash,
                        requested_ports,
                        true,
                    )?;
                }
                if !stale.is_empty() || !ambiguous.is_empty() {
                    eprintln!("WARNING: selected the desired machine, but other workspace candidates remain.");
                }
                println!("Recovered workspace machine {}.", desired.machine.name);
            } else {
                self.ensure_base(&inventory)?;
                self.create_workspace()?;
            }
            if !regular_nonempty(&self.artifact)? {
                self.ensure_base(&inventory)?;
            }
            if options.command == Command::Build {
                self.ensure_login(&inventory)?;
            }
        } else {
            if !ambiguous.is_empty() {
                bail!("refusing replacement because workspace ownership is ambiguous");
            }
            for item in &stale {
                if item.machine.state.eq_ignore_ascii_case("running") && !options.force {
                    bail!(
                        "stale machine {} is running; rerun with --force",
                        item.machine.name
                    );
                }
            }
            self.replacement_plan(desired.is_some(), &stale);
            println!("{}", self.upgrade_guidance());
            self.ensure_base(&inventory).context(
                "could not prepare desired base; stale workspace machines were left unchanged",
            )?;
            if desired.is_none() {
                if let Err(error) = self.create_workspace() {
                    match self.smolvm.inventory() {
                        Ok(fresh)
                            if fresh
                                .iter()
                                .any(|machine| machine.name == self.identity.desired_name) =>
                        {
                            eprintln!("WARNING: desired machine {} was registered despite creation failure and was preserved for inspection.", self.identity.desired_name);
                        }
                        Err(refresh) => {
                            eprintln!("WARNING: could not inspect the failed creation: {refresh:#}")
                        }
                        _ => {}
                    }
                    return Err(error).context("could not create desired replacement; stale workspace machines were left unchanged");
                }
            }
            let fresh = self.smolvm.inventory().context(
                "could not refresh inventory; stale workspace machines were left unchanged",
            )?;
            let fresh_classification = domain::classify(&fresh, &self.identity);
            if fresh_classification
                .iter()
                .any(|item| item.category == Category::Ambiguous)
            {
                bail!("refusing cleanup because refreshed workspace ownership is ambiguous");
            }
            self.unchanged_base()?;
            if !regular_nonempty(&self.artifact)? {
                bail!("desired replacement artifact disappeared; stale machines were preserved");
            }
            let replacement = domain::verify_readiness(&fresh, &self.identity)
                .context("desired replacement is not ready; stale machines were preserved")?;
            println!(
                "Verified desired workspace machine {} ({}).",
                replacement.name, replacement.state
            );
            let mut eligible = Vec::new();
            for selected in stale {
                let refreshed = fresh_classification
                    .iter()
                    .find(|item| {
                        item.machine.name == selected.machine.name
                            && item.category == Category::Stale
                    })
                    .with_context(|| {
                        format!(
                            "stale machine {} is no longer eligible for cleanup",
                            selected.machine.name
                        )
                    })?;
                if refreshed.machine.state.eq_ignore_ascii_case("running") && !options.force {
                    bail!(
                        "stale machine {} is now running; rerun with --force",
                        refreshed.machine.name
                    );
                }
                eligible.push(refreshed);
            }
            let count = eligible.len();
            for (removed, item) in eligible.into_iter().enumerate() {
                if item.machine.state.eq_ignore_ascii_case("running") {
                    self.machine("stop", &item.machine.name).with_context(|| format!("could not stop stale workspace machine {}; {removed} deletion(s) completed, {} machine(s) remain unprocessed; compatibility caches were not changed", item.machine.name, count - removed))?;
                }
                self.machine("delete", &item.machine.name).with_context(|| format!("could not delete stale workspace machine {}; {removed} deletion(s) completed, {} machine(s) remain unprocessed; compatibility caches were not changed", item.machine.name, count - removed))?;
                ports::remove(&self.config.state_root, &item.machine.name).with_context(|| format!("stale machine {} was deleted but its local port state could not be removed; {} deletion(s) completed, {} machine(s) remain unprocessed; compatibility caches were not changed", item.machine.name, removed + 1, count - removed - 1))?;
            }
        }
        if let Err(error) = self.remove_builders() {
            eprintln!("WARNING: temporary builder cleanup failed: {error:#}");
        }
        self.caches()
    }

    fn selected(&self) -> Result<Machine> {
        let inventory = self.smolvm.inventory()?;
        let classified = domain::classify(&inventory, &self.identity);
        let machine = classified
            .into_iter()
            .find(|item| {
                item.category == Category::Desired
                    && item.machine.name == self.identity.desired_name
            })
            .context("machine no longer matches the selected managed workspace identity")?
            .machine;
        machine.port_info()?;
        Ok(machine)
    }

    fn reconcile_ports(&self, requested: &[u16]) -> Result<bool> {
        let selected = self.selected()?;
        let action = ports::prepare(
            &self.config.state_root,
            &selected,
            &self.identity.workspace_hash,
            requested,
            false,
        )?;
        match action {
            PortAction::Running => Ok(true),
            PortAction::Skip => Ok(false),
            PortAction::Update(removable) => {
                let mut values = args(&["machine", "update", "--name", &selected.name]);
                for port in removable {
                    pair(&mut values, "--remove-port", format!("{port}:{port}"));
                }
                for port in requested {
                    pair(&mut values, "--port", port.to_string());
                }
                self.command(values)
                    .context("could not reconcile ports; the recovery journal was retained")?;
                let fresh = self.selected()?;
                let (state, count, created_at) = fresh.port_info()?;
                if Some(created_at) != selected.created_at {
                    bail!("machine was replaced during port reconciliation");
                }
                if !matches!(state.as_str(), "created" | "stopped") {
                    bail!("machine changed lifecycle state during port reconciliation");
                }
                if count != requested.len() as u64 {
                    bail!(
                        "machine reports {count} port mappings after reconciliation; expected {}",
                        requested.len()
                    );
                }
                ports::commit(
                    &self.config.state_root,
                    &fresh,
                    &self.identity.workspace_hash,
                    requested,
                )?;
                Ok(false)
            }
        }
    }

    fn verify_t3_workspace(&self, machine: &Machine) -> Result<()> {
        machine.ensure_ownership_consistent()?;
        let metadata = crate::metadata::Metadata::inspect(machine, Some("workspace"));
        if machine.name != self.identity.desired_name
            || machine.label(0) != "workspace"
            || machine.label(1) != self.identity.base_id
            || machine.label(2) != REVISION
            || machine.label(3) != self.identity.workspace_hash
            || machine.label(4) != self.path_hash
            || metadata.status != "complete"
            || metadata
                .base
                .as_ref()
                .is_none_or(|base| base.harness != "t3code")
        {
            bail!("cannot establish T3 Code workspace ownership and state mount for machine {}; inspect its ownership and creation metadata", machine.name);
        }
        Ok(())
    }

    fn t3_workspace_from_inventory(&self) -> Result<Machine> {
        let machine = self
            .smolvm
            .inventory()?
            .into_iter()
            .find(|machine| machine.name == self.identity.desired_name)
            .with_context(|| {
                format!(
                    "T3 Code machine {} is missing from inventory",
                    self.identity.desired_name
                )
            })?;
        self.verify_t3_workspace(&machine)?;
        Ok(machine)
    }

    fn stop_t3_workspace(&self, server: bool) -> Result<()> {
        let _artifacts = FileLock::acquire(&self.config.locks_dir.join("artifacts.lock"))?;
        let _workspace = FileLock::acquire(
            &self
                .config
                .locks_dir
                .join(format!("workspace-{}.lock", self.path_hash)),
        )?;
        let machine = self.t3_workspace_from_inventory()?;
        if machine.normalized_state().as_deref() == Some("stopped") {
            return Ok(());
        }
        if !machine.running() {
            bail!(
                "cannot establish T3 Code machine {} shutdown state",
                machine.name
            );
        }
        if server {
            if let Err(error) = self.command(args(&[
                "machine",
                "exec",
                "--name",
                &machine.name,
                "--",
                "/usr/local/bin/smolsbx-t3-stop",
            ])) {
                eprintln!("WARNING: T3 Code guest shutdown helper failed: {error:#}");
            }
        }
        self.machine("stop", &machine.name)?;
        if self
            .t3_workspace_from_inventory()?
            .normalized_state()
            .as_deref()
            != Some("stopped")
        {
            bail!("could not verify T3 Code machine {} stopped", machine.name);
        }
        Ok(())
    }

    fn seed(&self, machine: &str) -> Result<()> {
        let profile = self.config.definition.profile;
        let seed = profile.seed_path();
        let command = format!(
            "if [ -d {seed} ]; then cp -r --update=none {seed}/. {}/; fi",
            profile.guest_home()
        );
        self.command(args(&[
            "machine", "exec", "--name", machine, "--", "sh", "-lc", &command,
        ]))
    }

    fn guest(
        &self,
        machine: &str,
        command: Vec<OsString>,
        extra: &[OsString],
        secrets: &[&str],
    ) -> Result<i32> {
        let mut values = args(&["machine", "exec", "--name", machine, "-it"]);
        values.push("--".into());
        values.extend(command);
        values.extend_from_slice(extra);
        self.smolvm.interactive(&values, secrets)
    }

    fn clean(&self, workspace_only: bool) -> Result<()> {
        let inventory = self.smolvm.inventory()?;
        let base = &self.identity.base_id;
        let builder = Regex::new(&format!(r"^codex-builder-{base}$"))?;
        let login = Regex::new(&format!(r"^codex-login-{base}-r[0-9]+$"))?;
        let workspace = Regex::new(&format!(r"^codex-workspace-{base}-r[0-9]+-[0-9a-f]{{12}}$"))?;
        let mut selected = Vec::new();
        for machine in inventory {
            machine.ensure_ownership_consistent()?;
            let kind = machine.label(0);
            let label_base = machine.label(1);
            let revision = machine.label(2);
            let hash = machine.label(3);
            let path = machine.label(4);
            let configuration = machine.label(5);
            let managed = machine.has_ownership_labels();
            let valid_revision =
                !revision.is_empty() && revision.bytes().all(|byte| byte.is_ascii_digit());
            let valid_hash = is_hex(hash, 64);
            let chosen = if workspace_only {
                if path != self.path_hash {
                    false
                } else {
                    if kind != "workspace"
                        || !is_hex(label_base, 12)
                        || !valid_revision
                        || !valid_hash
                        || !matches!(configuration, "default" | "custom")
                        || machine.name
                            != format!(
                                "codex-workspace-{label_base}-r{revision}-{}",
                                hash.get(..12).unwrap_or("")
                            )
                    {
                        bail!(
                            "refusing to clean {} because its managed labels are contradictory",
                            machine.name
                        );
                    }
                    true
                }
            } else if builder.is_match(&machine.name)
                || login.is_match(&machine.name)
                || (kind == "workspace" && label_base == base && valid_revision && valid_hash)
            {
                true
            } else if workspace.is_match(&machine.name) {
                if managed {
                    bail!(
                        "refusing to clean {} because its managed labels are contradictory",
                        machine.name
                    );
                }
                true
            } else {
                if machine
                    .name
                    .starts_with(&format!("codex-workspace-{base}-r"))
                    && managed
                {
                    bail!(
                        "refusing to clean {} because its managed labels are contradictory",
                        machine.name
                    );
                }
                false
            };
            if chosen {
                selected.push(machine.name);
            }
        }
        let mut removed = 0;
        for machine in &selected {
            println!("Deleting VM: {machine}");
            if let Err(error) = self.machine("stop", machine) {
                eprintln!("WARNING: could not stop machine {machine} before deletion: {error:#}");
            }
            self.machine("delete", machine).with_context(|| format!("cleanup stopped after {removed} deletion(s); later machines and artifacts were preserved"))?;
            removed += 1;
            ports::remove(&self.config.state_root, machine)?;
        }
        if !workspace_only {
            remove_if_exists(&self.artifact_base)?;
            remove_if_exists(&self.artifact)?;
            remove_if_exists(&self.config.state_root.join("base-id"))?;
            remove_if_exists(&self.config.state_root.join("machine-revision"))?;
            remove_if_exists(&self.config.state_root.join("generation.json"))?;
            println!("Removed {removed} VM(s) and the cached artifact.");
        } else {
            println!(
                "Removed {removed} workspace VM(s) for {}.",
                self.config.workspace.display()
            );
        }
        println!(
            "Preserved harness state: {}",
            self.config.harness_home.display()
        );
        Ok(())
    }

    fn purge(&self, policy: PurgePolicy, after_build: bool) -> Result<i32> {
        let _lock = FileLock::acquire(&self.config.locks_dir.join("artifacts.lock"))?;
        validate_generation(&self.config.state_root)?;
        self.unchanged_base()?;
        let inventory = self.smolvm.inventory()?;
        let plan = domain::build_purge_plan(
            &inventory,
            &self.identity.base_id,
            &self.config.artifacts_dir,
            policy,
        )?;
        if policy == PurgePolicy::Conservative && plan.has_alternate {
            eprintln!("WARNING: parallel configurations exist for the current generation; no machines or artifacts were removed. Use purge --force or purge --force-all to select a wider policy.");
            return Ok(if after_build { 0 } else { 3 });
        }
        for machine in &plan.running_machines {
            println!(
                "Preserving running machine and artifact generation {}: {}",
                machine.base_id, machine.name
            );
        }
        self.unchanged_base()?;
        let fresh = self.smolvm.inventory()?;
        let refreshed = domain::build_purge_plan(
            &fresh,
            &self.identity.base_id,
            &self.config.artifacts_dir,
            policy,
        )?;
        if plan != refreshed {
            bail!("managed inventory or artifacts changed before deletion; nothing was removed");
        }
        let mut removed = 0;
        for machine in &plan.selected_machines {
            self.machine("delete", &machine.name).with_context(|| {
                format!(
                    "purge stopped after {removed} machine deletion(s); no artifacts were removed"
                )
            })?;
            removed += 1;
            ports::remove(&self.config.state_root, &machine.name)?;
        }
        let after = self.smolvm.inventory()?;
        let managed = domain::managed_inventory(&after, &self.identity.base_id)?;
        if managed.iter().any(|machine| {
            machine.state == "running" && plan.selected_generations.contains(&machine.base_id)
        }) {
            bail!("running machines now protect selected artifact generations; artifacts were preserved");
        }
        self.unchanged_base()?;
        if !plan.recovery_only && !regular_nonempty(&self.artifact)? {
            bail!("current artifact disappeared; superseded artifacts were preserved");
        }
        let mut removed_artifacts = 0;
        for artifact in &plan.selected_artifacts {
            let path = &artifact.path;
            let parent = path.parent().context("artifact candidate has no parent")?;
            if parent != self.config.artifacts_dir.canonicalize()?
                || artifact.base_id == self.identity.base_id
                || !regular_artifact_candidate(path)?
            {
                bail!(
                    "artifact candidate changed or escaped managed scope: {}",
                    path.display()
                );
            }
            fs::remove_file(path).with_context(|| format!("purge stopped after {removed_artifacts} artifact deletion(s); later artifacts were preserved"))?;
            removed_artifacts += 1;
        }
        println!("Removed {removed} machine(s), {} generation(s), and {removed_artifacts} artifact file(s).", plan.selected_generations.len());
        Ok(0)
    }
}

fn is_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn base_id(version: &str, bytes: &[u8]) -> String {
    let mut input = version.trim_end_matches(['\r', '\n']).as_bytes().to_vec();
    input.push(b'\n');
    input.extend_from_slice(bytes);
    domain::hash_bytes(&input)[..12].to_owned()
}

fn validate_generation(state_root: &Path) -> Result<()> {
    let path = state_root.join("generation.json");
    match fs::read(&path) {
        Ok(bytes) => {
            let state: serde_json::Value = serde_json::from_slice(&bytes).with_context(|| {
                format!("invalid application generation state in {}", path.display())
            })?;
            if state.get("version").and_then(serde_json::Value::as_u64) != Some(1) {
                bail!(
                    "unsupported application state version in {}; state was preserved",
                    path.display()
                );
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("could not inspect application generation state"),
    }
    Ok(())
}

struct StopGuard<'a, 'b> {
    lifecycle: &'a Lifecycle<'b>,
    name: String,
    active: bool,
}

impl StopGuard<'_, '_> {
    fn finish(mut self, result: Result<i32>, t3_server: bool) -> Result<i32> {
        let cleanup = if self.active {
            if self.lifecycle.config.definition.profile == Profile::T3Code {
                self.lifecycle.stop_t3_workspace(t3_server)
            } else {
                self.lifecycle.machine("stop", &self.name)
            }
        } else {
            Ok(())
        };
        self.active = false;
        if let Err(error) = cleanup {
            eprintln!("WARNING: could not stop machine {}: {error:#}", self.name);
            return match result {
                Ok(0) => Ok(1),
                other => other,
            };
        }
        result
    }
}

impl Drop for StopGuard<'_, '_> {
    fn drop(&mut self) {
        if self.active {
            if let Err(error) = self.lifecycle.machine("stop", &self.name) {
                eprintln!(
                    "WARNING: cleanup could not stop machine {}: {error:#}",
                    self.name
                );
            }
        }
    }
}

pub fn run(options: &Options) -> Result<i32> {
    if options.command == Command::Remove {
        return crate::removal::run(options);
    }
    if options.command == Command::List {
        return list(options);
    }
    if options.command == Command::CreateConfig {
        let harness = options
            .harness
            .as_deref()
            .context("create-config requires --harness")?;
        crate::config::create_config(harness, options.file.as_deref())?;
        return Ok(0);
    }
    if matches!(
        options.command,
        Command::UpdateConfig | Command::ResetConfig
    ) {
        let path = crate::config::select_existing_definition(options)?;
        if options.command == Command::UpdateConfig {
            config_adoption::update(&path)?;
        } else {
            let harness = options
                .harness
                .as_deref()
                .context("reset-config requires --harness")?;
            config_adoption::reset(&path, Profile::parse(harness)?)?;
        }
        return Ok(0);
    }
    let config = Config::resolve(options)?;
    if matches!(options.command, Command::Build | Command::Start) {
        if let TemplateMatch::Historical(profile) = classify(&config.definition.bytes) {
            let path = &config.definition.path;
            eprintln!(
                "WARNING: {} matches an older shipped template for {}. To update, run smolsbx update-config --smolfile {}",
                path.display(),
                profile.display_name(),
                shell_path_argument(path)
            );
        }
    }
    let t3 = config.definition.profile == Profile::T3Code;
    let t3_port = options.t3_port.as_deref().unwrap_or("3773");
    let mut t3_publish_host = "127.0.0.1".to_owned();
    if options.command == Command::Start {
        if !t3 && options.t3_port.is_some() {
            bail!("--t3-port requires the T3 Code profile");
        }
        if t3 {
            if !options.ports.iter().any(|port| port == t3_port) {
                bail!("T3 Code requires an explicit matching port. Run smolsbx start --smolfile {} --t3-port {t3_port} --port {t3_port} {}", shell_path_argument(&config.definition.path), shell_path_argument(&config.workspace));
            }
            if !options.harness_args.is_empty()
                && !(options.harness_args.len() == 1
                    && (options.harness_args[0] == "--help"
                        || options.harness_args[0] == "--version"))
            {
                bail!("T3 Code accepts only --help or --version as guest arguments; use --t3-port to select the server port");
            }
            if let Some(address) = env::var_os("SMOLVM_PUBLISH_ADDR") {
                let ip = address
                    .to_str()
                    .and_then(|value| value.parse::<std::net::IpAddr>().ok())
                    .filter(|ip| ip.is_loopback())
                    .context("T3 Code requires a loopback SMOLVM_PUBLISH_ADDR")?;
                t3_publish_host = match ip {
                    std::net::IpAddr::V4(ip) => ip.to_string(),
                    std::net::IpAddr::V6(ip) => format!("[{ip}]"),
                };
            }
        }
    }
    validate_generation(&config.state_root)?;
    println!(
        "Selected definition: {} ({})",
        config.definition.path.display(),
        config.definition.profile.display_name()
    );
    if options.command == Command::Login && config.definition.profile.login().is_none() {
        bail!(
            "{} has no separate login workflow. {}",
            config.definition.profile.display_name(),
            config.definition.profile.authentication_hint()
        );
    }
    let smolvm = Smolvm::discover(options.smolvm.as_deref(), options.verbose)?;
    let lifecycle = Lifecycle::new(&config, &smolvm, options)?;
    if options.command == Command::Repair && options.check {
        lifecycle.reconcile(options, &[])?;
        return Ok(0);
    }
    smolvm.preflight()?;
    match options.command {
        Command::Build | Command::Repair | Command::Start => {
            let requested: BTreeSet<u16> = options
                .ports
                .iter()
                .map(|port| port.parse::<u16>())
                .collect::<std::result::Result<_, _>>()?;
            if requested.len() > 64 {
                bail!("at most 64 distinct ports may be requested");
            }
            let requested: Vec<u16> = requested.into_iter().collect();
            let _t3_lock = if t3 {
                Some(
                    FileLock::acquire_timeout(
                        &config
                            .locks_dir
                            .join(format!("t3code-{}.lock", lifecycle.path_hash)),
                        std::time::Duration::ZERO,
                    )
                    .context("T3 Code workspace has an active session")?,
                )
            } else {
                None
            };
            let locks = lifecycle.locks()?;
            if t3 && options.command == Command::Start {
                for machine in smolvm.inventory()? {
                    if machine.name == lifecycle.identity.desired_name {
                        lifecycle.verify_t3_workspace(&machine)?;
                    }
                    if matches!(
                        machine.normalized_state().as_deref(),
                        Some("stopped" | "created")
                    ) {
                        continue;
                    }
                    let metadata = crate::metadata::Metadata::inspect(&machine, Some("workspace"));
                    let same_state = metadata.machine.as_ref().is_some_and(|inputs| {
                        inputs.options.iter().any(|option| {
                            option
                                == &format!(
                                    "--volume={}:{}",
                                    config.harness_home.display(),
                                    config.definition.profile.guest_home()
                                )
                        })
                    });
                    let ambiguous = machine.label(0) == "workspace"
                        || machine.has_label(3)
                        || machine.has_label(4)
                        || machine.ownership_conflicts()
                        || machine.name.starts_with("codex-workspace-")
                        || machine.name == lifecycle.identity.desired_name;
                    if same_state
                        || (ambiguous
                            && (machine.label(4) == lifecycle.path_hash
                                || machine.label(4).is_empty()
                                || machine.ownership_conflicts()
                                || (metadata.status != "complete"
                                    && metadata
                                        .base
                                        .as_ref()
                                        .is_none_or(|base| base.harness == "t3code"))))
                    {
                        bail!("cannot establish exclusive T3 Code state use: machine {} may still be running; stop the machine and retry", machine.name);
                    }
                }
            }
            if t3 {
                for directory in [
                    config.home.join("harness-home"),
                    config.home.join("harness-home/t3code"),
                    config.harness_home.clone(),
                    config.harness_home.join("t3"),
                    config.harness_home.join("t3/userdata"),
                    config.harness_home.join("t3/worktrees"),
                    config.harness_home.join("codex"),
                    config.harness_home.join("gh"),
                ] {
                    if fs::symlink_metadata(&directory)
                        .is_ok_and(|metadata| metadata.file_type().is_symlink())
                    {
                        bail!(
                            "refusing symlink T3 Code state directory {}",
                            directory.display()
                        );
                    }
                    private_dir(&directory)?;
                }
            } else {
                private_dir(&config.harness_home)?;
            }
            lifecycle.reconcile(options, &requested)?;
            if options.command == Command::Start {
                if t3 {
                    lifecycle.t3_workspace_from_inventory()?;
                }
                let running = lifecycle.reconcile_ports(&requested)?;
                if t3 && running {
                    bail!("cannot establish exclusive T3 Code state use: machine {} became running; stop the machine and retry", lifecycle.identity.desired_name);
                }
                let guard = StopGuard {
                    lifecycle: &lifecycle,
                    name: lifecycle.identity.desired_name.clone(),
                    active: !running,
                };
                if !running {
                    let start = lifecycle.machine("start", &lifecycle.identity.desired_name);
                    if t3 {
                        start.context("T3 Code machine startup failed; if the port is occupied, choose a different --t3-port and matching --port")?;
                    } else {
                        start?;
                    }
                }
                drop(locks);
                if !t3 {
                    if let Err(error) = lifecycle.seed(&lifecycle.identity.desired_name) {
                        eprintln!("WARNING: could not seed persistent harness state; continuing with existing contents: {error:#}");
                    }
                }
                let secrets: &[&str] =
                    if matches!(config.definition.profile, Profile::Codex | Profile::T3Code)
                        && env::var_os("OPENAI_API_KEY").is_some_and(|key| !key.is_empty())
                    {
                        &["OPENAI_API_KEY"]
                    } else {
                        &[]
                    };
                let mut launch = config.definition.profile.launch();
                if t3 {
                    launch.push(t3_port.into());
                    launch.push(t3_publish_host.into());
                }
                let result = lifecycle.guest(
                    &lifecycle.identity.desired_name,
                    launch,
                    &options.harness_args,
                    secrets,
                );
                let t3_server = t3 && options.harness_args.is_empty();
                return guard.finish(result, t3_server);
            }
            drop(locks);
            if options.command == Command::Build {
                if let Err(error) = lifecycle.purge(PurgePolicy::Conservative, true) {
                    eprintln!("WARNING: build completed; conservative purge failed: {error:#}");
                }
                if t3 {
                    println!(
                        "Ready: {}\nNext: {}",
                        lifecycle.artifact.display(),
                        lifecycle.recovery_command(options, "start", None)
                    );
                } else {
                    println!(
                        "Ready: {}\nNext: smolsbx login\n      smolsbx start {}",
                        lifecycle.artifact.display(),
                        config.workspace.display()
                    );
                }
            } else {
                println!(
                    "Workspace machine ready: {}",
                    lifecycle.identity.desired_name
                );
                println!("The guest harness has not been launched.");
                println!(
                    "Next: {}",
                    lifecycle.recovery_command(options, "start", None)
                );
            }
            Ok(0)
        }
        Command::Login => {
            let lock = FileLock::acquire(&config.locks_dir.join("artifacts.lock"))?;
            validate_generation(&config.state_root)?;
            lifecycle.unchanged_base()?;
            let inventory = smolvm.inventory()?;
            let machine = inventory
                .iter()
                .find(|machine| machine.name == lifecycle.login)
                .with_context(|| {
                    format!(
                        "login machine {} does not exist; run smolsbx build first",
                        lifecycle.login
                    )
                })?;
            machine.ensure_ownership_consistent()?;
            if machine.has_ownership_labels()
                && (machine.label(0) != "login"
                    || machine.label(1) != lifecycle.identity.base_id
                    || machine.label(2) != REVISION)
            {
                bail!(
                    "login machine {} has contradictory managed labels; no machine was started",
                    machine.name
                );
            }
            private_dir(&config.harness_home)?;
            let guard = StopGuard {
                lifecycle: &lifecycle,
                name: lifecycle.login.clone(),
                active: true,
            };
            lifecycle.machine("start", &lifecycle.login)?;
            drop(lock);
            if let Err(error) = lifecycle.seed(&lifecycle.login) {
                eprintln!("WARNING: could not seed persistent harness state: {error:#}");
            }
            let result = lifecycle.guest(
                &lifecycle.login,
                config
                    .definition
                    .profile
                    .login()
                    .context("profile has no login workflow")?,
                &[],
                &[],
            );
            guard.finish(result, false)
        }
        Command::Clean => {
            let _lock = FileLock::acquire(&config.locks_dir.join("artifacts.lock"))?;
            validate_generation(&config.state_root)?;
            lifecycle.unchanged_base()?;
            lifecycle.clean(options.workspace_only)?;
            Ok(0)
        }
        Command::Purge => lifecycle.purge(
            if options.force_all {
                PurgePolicy::ForceAll
            } else if options.force {
                PurgePolicy::Force
            } else {
                PurgePolicy::Conservative
            },
            false,
        ),
        Command::CreateConfig
        | Command::UpdateConfig
        | Command::ResetConfig
        | Command::List
        | Command::Remove => unreachable!(),
    }
}

fn list(options: &Options) -> Result<i32> {
    let (workspace, config) = Config::resolve_for_listing(options)?;
    let smolvm = Smolvm::discover(options.smolvm.as_deref(), options.verbose)?;
    let mut reference = crate::listing::Reference {
        definition: None,
        base_id: None,
        revision: REVISION.into(),
        workspace_sha256: None,
        desired_machine: None,
    };
    if let Some(config) = &config {
        let lifecycle = Lifecycle::new(config, &smolvm, options)?;
        reference.definition = Some(config.definition.path.clone());
        reference.base_id = Some(lifecycle.identity.base_id);
        reference.workspace_sha256 = Some(lifecycle.identity.workspace_hash);
        reference.desired_machine = Some(lifecycle.identity.desired_name);
    }
    let inventory = smolvm.inventory()?;
    crate::listing::report(&inventory, &workspace, reference, options.all).print(options.format)?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_arguments_quote_metacharacters_for_posix_and_powershell() {
        let value = "a path\\O'Reilly;$HOME`\"&()";
        assert_eq!(
            shell_argument(value, false),
            "'a path\\O'\"'\"'Reilly;$HOME`\"&()'"
        );
        assert_eq!(
            shell_argument(value, true),
            "'a path\\O''Reilly;$HOME`\"&()'"
        );
        assert_eq!(shell_argument("", false), "''");
        assert_eq!(shell_argument("", true), "''");
        assert_eq!(shell_argument("‘’‚‛", true), "'‘‘’’‚‚‛‛'");
    }

    #[cfg(unix)]
    #[test]
    fn recovery_runtime_path_preserves_non_utf8_bytes() {
        use std::os::unix::ffi::OsStringExt;

        let cases: &[(&[u8], &str)] = &[
            (b"/tmp/\xff smolvm", "'/tmp/'\"$(printf '\\377')\"' smolvm'"),
            (
                b"/tmp/\xff\xfe",
                "'/tmp/'\"$(printf '\\377')\"\"$(printf '\\376')\"",
            ),
            (
                b"/tmp/caf\xc3\xa9\n\xff\nsmolvm\n",
                "'/tmp/café\n'\"$(printf '\\377')\"'\nsmolvm\n'",
            ),
            (
                b"/tmp/\xe2\x82",
                "'/tmp/'\"$(printf '\\342')\"\"$(printf '\\202')\"",
            ),
        ];
        for (bytes, expected) in cases {
            let path = PathBuf::from(OsString::from_vec(bytes.to_vec()));
            assert_eq!(shell_path_argument(&path), *expected);
        }
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_definition_path_is_rejected_without_filesystem_setup_or_writes() {
        use std::os::unix::ffi::OsStringExt;

        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let definition_path = root
            .path()
            .join(OsString::from_vec(b"definition-\xff.smlbx".to_vec()));
        let config = Config {
            artifacts_dir: home.join("artifacts"),
            state_root: home.join("state"),
            locks_dir: home.join("locks"),
            harness_home: home.join("codex-home"),
            home,
            definition: crate::config::Definition::parse(
                definition_path,
                b"# codex-sandbox-harness: codex\nimage='debian'\n".to_vec(),
            )
            .unwrap(),
            workspace: root.path().join("workspace"),
        };
        let smolvm = Smolvm::for_test();
        let error = match Lifecycle::new(&config, &smolvm, &Options::default()) {
            Err(error) => error,
            Ok(_) => panic!("Lifecycle::new accepted a non-UTF-8 definition path"),
        };
        assert_eq!(error.to_string(), "definition path is not UTF-8");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }

    #[test]
    fn resolved_creation_options_share_arguments_metadata_and_fixed_resource_hashes() {
        let expected = [
            "--allow-host=a.example",
            "--allow-host=z.example",
            "--cpus=4",
            "--from=/artifacts/codex-devtools-abcdef123456.smolmachine",
            "--mem=12288",
            "--volume=/home/state:/root/.codex",
            "--volume=/work/project:/workspace/myrepo",
        ];
        for (memory, cpus, digest) in [
            (
                "12288",
                "4",
                "270e63a270263e932a5eea8b44f67b7fa02718034a9bb0caac9b7ee99c61d2a2",
            ),
            (
                "16384",
                "4",
                "7440d18ed91d2bee6ddd3144683b13dfe2a5fbaae5f1d2b5a2804c4f0c641877",
            ),
            (
                "12288",
                "8",
                "2395691f2e2edfca4c795b9ab7a1a7d954f1f50e4ac43fd57d9b2b64772572f3",
            ),
        ] {
            let inputs = CreationInputs::workspace(
                Path::new("/artifacts/codex-devtools-abcdef123456.smolmachine"),
                "/home/state",
                "/work/project",
                Profile::Codex,
                memory,
                cpus,
                &["a.example".into(), "z.example".into()],
            );
            assert_eq!(domain::hash_set(&inputs.options), digest);
            let metadata: serde_json::Value =
                serde_json::from_str(&inputs.metadata().unwrap()).unwrap();
            let expected: Vec<String> = expected
                .iter()
                .map(|value| match *value {
                    "--mem=12288" => format!("--mem={memory}"),
                    "--cpus=4" => format!("--cpus={cpus}"),
                    value => value.to_owned(),
                })
                .collect();
            assert_eq!(metadata["options"], serde_json::json!(expected));
            assert_eq!(metadata["workspace_path"], "/work/project");
            let mut arguments = Vec::new();
            inputs.append_arguments(&mut arguments);
            let actual: Vec<String> = arguments
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| {
                    format!(
                        "{}={}",
                        pair[0].to_str().unwrap(),
                        pair[1].to_str().unwrap()
                    )
                })
                .collect();
            assert_eq!(domain::canonical_set(&actual), expected);
        }
    }

    #[test]
    fn creation_metadata_preserves_complete_strings_and_canonical_option_sets() {
        let workspace = "C:\\projects\\space = 雪\trow\n\u{1b}";
        let mapping = format!("--volume={workspace}:/workspace/myrepo");
        let inputs = CreationInputs {
            workspace_path: Some(workspace.into()),
            options: vec![
                mapping.clone(),
                "--allow-host=z=one.example".into(),
                mapping.clone(),
                "--allow-host=a.example".into(),
            ],
        };
        let encoded = inputs.metadata().unwrap();
        assert!(!encoded.contains(['\t', '\n', '\u{1b}']));
        let decoded: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded["workspace_path"], workspace);
        assert_eq!(
            decoded["options"],
            serde_json::json!([
                "--allow-host=a.example",
                "--allow-host=z=one.example",
                mapping,
            ])
        );
        let mut arguments = Vec::new();
        inputs.append_arguments(&mut arguments);
        assert_eq!(
            arguments[1],
            OsString::from(format!("{workspace}:/workspace/myrepo"))
        );
        assert_eq!(arguments[3], "z=one.example");
    }

    #[test]
    fn selected_bytes_and_version_define_base_identity() {
        assert_eq!(base_id("smolvm 1", b"definition"), "671b6967f7c2");
        assert_eq!(
            base_id("smolvm 1\r\n", b"edited definition"),
            "f502705715c2"
        );
        assert_eq!(
            base_id("smolvm 1\n", b"definition"),
            base_id("smolvm 1", b"definition")
        );
        assert_ne!(
            base_id("smolvm 1", b"definition"),
            base_id("smolvm 1", b"edited definition")
        );
        assert_ne!(
            base_id("smolvm 1", b"definition"),
            base_id("smolvm 2", b"definition")
        );
    }

    #[test]
    fn cache_reuse_rejects_empty_artifacts() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("artifact");
        assert!(!regular_nonempty(&path).unwrap());
        fs::write(&path, b"").unwrap();
        assert!(regular_nonempty(&path).is_err());
        fs::write(&path, b"artifact").unwrap();
        assert!(regular_nonempty(&path).unwrap());
    }

    #[test]
    fn generation_validation_preserves_unknown_versions_and_corruption() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("generation.json");
        for bytes in [
            br#"{"version":2,"future_field":"preserve"}"#.as_slice(),
            br#"{"version":"1"}"#.as_slice(),
            b"{incomplete".as_slice(),
            b"[]".as_slice(),
        ] {
            fs::write(&path, bytes).unwrap();
            assert!(validate_generation(directory.path()).is_err());
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
        }
        fs::write(
            &path,
            br#"{"version":1,"base_id":"abcdef123456","revision":"5"}"#,
        )
        .unwrap();
        validate_generation(directory.path()).unwrap();
    }

    #[test]
    fn generation_validation_is_read_only_when_state_is_absent() {
        let directory = tempfile::tempdir().unwrap();
        let state_root = directory.path().join("absent-state");
        validate_generation(&state_root).unwrap();
        assert!(!state_root.exists());
    }

    #[test]
    fn superseded_empty_artifact_is_eligible_but_not_reusable() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory
            .path()
            .join("codex-devtools-abcdef123456.smolmachine");
        fs::write(&path, b"").unwrap();
        assert!(regular_artifact_candidate(&path).unwrap());
        assert!(regular_nonempty(&path).is_err());
        assert!(!regular_artifact_candidate(directory.path()).unwrap());
        assert!(!regular_artifact_candidate(&directory.path().join("missing")).unwrap());
    }
}
