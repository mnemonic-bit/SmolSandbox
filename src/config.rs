use crate::{cli::Options, platform};
use anyhow::{bail, Context, Result};
use std::{
    env,
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Codex,
    Claude,
    OpenCode,
    Hermes,
    T3Code,
}
impl Profile {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "codex" => Ok(Self::Codex),
            "claude" => Ok(Self::Claude),
            "opencode" => Ok(Self::OpenCode),
            "hermes" => Ok(Self::Hermes),
            "t3code" => Ok(Self::T3Code),
            _ => bail!(
                "unsupported harness {value:?}; select claude, codex, opencode, hermes, or t3code"
            ),
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
            Self::OpenCode => "opencode",
            Self::Hermes => "hermes",
            Self::T3Code => "t3code",
        }
    }
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude",
            Self::OpenCode => "OpenCode",
            Self::Hermes => "Hermes Agent",
            Self::T3Code => "T3 Code",
        }
    }
    pub fn guest_home(self) -> &'static str {
        match self {
            Self::Codex => "/root/.codex",
            Self::Claude => "/root/.claude",
            Self::OpenCode => "/root/.local/share/opencode",
            Self::Hermes => "/root/.hermes",
            Self::T3Code => "/home/smolsbx/.smolsandbox-state",
        }
    }
    pub fn seed_path(self) -> &'static str {
        match self {
            Self::Codex => "/opt/codex-home",
            Self::Claude => "/opt/claude-home",
            Self::OpenCode => "/opt/opencode-home",
            Self::Hermes => "/opt/hermes-home",
            Self::T3Code => "/opt/codex-home",
        }
    }
    pub fn launch(self) -> Vec<OsString> {
        let args: &[&str] = match self {
            Self::Codex => &["codex", "--no-daemon"],
            Self::Claude => &["env", "CLAUDE_CONFIG_DIR=/root/.claude", "claude"],
            Self::OpenCode => &["opencode"],
            Self::Hermes => &["hermes"],
            Self::T3Code => &["/usr/local/bin/smolsbx-t3-start"],
        };
        args.iter().map(OsString::from).collect()
    }
    pub fn login(self) -> Option<Vec<OsString>> {
        let args: &[&str] = match self {
            Self::Codex => &["codex", "login", "--device-auth"],
            Self::Claude => &[
                "env",
                "CLAUDE_CONFIG_DIR=/root/.claude",
                "claude",
                "auth",
                "login",
            ],
            Self::OpenCode => &["opencode", "auth", "login"],
            Self::Hermes => &["hermes", "setup"],
            Self::T3Code => return None,
        };
        Some(args.iter().map(OsString::from).collect())
    }
    pub fn authentication_hint(self) -> &'static str {
        match self {
            Self::Claude => {
                "Run smolsbx login for Claude authentication, or use /login inside Claude."
            }
            Self::Codex => "Run smolsbx login for Codex device authentication.",
            Self::OpenCode => "Run smolsbx login to select and authenticate a provider.",
            Self::Hermes => "Run smolsbx login to configure Hermes Agent with hermes setup.",
            Self::T3Code => {
                "Start the workspace with --port 3773, pair the browser and configure Codex."
            }
        }
    }
    pub fn login_hosts(self) -> Vec<&'static str> {
        match self {
            Self::Codex => vec!["auth.openai.com", "chatgpt.com", "api.openai.com"],
            Self::Claude => vec![
                "api.anthropic.com",
                "claude.ai",
                "console.anthropic.com",
                "platform.claude.com",
            ],
            Self::OpenCode => vec![
                "opencode.ai",
                "models.dev",
                "api.anthropic.com",
                "api.openai.com",
                "auth.openai.com",
                "chatgpt.com",
                "github.com",
                "api.github.com",
            ],
            Self::T3Code => vec![],
            Self::Hermes => vec![
                "hermes-agent.nousresearch.com",
                "portal.nousresearch.com",
                "openrouter.ai",
                "api.openai.com",
                "api.anthropic.com",
            ],
        }
    }
    pub fn template(self) -> &'static str {
        match self {
            Self::Codex => include_str!("../templates/codex.smlbx"),
            Self::Claude => include_str!("../templates/claude.smlbx"),
            Self::OpenCode => include_str!("../templates/opencode.smlbx"),
            Self::Hermes => include_str!("../templates/hermes.smlbx"),
            Self::T3Code => include_str!("../templates/t3code.smlbx"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Definition {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub profile: Profile,
    pub allow_hosts: Vec<String>,
}
impl Definition {
    pub fn read(path: PathBuf) -> Result<Self> {
        let bytes = fs::read(&path)
            .with_context(|| format!("cannot read selected Smolfile {}", path.display()))?;
        Self::parse(path, bytes)
    }
    pub fn parse(path: PathBuf, bytes: Vec<u8>) -> Result<Self> {
        let text = std::str::from_utf8(&bytes)
            .with_context(|| format!("selected Smolfile {} is not UTF-8", path.display()))?;
        let document: toml::Value = toml::from_str(text).map_err(|_| {
            anyhow::anyhow!(
                "malformed selected Smolfile {}; correct its TOML syntax",
                path.display()
            )
        })?;
        validate_smolfile(&document)
            .with_context(|| format!("invalid selected Smolfile {}", path.display()))?;
        let profile = profile_from_marker(&path, text)?;
        let allow_hosts = document
            .get("network")
            .and_then(|v| v.get("allow_hosts"))
            .and_then(toml::Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let allow_hosts = allow_hosts
            .iter()
            .map(|v| {
                let value = v.as_str().context("allow_hosts entries must be strings")?;
                if value.is_empty() || value.starts_with('-') || value.contains(['\r', '\n']) {
                    bail!("invalid allow_hosts entry in {}", path.display());
                }
                Ok(value.to_owned())
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            path,
            bytes,
            profile,
            allow_hosts,
        })
    }
}

pub(crate) fn profile_from_marker(path: &Path, text: &str) -> Result<Profile> {
    let mut profiles = text
        .lines()
        .filter_map(|line| line.strip_prefix("# codex-sandbox-harness:"))
        .map(str::trim);
    match (profiles.next(), profiles.next()) {
        (Some(profile), None) => Profile::parse(profile)
            .with_context(|| format!("invalid selected Smolfile {}", path.display())),
        _ => bail!(
            "selected Smolfile {} requires exactly one '# codex-sandbox-harness: <profile>' metadata line; generate an example with smolsbx create-config --harness codex",
            path.display()
        ),
    }
}

fn validate_smolfile(value: &toml::Value) -> Result<()> {
    validate_table(value, "")
}
fn validate_table(value: &toml::Value, section: &str) -> Result<()> {
    let table = value
        .as_table()
        .with_context(|| format!("{section} must be a table"))?;
    if section.is_empty() && table.contains_key("fork") && table.contains_key("branch") {
        bail!("use either [branch] or [fork], not both");
    }
    for (key, value) in table {
        let location = if section.is_empty() {
            key.clone()
        } else {
            format!("{section}.{key}")
        };
        let kind=match (section,key.as_str()) {
            ("","image"|"workdir"|"user"|"net_backend"|"block_io")|("dev","workdir"|"user")|("artifact"|"pack","oci_platform")|("health","interval"|"timeout"|"startup_grace")|("restart","policy"|"max_backoff")|("service","protocol")|("secret","from_env"|"from_file")=>"string",
            ("","entrypoint"|"cmd"|"env"|"ports"|"volumes"|"init")|("dev","volumes"|"env"|"init"|"ports")|("artifact"|"pack","entrypoint"|"cmd")|("network","allow_hosts"|"allow_cidrs")|("health","exec")=>"strings",
            ("","net"|"gpu"|"rosetta"|"cuda"|"auto_graph"|"docker_socket")|("auth","ssh_agent")|("branch"|"fork","enabled")=>"bool",
            (""|"artifact"|"pack","cpus")=>"u8",
            ("","memory"|"gpu_vram")|("artifact"|"pack","memory")|("branch"|"fork","pool_size")|("health","retries")|("restart","max_retries")=>"u32",
            ("","storage"|"overlay")|("branch"|"fork","cuda_vram_limit_mib")=>"u64",
            ("service","port"|"listen")=>"u16",
            ("","dev"|"artifact"|"pack"|"network"|"branch"|"fork"|"health"|"restart"|"auth"|"service")=>{validate_table(value,key)?;continue;},
            ("","secrets")=>{for (_,secret) in value.as_table().context("secrets must be a table")? {validate_table(secret,"secret")?;}continue;},
            _=>bail!("unknown Smolfile field {location}; this application supports the SmolVM 1.16 Smolfile schema"),
        };
        let valid = match kind {
            "string" => value.is_str(),
            "strings" => value
                .as_array()
                .is_some_and(|values| values.iter().all(toml::Value::is_str)),
            "bool" => value.is_bool(),
            "u8" => value.as_integer().is_some_and(|v| (0..=255).contains(&v)),
            "u16" => value.as_integer().is_some_and(|v| (0..=65535).contains(&v)),
            "u32" => value
                .as_integer()
                .is_some_and(|v| (0..=u32::MAX as i64).contains(&v)),
            "u64" => value.as_integer().is_some_and(|v| v >= 0),
            _ => false,
        };
        if !valid {
            bail!("Smolfile field {location} must have type {kind}");
        }
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Config {
    pub home: PathBuf,
    pub artifacts_dir: PathBuf,
    pub state_root: PathBuf,
    pub locks_dir: PathBuf,
    pub harness_home: PathBuf,
    pub definition: Definition,
    pub workspace: PathBuf,
}
impl Config {
    pub fn resolve(options: &Options) -> Result<Self> {
        Self::resolve_inner(options, false)?
            .1
            .context("selected definition is unavailable")
    }

    pub fn resolve_for_listing(options: &Options) -> Result<(PathBuf, Option<Self>)> {
        let resolved = Self::resolve_inner(options, true)?;
        if resolved.1.is_none() && !options.allow_hosts.is_empty() {
            bail!("--allow-host requires a reference definition; select an existing definition with --smolfile");
        }
        Ok(resolved)
    }

    fn resolve_inner(
        options: &Options,
        allow_missing_default: bool,
    ) -> Result<(PathBuf, Option<Self>)> {
        let cwd = env::current_dir().context("cannot read invocation directory")?;
        let workspace = selected_workspace(options, &cwd)?;
        let home = application_home()?;
        let definition_path = find_definition(
            &cwd,
            &workspace,
            &home,
            options.smolfile.as_deref().map(OsStr::new),
            env::var_os("BASE_SMOLFILE").as_deref(),
            allow_missing_default,
        )?;
        let Some(definition_path) = definition_path else {
            return Ok((workspace, None));
        };
        let definition = Definition::read(definition_path)?;
        let artifacts_dir = component_path("ARTIFACTS_DIR", home.join("artifacts"), &cwd);
        let state_root = component_path("STATE_ROOT", home.join("state"), &cwd);
        let locks_dir = home.join("locks");
        let harness_home = if definition.profile == Profile::Codex {
            component_path("CODEX_HOME_DIR", home.join("codex-home"), &cwd)
        } else if definition.profile == Profile::T3Code {
            home.join("harness-home")
                .join("t3code")
                .join(crate::domain::hash_bytes(
                    workspace
                        .to_str()
                        .context("workspace path is not UTF-8")?
                        .as_bytes(),
                ))
        } else {
            home.join("harness-home").join(definition.profile.id())
        };
        Ok((
            workspace.clone(),
            Some(Self {
                home,
                artifacts_dir,
                state_root,
                locks_dir,
                harness_home,
                definition,
                workspace,
            }),
        ))
    }
}
fn selected_workspace(options: &Options, cwd: &Path) -> Result<PathBuf> {
    platform::canonical_workspace(options.workspace.as_deref().unwrap_or(cwd))
}

pub(crate) fn select_existing_definition(options: &Options) -> Result<PathBuf> {
    let cwd = env::current_dir().context("cannot read invocation directory")?;
    let workspace = selected_workspace(options, &cwd)?;
    find_definition(
        &cwd,
        &workspace,
        &application_home()?,
        options.file.as_deref().map(Path::as_os_str),
        env::var_os("BASE_SMOLFILE").as_deref(),
        false,
    )?
    .context("selected definition is unavailable")
}

fn component_path(name: &str, default: PathBuf, cwd: &Path) -> PathBuf {
    match env::var_os(name).filter(|v| !v.is_empty()) {
        Some(path) => absolute(cwd, Path::new(&path)),
        None => default,
    }
}
pub fn application_home() -> Result<PathBuf> {
    #[cfg(feature = "test-adapter")]
    if let Some(home) = env::var_os("SMOLVM_TEST_HOME") {
        let home = PathBuf::from(home);
        if !home.is_absolute() {
            bail!("SMOLVM_TEST_HOME must be an absolute path");
        }
        return Ok(home.join(".smolsandbox"));
    }
    Ok(dirs::home_dir()
        .context("cannot resolve the current user's native home directory")?
        .join(".smolsandbox"))
}
fn absolute(cwd: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_owned()
    } else {
        cwd.join(path)
    }
}
pub fn repository_root(workspace: &Path) -> Option<PathBuf> {
    workspace
        .ancestors()
        .find(|path| path.join(".git").is_dir() || path.join(".git").is_file())
        .map(Path::to_owned)
}
pub fn select_definition(
    cwd: &Path,
    workspace: &Path,
    home: &Path,
    flag: Option<&str>,
    base: Option<&OsStr>,
) -> Result<PathBuf> {
    find_definition(cwd, workspace, home, flag.map(OsStr::new), base, false)?
        .context("selected definition is unavailable")
}

fn find_definition(
    cwd: &Path,
    workspace: &Path,
    home: &Path,
    flag: Option<&OsStr>,
    base: Option<&OsStr>,
    allow_missing_default: bool,
) -> Result<Option<PathBuf>> {
    let mut candidates = Vec::new();
    if let Some(value) = flag {
        if value.is_empty() {
            bail!("--smolfile requires a nonempty filename or path");
        }
        let path = Path::new(value);
        #[cfg(windows)]
        let native_prefix = matches!(
            path.components().next(),
            Some(std::path::Component::Prefix(_))
        );
        #[cfg(not(windows))]
        let native_prefix = false;
        let has_separator = value
            .as_encoded_bytes()
            .iter()
            .any(|&byte| std::path::is_separator(char::from(byte)));
        if path.is_absolute() || native_prefix || has_separator {
            candidates.push(absolute(cwd, path));
        } else {
            if let Some(repository) = repository_root(workspace) {
                candidates.push(repository.join(".smolsandbox").join(value));
            }
            candidates.push(home.join(value));
        }
    } else if let Some(value) = base.filter(|v| !v.is_empty()) {
        candidates.push(absolute(cwd, Path::new(value)));
    } else {
        if let Some(repository) = repository_root(workspace) {
            candidates.push(repository.join(".smolsandbox/default.smlbx"));
        }
        candidates.push(home.join("default.smlbx"));
    }
    for candidate in &candidates {
        match fs::symlink_metadata(candidate) {
            Ok(_) => return Ok(Some(candidate.clone())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(error).with_context(|| {
                    format!("cannot inspect selected Smolfile {}", candidate.display())
                })
            }
        }
    }
    if allow_missing_default && flag.is_none() && base.is_none_or(|value| value.is_empty()) {
        return Ok(None);
    }
    bail!("Smolfile not found; searched: {}. Run smolsbx create-config --harness codex, or select an existing file with --smolfile",candidates.iter().map(|p|p.display().to_string()).collect::<Vec<_>>().join(", "))
}
pub fn create_config(harness: &str, file: Option<&Path>) -> Result<PathBuf> {
    let profile = Profile::parse(harness)?;
    let destination = match file {
        Some(path) => absolute(&env::current_dir()?, path),
        None => application_home()?.join("default.smlbx"),
    };
    Definition::parse(destination.clone(), profile.template().as_bytes().to_vec())?;
    if file.is_some() {
        platform::publish_new_file(&destination, profile.template().as_bytes())?;
    } else {
        platform::publish_new(&destination, profile.template().as_bytes())?;
    }
    println!(
        "Created {} for {}.",
        destination.display(),
        profile.display_name()
    );
    if file.is_some() {
        println!("Select this path with --smolfile when running build or start.");
    } else if profile == Profile::T3Code {
        println!("Next: smolsbx build\nThen: smolsbx start --port 3773");
    } else {
        println!("Next: smolsbx build\nThen: smolsbx start");
    }
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_templates_are_complete_and_isolated() {
        for profile in [
            Profile::Codex,
            Profile::Claude,
            Profile::OpenCode,
            Profile::Hermes,
        ] {
            let definition = Definition::parse(
                PathBuf::from("test.smlbx"),
                profile.template().as_bytes().to_vec(),
            )
            .unwrap();
            assert_eq!(definition.profile, profile);
            if profile != Profile::Codex {
                assert!(!profile.template().contains("@openai/codex"));
                assert!(!profile.template().contains("codebase-memory-mcp"));
                assert!(!profile.template().contains("skills@"));
                assert!(!profile.launch().contains(&OsString::from("--no-daemon")));
            }
        }
    }
    #[test]
    fn t3code_template_has_pinned_runtime_and_managed_policy() {
        let lf = Profile::T3Code.template().replace("\r\n", "\n");
        let crlf = lf.replace('\n', "\r\n");
        let mixed = lf.replace("  command -v pasta\n", "  command -v pasta\r\n");
        for template in [Profile::T3Code.template(), &lf, &crlf, &mixed] {
            assert_t3code_template_has_pinned_runtime_and_managed_policy(template);
        }
    }

    fn assert_t3code_template_has_pinned_runtime_and_managed_policy(template: &str) {
        let definition =
            Definition::parse(PathBuf::from("t3code.smlbx"), template.as_bytes().to_vec()).unwrap();
        assert_eq!(definition.profile, Profile::T3Code);
        assert!(definition
            .allow_hosts
            .contains(&"api.openai.com".to_owned()));
        assert!(definition
            .allow_hosts
            .contains(&"release-assets.githubusercontent.com".to_owned()));
        let document: toml::Value = toml::from_str(template).unwrap();
        let init = document["dev"]["init"]
            .as_array()
            .unwrap()
            .iter()
            .map(|command| command.as_str().unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        for required in [
            "@openai/codex@0.171.0",
            "t3-0.1.18-linux-",
            "f0e117ca1fd9319a6161db432f99db7f51ef26d59e1efdb5dd3001eab97f75b2",
            "2ca70437fa3e5ab01db0c9f97a8d4a8e9cd5f774815522816536f1ba6ed09bb5",
            "gh_2.83.2_linux_",
            "sha256sum -c",
            "\"allowedDrivers\":[\"codex\"]",
            "\"binaryPath\":\"/usr/bin/codex\"",
            "T3CODE_TELEMETRY_ENABLED=false",
            "cli_auth_credentials_store",
            "--base-url",
            "--ttl 5m",
        ] {
            assert!(
                init.contains(required),
                "missing provisioning requirement {required}"
            );
        }
        let path = init
            .lines()
            .skip_while(|line| *line != "cat >/usr/local/bin/smolsbx-t3-user <<'LAUNCHER'")
            .skip(1)
            .take_while(|line| *line != "LAUNCHER")
            .find_map(|line| line.strip_prefix("export PATH="))
            .unwrap();
        assert!(path.split(':').any(|directory| directory == "/usr/sbin"));
        let package_install = init
            .lines()
            .find(|line| line.contains("apt-get install -y --no-install-recommends"))
            .unwrap();
        assert!(package_install
            .split_whitespace()
            .any(|package| package == "passt"));
        let nonroot_smoke = init
            .split_once("runuser -u smolsbx -- env PATH=")
            .unwrap()
            .1;
        let smoke_lines: Vec<_> = nonroot_smoke.lines().collect();
        assert!(smoke_lines
            .windows(2)
            .any(|lines| lines == ["  command -v pasta", "  pasta --version"]));
        assert!(smoke_lines.contains(
            &"  docker run --rm docker.io/library/alpine echo nested-podman-via-docker-ok"
        ));
        assert!(Profile::T3Code.login().is_none());
    }

    #[test]
    fn every_template_bounds_ruff_downloads_and_preserves_python_pins() {
        for profile in [
            Profile::Codex,
            Profile::Claude,
            Profile::OpenCode,
            Profile::Hermes,
            Profile::T3Code,
        ] {
            let document: toml::Value = toml::from_str(profile.template()).unwrap();
            let commands: Vec<_> = document["dev"]["init"]
                .as_array()
                .unwrap()
                .iter()
                .map(|command| command.as_str().unwrap())
                .collect();
            for command in [
                "pipx install uv==0.13.8",
                "pipx install pytest==9.2.0",
                "pipx install debugpy==1.8.22",
                "PIP_DEFAULT_TIMEOUT=120 PIP_RETRIES=10 timeout --verbose --kill-after=10s 300s pipx install ruff==0.17.5",
            ] {
                let expected = if profile == Profile::T3Code { command.replace("pipx install", "env PIPX_HOME=/opt/pipx PIPX_BIN_DIR=/opt/pipx-bin pipx install") } else { command.to_owned() };
                assert!(commands.contains(&expected.as_str()), "{profile:?}: missing {expected}");
            }
            assert_eq!(
                commands
                    .iter()
                    .filter(|command| command.contains("pipx install ruff"))
                    .count(),
                1,
                "{profile:?}: duplicate Ruff installation"
            );
            let hosts = document["network"]["allow_hosts"].as_array().unwrap();
            for host in ["pypi.org", "files.pythonhosted.org"] {
                assert!(hosts.iter().any(|value| value.as_str() == Some(host)));
            }
            let packages = commands
                .iter()
                .find(|command| command.contains("apt-get install"))
                .unwrap();
            assert!(packages
                .split_whitespace()
                .any(|package| package == "coreutils"));
        }
    }
    #[test]
    fn nearest_file_is_selected_even_when_invalid() {
        let temp = tempfile::tempdir().unwrap();
        let repo = temp.path().join("repo");
        let home = temp.path().join("home");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::create_dir_all(repo.join(".smolsandbox")).unwrap();
        fs::create_dir_all(&home).unwrap();
        fs::write(repo.join(".smolsandbox/default.smlbx"), "invalid").unwrap();
        fs::write(home.join("default.smlbx"), Profile::Codex.template()).unwrap();
        let selected = select_definition(temp.path(), &repo, &home, None, None).unwrap();
        assert_eq!(selected, repo.join(".smolsandbox/default.smlbx"));
        assert!(Definition::read(selected).is_err());
    }
    #[test]
    fn named_lookup_is_exact_and_paths_bypass_lookup() {
        let temp = tempfile::tempdir().unwrap();
        let repo = temp.path().join("repo");
        let home = temp.path().join("home");
        fs::create_dir_all(repo.join(".git")).unwrap();
        fs::create_dir_all(repo.join(".smolsandbox")).unwrap();
        fs::create_dir_all(&home).unwrap();
        fs::write(home.join("custom"), "home").unwrap();
        fs::write(temp.path().join("custom"), "explicit").unwrap();
        assert_eq!(
            select_definition(
                temp.path(),
                &repo,
                &home,
                Some("custom"),
                Some(std::ffi::OsStr::new("missing"))
            )
            .unwrap(),
            home.join("custom")
        );
        assert_eq!(
            select_definition(temp.path(), &repo, &home, Some("./custom"), None).unwrap(),
            temp.path().join("./custom")
        );
        assert_eq!(
            select_definition(
                temp.path(),
                &repo,
                &home,
                None,
                Some(std::ffi::OsStr::new("custom"))
            )
            .unwrap(),
            temp.path().join("custom")
        );
        assert!(select_definition(temp.path(), &repo, &home, Some("custom.smlbx"), None).is_err());
    }
    #[test]
    fn metadata_is_required_and_unique() {
        for text in [
            "image = 'debian'".to_owned(),
            format!(
                "# codex-sandbox-harness: codex\n{}",
                Profile::Codex.template()
            ),
            Profile::Codex
                .template()
                .replacen("harness: codex", "harness: unknown", 1),
        ] {
            assert!(Definition::parse(PathBuf::from("bad"), text.into_bytes()).is_err());
        }
    }
    #[test]
    fn schema_rejects_invalid_known_fields_and_unknown_fields() {
        for text in [
            "workdir = 3",
            "cpus = 256",
            "memory = -1",
            "env = [3]",
            "unknown = true",
            "[dev]\ninit = [false]",
            "[network]\nallow_hosts = [1]",
            "[network]\nallow_unknown = []",
            "[auth]\nssh_agent = 'yes'",
            "[secrets]\nKEY = { from_env = 3 }",
            "[branch]\nenabled = true\n[fork]\nenabled = false",
        ] {
            let text = format!("# codex-sandbox-harness: codex\n{text}");
            let error =
                Definition::parse(PathBuf::from("invalid.smlbx"), text.into_bytes()).unwrap_err();
            assert!(format!("{error:#}").contains("invalid.smlbx"));
        }
    }
    #[test]
    fn valid_optional_smolfile_fields_do_not_require_template_defaults() {
        let text="# codex-sandbox-harness: claude\nworkdir = '/workspace/myrepo'\n[dev]\ninit = ['claude --version']\n";
        let definition =
            Definition::parse(PathBuf::from("minimal.smlbx"), text.as_bytes().to_vec()).unwrap();
        assert_eq!(definition.profile, Profile::Claude);
        assert!(definition.allow_hosts.is_empty());
    }
    #[test]
    fn all_templates_preserve_shared_provisioning_tools_pins_and_verification() {
        for profile in [
            Profile::Codex,
            Profile::Claude,
            Profile::OpenCode,
            Profile::Hermes,
            Profile::T3Code,
        ] {
            let document: toml::Value = toml::from_str(profile.template()).unwrap();
            assert_eq!(document["image"].as_str(), Some("debian:trixie-slim"));
            let commands: Vec<_> = document["dev"]["init"]
                .as_array()
                .unwrap()
                .iter()
                .map(|command| command.as_str().unwrap())
                .collect();
            let package_command = commands
                .iter()
                .find(|command| {
                    command.contains("apt-get install -y --no-install-recommends")
                        && command.contains("podman")
                })
                .unwrap();
            let packages: Vec<_> = package_command.split_whitespace().collect();
            for package in [
                "bash",
                "ca-certificates",
                "coreutils",
                "curl",
                "git",
                "grep",
                "gzip",
                "mawk",
                "tar",
                "openssh-client",
                "build-essential",
                "pkg-config",
                "ripgrep",
                "unzip",
                "jq",
                "sqlite3",
                "httpie",
                "pipx",
                "python3",
                "python3-pip",
                "python3-venv",
                "tzdata",
                "libgssapi-krb5-2",
                "libicu76",
                "libssl3t64",
                "zlib1g",
                "podman",
                "podman-docker",
                "podman-compose",
                "buildah",
                "nftables",
            ] {
                assert!(packages.contains(&package), "missing package: {package}");
            }
            for command in [
                "dotnet tool install -g dotnet-ef --version 10.0.15",
                "dotnet tool install -g dotnet-dump --version 10.0.750501",
                "dotnet tool install -g dotnet-trace --version 10.0.750501",
                "dotnet tool install -g dotnet-counters --version 10.0.750501",
                "pipx install uv==0.13.8",
                "pipx install pytest==9.2.0",
                "pipx install debugpy==1.8.22",
                "PIP_DEFAULT_TIMEOUT=120 PIP_RETRIES=10 timeout --verbose --kill-after=10s 300s pipx install ruff==0.17.5",
                "npm install -g tsx@4.23.15 vitest@5.1.0",
                "npm install -g playwright@1.65.0 @playwright/test@1.65.0",
                "DEBIAN_FRONTEND=noninteractive playwright install --with-deps chromium",
                "python3 -m pip install --break-system-packages playwright==1.65.1",
                "python3 -m playwright install chromium",
                "rustc --version && cargo --version && cargo fmt --version && cargo clippy --version",
                "touch /etc/containers/nodocker",
                "docker compose version",
                "docker run --rm docker.io/library/alpine echo nested-podman-via-docker-ok",
            ] {
                let expected = if profile == Profile::T3Code {
                    command.replace("dotnet tool install -g", "dotnet tool install --tool-path /opt/dotnet-tools")
                        .replace("pipx install", "env PIPX_HOME=/opt/pipx PIPX_BIN_DIR=/opt/pipx-bin pipx install")
                        .replace("DEBIAN_FRONTEND=noninteractive playwright install", "PLAYWRIGHT_BROWSERS_PATH=/opt/playwright DEBIAN_FRONTEND=noninteractive playwright install")
                        .replace("python3 -m playwright install", "PLAYWRIGHT_BROWSERS_PATH=/opt/playwright python3 -m playwright install")
                        .replace("rustc --version", "export RUSTUP_HOME=/opt/rustup; rustc --version")
                } else { command.to_owned() };
                assert!(commands.contains(&expected.as_str()), "missing init command: {expected}");
            }
            for installer in [
                "https://sh.rustup.rs -o /tmp/rustup-init.sh",
                "--default-toolchain stable --profile minimal --component rustfmt --component clippy",
                "https://dot.net/v1/dotnet-install.sh",
                "--channel 10.0 --install-dir /usr/share/dotnet --no-path",
                "https://deb.nodesource.com/setup_26.x",
            ] {
                assert!(
                    commands.iter().any(|command| command.contains(installer)),
                    "missing installer option: {installer}"
                );
            }
            let docker = commands
                .iter()
                .find(|command| command.contains("> /usr/local/bin/docker"))
                .unwrap();
            for fragment in [
                "if [ \"$1\" = compose ]",
                "shift",
                "exec /usr/bin/podman-compose \"$@\"",
                "exec /usr/bin/docker \"$@\"",
                "chmod 0755 /usr/local/bin/docker",
                "ln -sf /usr/bin/podman-compose /usr/local/bin/docker-compose",
            ] {
                assert!(
                    docker.contains(fragment),
                    "missing Docker compatibility fragment: {fragment}"
                );
            }
            let storage = commands
                .iter()
                .find(|command| command.contains("> /etc/containers/storage.conf"))
                .unwrap();
            assert!(storage.contains("[storage]\\ndriver = \"overlay\"\\ngraphroot = \"/storage/containers/storage\"\\nrunroot = \"/run/containers/storage\"\\n"));
        }
    }
    #[test]
    fn codex_template_preserves_provisioning_tools_pins_and_verification() {
        let document: toml::Value = toml::from_str(Profile::Codex.template()).unwrap();
        let commands: Vec<_> = document["dev"]["init"]
            .as_array()
            .unwrap()
            .iter()
            .map(|command| command.as_str().unwrap())
            .collect();
        for command in [
            "npm install -g @openai/codex@0.171.0",
            "/root/.local/bin/codebase-memory-mcp --version",
            "ln -sf /root/.local/bin/codebase-memory-mcp /usr/local/bin/",
        ] {
            assert!(
                commands.contains(&command),
                "missing init command: {command}"
            );
        }
        assert!(!commands
            .iter()
            .any(|command| command.contains("codebase-memory-mcp/main/scripts/setup.sh")));
        let cbm = commands
            .iter()
            .find(|command| command.contains("codebase-memory-mcp/v0.12.1/install.sh"))
            .unwrap();
        assert!(cbm.contains("CBM_DOWNLOAD_URL=https://github.com/DeusData/codebase-memory-mcp/releases/download/v0.12.1"));
        assert!(cbm.ends_with("bash -s -- --clients=codex"));
        let codex_index = commands
            .iter()
            .position(|command| command.starts_with("npm install -g @openai/codex@"))
            .unwrap();
        let cbm_index = commands.iter().position(|command| command == cbm).unwrap();
        assert!(codex_index < cbm_index);
        let skills_index = commands
            .iter()
            .position(|command| command.contains("npx -y skills@1.8.1 "))
            .unwrap();
        let skills_install = commands[skills_index];
        for fragment in [
            "set -eu;",
            "npx -y skills@1.8.1 add mattpocock/skills --skill '*' --agent codex --global --yes",
            r#"cat "$skills_log""#,
            r#"test "$skills_status" -eq 0"#,
            "Failed to install |SKILLS_CATEGORY_DIR_CONFLICT|SKILLS_LOCK_WRITE_FAILED",
            "then exit 1;",
        ] {
            assert!(
                skills_install.contains(fragment),
                "missing skill installation fragment: {fragment}"
            );
        }
        let skills_reset_index = commands
            .iter()
            .position(|command| command.contains(".skills |= with_entries"))
            .unwrap();
        let skills_reset = commands[skills_reset_index];
        assert!(skills_reset.starts_with("set -eu;"));
        assert!(skills_reset.contains(r#"select(.value.source != "mattpocock/skills")"#));
        assert!(skills_reset.contains("mv \"$skills_lock\" /root/.agents/.skill-lock.json"));
        let skills_copy_index = commands
            .iter()
            .position(|command| command.contains("cp -aL \"/root/.agents/skills/$skill\""))
            .unwrap();
        let skills_copy = commands[skills_copy_index];
        for fragment in [
            "set -eu;",
            r#"entry.source === "mattpocock/skills""#,
            "/root/.agents/.skill-lock.json",
            "if (entries.length === 0) throw new Error(",
            r#"test -f "/root/.agents/skills/$skill/SKILL.md""#,
            r#"test ! -L "/root/.codex/skills/$skill""#,
            r#"cp -aL "/root/.agents/skills/$skill" /root/.codex/skills/"#,
        ] {
            assert!(
                skills_copy.contains(fragment),
                "missing skill copy fragment: {fragment}"
            );
        }
        assert!(!commands[skills_index].contains("--all"));
        assert!(!skills_copy.contains("grill-me"));
        assert!(!skills_copy.contains("grilling"));
        assert!(skills_reset_index < skills_index);
        assert!(skills_index < skills_copy_index);
        assert!(skills_copy_index < cbm_index);
        assert!(skills_copy_index < commands.len() - 1);
        assert!(commands.last().unwrap().contains(
            "mkdir -p /workspace/myrepo /opt/codex-home && cp -a /root/.codex/. /opt/codex-home/"
        ));
    }
    #[test]
    fn codex_template_seed_settings_are_parsed_and_explicit() {
        let document: toml::Value = toml::from_str(Profile::Codex.template()).unwrap();
        let command = document["dev"]["init"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(toml::Value::as_str)
            .find(|command| command.contains("> /root/.codex/config.toml"))
            .unwrap();
        let expression =
            regex::Regex::new(r"printf '([^']*)' > /root/\.codex/config\.toml").unwrap();
        let captures = expression.captures(command).unwrap();
        let settings: toml::Value = toml::from_str(&captures[1].replace("\\n", "\n")).unwrap();
        assert_eq!(settings["model"].as_str(), Some("gpt-5.6-sol"));
        assert_eq!(settings["model_reasoning_effort"].as_str(), Some("high"));
        assert_eq!(
            settings["model_context_window"].as_integer(),
            Some(1_000_000)
        );
        assert_eq!(
            settings["model_auto_compact_token_limit"].as_integer(),
            Some(900_000)
        );
        assert_eq!(
            settings["sandbox_mode"].as_str(),
            Some("danger-full-access")
        );
        assert_eq!(settings["approval_policy"].as_str(), Some("never"));
        let status_line: Vec<_> = settings["tui"]["status_line"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect();
        assert_eq!(
            status_line,
            [
                "model-with-reasoning",
                "current-dir",
                "context-remaining",
                "used-tokens",
                "five-hour-limit",
                "weekly-limit"
            ]
        );
        assert_eq!(
            settings["tui"]["status_line_use_colors"].as_bool(),
            Some(true)
        );
        assert_eq!(
            settings["projects"]["/workspace/myrepo"]["trust_level"].as_str(),
            Some("trusted")
        );
    }
    #[test]
    fn codex_template_default_hosts_are_exposed_by_definition() {
        let definition = Definition::parse(
            PathBuf::from("codex.smlbx"),
            Profile::Codex.template().as_bytes().to_vec(),
        )
        .unwrap();
        let actual: std::collections::BTreeSet<_> =
            definition.allow_hosts.iter().map(String::as_str).collect();
        let expected = std::collections::BTreeSet::from([
            "api.openai.com",
            "auth.openai.com",
            "chatgpt.com",
            "api.nuget.org",
            "globalcdn.nuget.org",
            "registry.npmjs.org",
            "sh.rustup.rs",
            "static.rust-lang.org",
            "index.crates.io",
            "static.crates.io",
            "crates.io",
            "pypi.org",
            "files.pythonhosted.org",
            "registry-1.docker.io",
            "auth.docker.io",
            "production.cloudflare.docker.com",
            "production.cloudfront.docker.com",
            "ghcr.io",
            "pkg-containers.githubusercontent.com",
            "mcr.microsoft.com",
            "dot.net",
            "aka.ms",
            "builds.dotnet.microsoft.com",
            "ci.dot.net",
            "cdn.playwright.dev",
            "storage.googleapis.com",
            "playwright.download.prss.microsoft.com",
            "github.com",
            "api.github.com",
            "raw.githubusercontent.com",
            "release-assets.githubusercontent.com",
            "objects.githubusercontent.com",
            "codeload.github.com",
            "deb.debian.org",
            "deb.nodesource.com",
        ]);
        assert_eq!(actual, expected);
        assert_eq!(definition.allow_hosts.len(), expected.len());
    }
    #[cfg(windows)]
    #[test]
    fn windows_explicit_paths_bypass_filename_lookup() {
        let temp = tempfile::tempdir().unwrap();
        let cwd = temp.path();
        let home = cwd.join("home");
        fs::create_dir(&home).unwrap();
        let file = cwd.join("custom.smlbx");
        fs::write(&file, Profile::Codex.template()).unwrap();
        assert_eq!(
            select_definition(cwd, cwd, &home, Some(file.to_str().unwrap()), None).unwrap(),
            file
        );
        assert_eq!(
            select_definition(cwd, cwd, &home, Some(r".\custom.smlbx"), None).unwrap(),
            cwd.join(r".\custom.smlbx")
        );
    }
}

#[cfg(test)]
mod dependency_compatibility_tests {
    use super::*;

    #[test]
    fn toml_1_0_definitions_preserve_pre_upgrade_values_and_bytes() {
        let body = r#"image = 'debian:bookworm-slim'
cpus = 4
memory = 8_192
storage = 20
net = true
workdir = "/workspace/myrepo"

[network]
allow_hosts = [
    "api.openai.com", # Retained user configuration.
    'registry.npmjs.org',
]

[dev]
init = [
    'npm install -g @openai/codex@0.164.0',
    "printf 'configured\\n'",
    """printf '%s' \
        'retained settings'""",
]

[secrets.api_key]
from_env = 'OPENAI_API_KEY'
"#;
        for profile in [
            Profile::Codex,
            Profile::Claude,
            Profile::OpenCode,
            Profile::Hermes,
            Profile::T3Code,
        ] {
            let bytes = format!("# codex-sandbox-harness: {}\n{body}", profile.id()).into_bytes();
            let definition = Definition::parse("retained.smlbx".into(), bytes.clone()).unwrap();
            assert_eq!(definition.profile, profile);
            assert_eq!(definition.bytes, bytes);
            assert_eq!(
                definition.allow_hosts,
                ["api.openai.com", "registry.npmjs.org"]
            );
            let document: toml::Value =
                toml::from_str(std::str::from_utf8(&definition.bytes).unwrap()).unwrap();
            assert_eq!(document["memory"].as_integer(), Some(8192));
            assert_eq!(
                document["dev"]["init"][0].as_str(),
                Some("npm install -g @openai/codex@0.164.0")
            );
            assert_eq!(
                document["dev"]["init"][1].as_str(),
                Some("printf 'configured\\n'")
            );
            assert_eq!(
                document["dev"]["init"][2].as_str(),
                Some("printf '%s' 'retained settings'")
            );
            assert_eq!(
                document["secrets"]["api_key"]["from_env"].as_str(),
                Some("OPENAI_API_KEY")
            );
        }
    }

    #[cfg(not(feature = "test-adapter"))]
    #[test]
    fn native_application_home_remains_under_user_profile() {
        #[cfg(unix)]
        let native_home = env::var_os("HOME");
        #[cfg(windows)]
        let native_home = env::var_os("USERPROFILE");
        let native_home = PathBuf::from(native_home.expect("native runner has a user home"));
        assert_eq!(
            application_home().unwrap(),
            native_home.join(".smolsandbox")
        );
    }
}
