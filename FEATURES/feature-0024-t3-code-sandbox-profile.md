# Feature 0024: Run T3 Code in a workspace sandbox

## Status

Proposed

## Outcome and baseline

Users can start a T3 Code server with `smolsbx`, open its web interface in a
host browser, authenticate Codex, and run coding sessions against the selected
workspace in a persistent SmolVM guest. Conversations, provider credentials,
settings and workspace files survive normal restarts and eligible machine
replacement. The VM remains the execution and network-policy boundary.

Specification preparation observed application version `0.17.2` at commit
`f287c183e14b46c10d5ddf584f182e8b6eae176b` on 2026-12-30. The research record
[T3 Code inside SmolSandbox](../RESEARCH/2026-12-30-t3-code-sandbox-integration.md)
identifies the upstream stable release `v0.1.18` at commit
`54edf6af83e72fefa86c2977afdd762b9075101c`, its Linux distribution assets,
server behavior, provider integration, and storage model. The research is
based on source and release inspection. Real guest execution and provider
compatibility remain unverified.

The subsequent [T3 Code Docker comparison](../RESEARCH/2026-12-30-t3-code-docker-comparison.md)
examined `dizys/t3code-docker` at commit
`6871d29cca5808f68ec234c347d6a8b892068386`. Its Dockerfile uses the same
upstream T3 Code release and compiles nine source patches for its management
console, project defaults, runtime updates, gateway integration and additional
agent providers. Feature 0024 uses the official upstream archive, native
pairing and project commands, and upstream managed policy. The comparison
informs the guest privilege model, startup readiness probe, project
registration, terminal support, provider selection, and toolchain validation
below. The comparison used source inspection. Required SmolVM runtime checks
remain pending.

The baseline supports four harness profiles. `src/config.rs::Profile` defines
installation templates, guest launch commands, authentication workflows and
persistent harness homes. `src/lifecycle.rs` mounts each workspace at
`/workspace/myrepo`, prepares the selected machines, reconciles published
ports and runs a foreground guest command. The existing profile home is
shared among workspaces of that profile. T3 Code identifies projects by guest
paths and maintains a SQLite database with an exclusive server owner.
A workspace-specific persistent harness home is required for T3 Code because
all workspace machines expose the same guest project path.

## Scope

Add `t3code` as the fifth harness profile with the display name `T3 Code`.
The supported provider for this feature is Codex. The supported client is the
T3 Code web interface delivered by the guest server through a host-loopback
TCP mapping. Use the existing host support matrix for sandbox execution,
including Linux x86-64 and ARM64, macOS ARM64, and Windows x86-64. Retain the
existing unsupported-runtime behavior on Windows ARM64 and support offline
configuration commands there.

The initial feature includes ordinary coding threads in the mounted checkout,
automatic project registration, interactive browser terminals, provider
authentication, session resume, direct browser pairing, explicit port
selection, workspace-specific storage, GitHub CLI provisioning, and the
complete existing machine lifecycle. T3 Code provider expansion to Claude,
OpenCode, Hermes or other agents, custom gateway integration, desktop and
mobile clients, hosted web clients, T3 Connect, Tailscale, background services,
streamed Chromium previews, browser-specific MCP integration, and managed Git
worktree integration are outside the initial support scope. The Docker
project's separate setup console, router, runtime updater and dynamic
toolchain manager are outside this feature. The upstream interface may expose
unverified features. Document the supported workflow and its limits. Preserve
any user worktrees encountered during cleanup or replacement.

The implementer owns the Rust profile and lifecycle changes, the embedded
configuration template, metadata handling, regression tests, active operating
reference, version bump and validation evidence. The repository owner supplies
access to compatible native virtualization hosts and a Codex account or API
key for real provider checks. Never include those credentials in evidence.

## User interface

The default workflow is:

```text
smolsbx create-config --harness t3code
smolsbx build /path/to/project
smolsbx start --port 3773 /path/to/project
```

A user with another default definition can keep T3 Code in a named definition:

```text
smolsbx create-config --harness t3code --smolfile t3code.smlbx
smolsbx build --smolfile ./t3code.smlbx /path/to/project
smolsbx start --smolfile ./t3code.smlbx --port 3773 /path/to/project
```

After the server becomes ready, the startup workflow registers
`/workspace/myrepo` and displays the host-reachable browser pairing URL.
Open the URL in the host browser, pair with the server, select the registered
project, configure Codex and create a thread. Open an interactive terminal
from the T3 Code interface to run commands in the guest checkout.
Keep the terminal invocation active while using the browser. Closing the
browser leaves the foreground server running. Ctrl-C ends the invocation.
If the pairing link expires before use, stop and restart the same workspace
to obtain a fresh link. Existing project and provider state persists.

Use a separate port for a simultaneous session in another workspace:

```text
smolsbx start --smolfile ./t3code.smlbx --t3-port 3774 --port 3774 /path/to/other-project
```

`--t3-port PORT` selects the guest T3 Code HTTP/WebSocket server port and
is valid only for `start` with the T3 Code profile. The default is `3773`.
Use the existing decimal TCP port validation. Require the selected server
port in the explicit `--port` set, even when using the default server port.
Report a missing or mismatched server port with a corrected command before
SmolVM discovery or lifecycle mutation. Allow additional explicit `--port`
values under the existing exact-set contract for guest development services.
Reject duplicate conflicting `--t3-port` values and invalid ports.

The server port is mutable launch configuration. Port changes retain the
workspace configuration identity and reconcile mappings through the existing
port journal and manifest. A collision on the host or in the guest is an
error. Never silently choose another server port. When the desired port is in
use, report the failure and the option to select a different port.

For this profile, `start -- --help` and `start -- --version` may expose the
pinned guest command's informational output using the normal guest execution
path. Validate the server port selection consistently. Reject other guest
arguments in the initial feature, with guidance to use `--t3-port` for
changing the server port. Protect the managed bind address, base directory,
execution mode and provider home from conflicting command-line overrides.
The other four profiles retain the existing guest argument passthrough.

## Configuration and provisioning

1. Add `templates/t3code.smlbx` with the marker
   `# codex-sandbox-harness: t3code`. Embed the complete definition through
   `Profile::template`. Integrate profile parsing, CLI choices, reset and
   update classification, help, listing, metadata, and the independent
   template checks. Offline creation refuses existing destinations, and
   reset follows Feature 0023 confirmation and backup rules.
2. Start from the shared Debian trixie development environment in the Codex
   template. Preserve the shared development tools, pins and verification
   steps, including the applicable Rust, .NET, Node, Python, container,
   Playwright and Codex skill/tool provisioning. Retain the current workspace
   resource allocation unless real guest results establish a required change.
   Report any T3 Code-specific changes to the common environment in validation.
3. Install T3 Code `0.1.18` from the official architecture-specific archive
   for Linux x64 or ARM64. Verify the archive against the official SHA-256
   release manifest before extraction. Record the exact release and verified
   digest for each architecture in the template or immutable provisioning
   inputs. Bound the download and fail provisioning on download, integrity,
   extraction, unsupported architecture, or version-check failure. Use the
   official release layout with its bundled runtime, native modules, resource
   monitor and static web assets. Install the complete archive at `/opt/t3`
   with root ownership and no group or other write permissions. Expose a
   stable `t3` command on the guest `PATH`, and use the absolute installed
   executable path for server, policy, project and pairing operations. Verify
   the executable modes of the bundled native helpers, including the
   `node-pty` spawn helper when present, before dropping privileges. The
   official archive supplies the runtime. Building the Docker project's
   patched server or web client is outside the provisioning path. Validate
   the executable and native modules on both guest architectures and record
   the guest kernel page size if an ARM64 compatibility failure occurs.
4. Install `@openai/codex@0.171.0` and verify the installed version. Validate
   `codex app-server` compatibility with the pinned T3 Code release. If the
   pins are incompatible, record the failure and propose a revised pair of
   pins before updating the specified target. Do not silently use newer
   versions or update the standalone Codex template.
5. Create a dedicated, unprivileged guest account `smolsbx` for the T3 Code
   server, browser terminals and Codex children. Resolve its UID and GID
   using SmolVM's mount ownership semantics and verify access on each supported
   native host. Check the effective account's write access to the workspace
   and each persistent state subdirectory before opening the server. Report
   a permissions mismatch with the affected path and effective UID/GID.
   Preserve host ownership and permissions of existing project files and
   directory entries, including the workspace mount root. Any initialization
   of private state ownership must be confined to that state, avoid following
   symlinks, and recover from interruption. Keep privileged provisioning and
   account-transition commands on a trusted system PATH. Set the guest user's
   `HOME`, shell, tool paths and mutable runtime directories after dropping
   privileges. Grant no passwordless sudo by default.
6. Provision or relocate root-installed tools for `smolsbx`. The existing
   Codex template links Rust proxies, .NET global tools, pipx tools and
   codebase-memory-mcp from directories under `/root`. Install them in
   accessible locations with the required runtime libraries, and configure
   Rust toolchain homes, Python environments, .NET tool paths and Playwright's
   browser cache accordingly. Apply Git configuration under the selected
   account and verify the mounted checkout passes Git ownership checks.
   Configure rootless Podman/Buildah with writable graph and run directories
   compatible with the guest storage disk and rootless networking. Verify
   actual tool execution as `smolsbx`, including the existing nested container
   smoke check, Rust compilation, .NET tools, Python tooling, Node and
   Playwright Chromium. A PATH lookup alone does not establish access to a
   symlink target or its dependencies. Use a user-writable npm prefix only
   in the unprivileged account's environment if supporting global npm installs.
7. Seed default Codex settings and tools into the T3 Code profile's provider
   directory using missing-file-only semantics. Preserve the existing
   provisions for skills and codebase-memory-mcp. Verify seeded MCP command
   paths and the effective `CODEX_HOME` from a running Codex session. Keep
   the standalone Codex profile's live state and credentials isolated.
   Ensure provider settings and paths work under the dedicated guest account.
8. Install GitHub CLI (`gh`) from official GitHub distribution assets or its
   signed apt repository. Require version `2.81.0` or newer, the minimum
   required by the pinned T3 Code release to report GitHub CLI authentication
   status. Record the exact installed version and architecture in validation.
   If using an archive, verify its published integrity data before extraction.
   Run `gh --version` as `smolsbx` and check that T3 Code recognizes the CLI
   without a minimum-version error. Provision GitHub CLI for optional use in
   the browser terminal. A live GitHub account or pull-request mutation is
   unnecessary for the initial Codex workflow. Document optional sign-in and
   any additional allowed hosts needed for remote repository operations.
9. Place verified download hosts, including the GitHub CLI distribution
   endpoints if required, and supported Codex runtime/authentication hosts in
   the new template's `[network].allow_hosts`. Use the selected
   definition as the sole source of workspace defaults and retain existing
   `--allow-host` normalization and extension semantics. Measure actual host
   requirements in real guest checks and document any additions. The first
   release must not depend on broad access for unvalidated providers.

The [upstream release](https://github.com/pingdotgg/t3code/releases/tag/v0.1.18),
[installer source](https://github.com/pingdotgg/t3code/blob/v0.1.18/scripts/install.sh),
and [Codex provider guide](https://github.com/pingdotgg/t3code/blob/v0.1.18/docs/user/providers-codex.md)
are the provisioning and provider references. The implementation uses the
repository's normal separate SmolVM installation and embedded template model.

## Persistent state and identity

Use this host layout, where `<workspace-path-sha256>` is the existing full
SHA-256 digest of the canonical workspace path used in identity metadata:

```text
~/.smolsandbox/
  harness-home/
    t3code/
      <workspace-path-sha256>/
        t3/
          userdata/
          worktrees/
        codex/
        gh/
        gitconfig
  locks/
    t3code-<workspace-path-sha256>.lock
```

Mount the workspace-specific directory at
`/home/smolsbx/.smolsandbox-state` in the workspace guest. Use its `t3/`
subdirectory as `T3CODE_HOME` and its `codex/` subdirectory as `CODEX_HOME`.
Use the `gh/` subdirectory as `GH_CONFIG_DIR` and `gitconfig` as
`GIT_CONFIG_GLOBAL` so the optional GitHub CLI credentials and Git settings
survive eligible replacement alongside T3 Code and Codex state. Seed defaults
without replacing a user's existing Git configuration. Pass the same explicit
T3 base directory and guest identity to the server, project registration and
pairing operations. Ensure browser terminals inherit the same tool and state
environment as Codex children.
Use the existing workspace mount at `/workspace/myrepo`.

Create private state directories on the host under the normal application
home, with the existing owner-private permission implementation on Unix and
Windows. Ensure the dedicated guest account can write the state subdirectories
and Git configuration file. Keep the state stores logically separate within
the same private mount.
Store the T3 database, WAL, settings, attachments, logs, pairing grants,
identity, secrets, and T3-created worktree data under the persistent T3
home. Keep Codex credential files, configuration, session data and other
required provider state under its persistent provider home. Use file-based
provider credential storage. Keep any optional GitHub CLI credential files
private within the same workspace state boundary.

Resolve the canonical workspace path before deriving the state path. Two
aliases resolving to the same canonical workspace select the same state.
Different workspaces select different T3, Codex and GitHub CLI state, even
when both mount at `/workspace/myrepo`. No automatic credential import from other
profiles or workspaces is included. `CODEX_HOME_DIR` continues to apply to
the standalone Codex profile only.

The persistent state path depends on canonical workspace identity, not
on the definition bytes, runtime version, network allowlist, server port,
forwarded ports or machine name. Preserve the path across eligible stale
replacement, template adoption and machine removal. A workspace moved to a
new canonical path selects a new state directory. Document the location of
the previous state for user-managed recovery.

Include the exact T3 Code state mount in the existing immutable workspace
creation inputs and corresponding machine-inputs metadata. Retain the
canonical option hashing, ownership labels and read-only inventory behavior.
Add the profile and guest state target to `src/metadata.rs` validation. Check
that the T3 Code state mount belongs to the reported workspace path digest;
reject contradictory mount or profile metadata through the existing metadata
status rules. Preserve recognition of existing machine labels and legacy
metadata. Readable metadata does not grant ownership. Ports, credential
values, pairing credentials and server arguments remain outside immutable
machine identity and metadata.

The T3 Code feature introduces creation policy only for newly supported
T3 Code definitions. Keep the existing global `REVISION` if the creation
policy for all previously accepted definitions remains identical. If the
implementation changes creation policy for unchanged existing definition
bytes, increment `REVISION` and update the independent regression expectations
specified in [AGENTS.md](../AGENTS.md).

## Exclusive state use and machine lifecycle

The T3 Code application database uses SQLite WAL mode and an exclusive
server-ownership database. A second VM must never open the same writable
T3 Code home while another server can write to it. T3 Code's guest-local
process or database locking alone does not establish cross-VM exclusion.

Acquire an owner-private host lock keyed by the canonical workspace digest
before starting or mutating the selected T3 Code workspace for `start`.
Hold the lock until the foreground exec has exited and the server is known
to have stopped or the owned VM has been verified stopped. Coordinate lock
ordering with the existing artifact and workspace lifecycle locks. Release
short-lived lifecycle locks at the normal point so unrelated operations can
proceed while the server runs. A second `start` for the same workspace must
fail with a diagnostic identifying the active session before launching any
second server, including when a different definition, generation or allowlist
is selected. Different workspaces may run concurrently using distinct ports.

Under the existing lifecycle locks, check fresh inventory for running or
ambiguous managed machines that could mount this same state directory. Refuse
startup if a previous launcher exited abruptly and a VM may still own the
state. Report the related machine and a recovery action. Require proof the
previous server cannot write before reopening its state. Treat missing,
contradictory or insufficient inventory evidence as a failure to establish
exclusive use. Account for explicit machine-name overrides. Do not remove
or stop an existing running machine merely to acquire T3 Code state.

Use normal `build`, `repair`, stale replacement and purge reconciliation
rules for the workspace and artifact. `build` prepares the new profile's
workspace without opening the T3 server or creating a login machine.
`repair --check` remains read-only. Eligible stale replacement must prepare
and verify the replacement before deleting the stale machine and preserve the
persistent state on all failure paths. Prevent operations that would initiate
concurrent state mutation while the T3 Code server owns the state. Preserve
existing explicit forced machine-removal behavior, including verification
of stop and deletion, without removing the private harness home or lock file.

`start` runs the server in a foreground guest exec and retains the current
owned-machine cleanup guarantees. Run an equivalent of the following command
as the dedicated guest account with the selected provider home and guest
working directory:

```text
t3 serve --host 0.0.0.0 --port 3773 --base-dir /home/smolsbx/.smolsandbox-state/t3
```

Use the selected `--t3-port` instead of `3773` when supplied. Set the server
working directory to `/workspace/myrepo`. Run the following initialization
sequence under the foreground guest exec and the host state-ownership lock.

1. Verify state and workspace permissions, the pinned runtime and provider
   paths, and the provisioned managed policy before running the server.
2. Launch the server as `smolsbx`. A guest-side startup helper may supervise
   the server process and perform the remaining initialization. The foreground
   exec must retain ownership of the server and helper lifetimes.
3. Poll `GET /.well-known/t3/environment` on guest loopback at the selected
   port. Bound each HTTP request to three seconds and the complete readiness
   wait to 180 seconds using an elapsed-time deadline. Check that the selected
   server process remains alive and the response identifies the expected T3
   environment. A connection alone does not establish readiness. If the server
   exits or fails to become ready, report the failure and clean up through the
   normal lifecycle. Perform project registration and pairing only after
   successful readiness.
4. Register the existing mounted directory with the native command
   `t3 project add /workspace/myrepo` using the same T3 base directory. On
   the first successful registration, record completion in the workspace's
   private state or use the existing project's identity to determine that
   registration is complete. Repeat startup without creating duplicate
   projects, renaming existing projects, restoring archived projects, or
   overwriting user-selected project preferences. An existing project for
   the same guest path satisfies initial registration. Avoid invoking the
   native add command against an archived project because the pinned CLI
   restores archived projects. Registration must preserve the existing
   checkout and must not clone or initialize a repository. If registration
   fails, report the error and offer manual selection of `/workspace/myrepo`
   in the browser; leave the operation retryable on the next launch.
5. Issue a direct one-time browser pairing grant for the selected loopback
   port using the native authentication command described below. Publish the
   usable pairing link to the foreground terminal. If grant creation fails,
   report the failure and use normal cleanup so a subsequent start can retry.

Use the existing signal handling and stop guard, with any profile-specific
shutdown needed for T3 Code. Forward SIGINT and SIGTERM to the guest server
and coordinate child cleanup, including browser terminals and provider
processes. On interruption, stop the server and its children, then stop a
machine started by this invocation. Stop any outstanding readiness or
registration helper when the foreground server exits. Run the permitted
informational `--help` and `--version` arguments without
starting a server or running the readiness, registration or pairing sequence.
Preserve the guest command's exit status and existing cleanup-failure
reporting. Verify interrupted launches and abrupt termination recover without
SQLite corruption or a second writer. If a VM remains running after a
failure, retain state and provide a recovery diagnostic on the next launch.

Validate SQLite WAL and locking over the actual host-mounted filesystem,
including persistence across stop/start, abrupt process termination, guest
reboot and stale replacement. If the mount does not support reliable SQLite
operation on a supported host, revise the storage implementation to use a
verified guest-local database with durable, consistent backup and restore
before claiming support on that host. Preserve all committed data across
machine replacement and failure. Copying a live database without a consistent
WAL-aware protocol does not satisfy this requirement.

## Browser access, providers and network policy

Use direct T3 Code browser pairing. Keep the guest listener reachable through
SmolVM forwarding while restricting published host listeners for this profile
to loopback. Account for SmolVM's `SMOLVM_PUBLISH_ADDR` override. Refuse a
non-loopback override or ensure the selected forwarding environment cannot
widen the host listener. Test both supported loopback address families when
available. Retain the existing port policy for other profiles.

Use the pinned upstream pairing mechanism and supply a usable URL whose
origin is the host loopback address and selected T3 port. After the readiness
probe passes, run the equivalent of the following command as `smolsbx` with
the same `T3CODE_HOME` as the running server:

```text
t3 auth pairing create --base-url http://127.0.0.1:3773 --ttl 5m --json
```

Substitute the selected T3 port. Validate the returned JSON `pairUrl` and
the expected host origin. Print the link only to the foreground interactive
terminal, retaining the pairing path and credential exactly. The startup
banner's guest-only URL is unsuitable for the host browser. Use the explicit
loopback base URL from the pairing command for the documented workflow.
Generate a fresh short-lived, one-time grant on each successful start. Allow
the user to pair again following expiration, revocation or loss of browser
state by restarting the workspace through the normal start command. A T3
Connect account is unnecessary. Use the native authentication command's
[upstream implementation](https://github.com/pingdotgg/t3code/blob/v0.1.18/apps/server/src/cli/auth.ts#L66-L136)
and the [Docker startup example](https://github.com/dizys/t3code-docker/blob/6871d29cca5808f68ec234c347d6a8b892068386/docker/entrypoint.sh#L700-L742)
as references for the pairing and readiness interfaces.
Avoid recording one-time pairing links in application metadata, durable logs,
validation artifacts, or noninteractive machine diagnostics. Document how to
revoke sessions and recover from a lost pairing link.

Pairing grants browser access to the guest with the server OS user's
permissions. Provider authentication is independent of browser pairing.
Verify that unauthenticated clients cannot operate the guest, access project
files, or use agent APIs. Keep direct local use independent of cloud relay,
public ingress, automatic tunneling, and hosted web client services. Install
an upstream-managed policy at `/etc/t3code/policy.json`, owned by root and
readable by `smolsbx`. Use the pinned release's policy schema and validate
the file with `t3 policy check /etc/t3code/policy.json` and the effective policy
with `t3 policy show` as the guest account. Require the following limits:

```json
{
  "schemaVersion": 1,
  "organization": "SmolSandbox",
  "limits": {
    "connect": false,
    "previewTunnel": false,
    "telemetry": false,
    "providers": { "allowedDrivers": ["codex"] },
    "updates": { "mode": "off" }
  }
}
```

Retain the upstream `remote` client category so the forwarded host browser
can pair. Omitting that category restricts the server bind to guest loopback
and revokes paired clients. Set `T3CODE_TELEMETRY_ENABLED=false` in the guest
launch environment. Disable automatic provider updates where supported by the
pinned release. Use the upstream policy and configuration interfaces for the
required behavior. The [managed policy reference](https://github.com/pingdotgg/t3code/blob/v0.1.18/docs/user/managed-policy.md)
defines the policy fields. Preserve the guest network allowlist as the
enforced outbound boundary. User additions through `--allow-host` remain
explicit extensions of that policy.

Use browser-based Codex device-code sign-in and API-key configuration. The
Codex app-server and subsequent agent subprocesses must run inside the same
workspace guest and use the explicit persistent `CODEX_HOME`. Configure the
Codex provider instance to use its existing installed CLI, with the absolute
path to the verified binary and the explicit provider home. Use the upstream
existing-provider setup mode and keep its executable selection fixed by the
managed provider configuration. Extend the policy's `limits.providers.instances.codex`
entry with `locked: true` and the verified absolute `binaryPath`. Set the
provider home through the supported configuration field or the inherited
`CODEX_HOME`. Validate the resulting policy and the pinned CLI's independent
device-code and API-key sign-in with that configuration. Locking provider
launch settings can disable the alternative ChatGPT-managed Codex runtime;
the specified workflow uses the installed Codex CLI. Verify the provider
does not download or select another version on detection or restart. Persist
the provider's authentication, settings and sessions across launches.
Accept a nonempty host `OPENAI_API_KEY` as an optional runtime
secret reference, with the same secret handling guarantees as standalone
Codex. Verify that the server passes the secret to the provider child. An
absent or empty variable supplies no secret. A secret value must never appear
in SmolVM arguments, machine labels, selected definitions, or application
logs. Document provider precedence when using a stored login and an explicitly
supplied key, based on the verified pinned behavior.

The T3 Code profile has no separate `smolsbx login` machine. When `login`
selects T3 Code, return the existing no-separate-login error path before
SmolVM discovery or mutation and direct the user to start the workspace,
pair the browser and configure Codex. Adapt successful build guidance to show
the T3 Code start command with its required port and definition selection.
Preserve existing login commands, authentication allowlists and build guidance
for the other profiles.

The browser terminal uses the native `node-pty` pseudo-terminal (PTY)
implementation bundled in the release. Verify that the dedicated account
can allocate a PTY through `/dev/ptmx` and `/dev/pts` on both guest
architectures. Open a terminal through the paired web interface and check
interactive input, output, resize, shell exit, and termination of the PTY and
child processes when the server stops. Verify the shell's effective identity,
working directory, persistent provider and Git settings, and actual tool
execution. Test the server's PTY support through the browser even when
`t3 --version` and noninteractive provider commands already succeed. Diagnose
native module loading and executable helper permissions if allocation fails.
The [upstream PTY adapter](https://github.com/pingdotgg/t3code/blob/v0.1.18/apps/server/src/terminal/NodePtyAdapter.ts)
and [Docker troubleshooting record](https://github.com/dizys/t3code-docker/blob/6871d29cca5808f68ec234c347d6a8b892068386/docs/troubleshooting.md)
describe the bundled native implementation and failure conditions.

Retain the existing Playwright development tools and verify their Chromium
runtime under `smolsbx`. The separate Docker browser image installs Chromium
and browser MCP servers for server-hosted browser automation and disables the
Chromium sandbox to accommodate container restrictions. The initial local
host-browser workflow uses the native T3 web interface. Keep the existing
Chromium security settings while validating the guest's development tools.
Leave `T3CODE_SERVER_BROWSER_SANDBOX` at its upstream default.
Server-hosted streamed previews and browser-specific MCP integration require
separate implementation and validation.

The supported thread workflow uses the mounted checkout. Validate editing,
terminal commands, Git status and resulting host files. Document that T3
Code's optional managed worktrees are outside initial support. Keep the T3
home and all worktree data through ordinary machine removal and replacement.
If the pinned UI enables worktree creation, avoid automatic worktree creation
in the documented workflow and verify that worktree creation or failure leaves
the mounted checkout and Git metadata recoverable. Full worktree support
requires independent guest/host path and persistence validation.

## Acceptance criteria

| ID | Required result | Verification |
| --- | --- | --- |
| AC-01 | `t3code` is accepted everywhere a shipped harness is selected, and the embedded template is recognized as current. Configuration generation and adoption work offline on all distributed targets. | Run help, create-config, reset-config and update-config with an empty `PATH`. Compare generated bytes and backups, reject existing destinations and invalid definitions, and check all five profile choices. |
| AC-02 | The new definition provisions the complete official T3 Code archive, pinned Codex and accessible development tools, including a supported GitHub CLI. | Inspect template commands, pin checks, archive layout and executable permissions for native modules/helpers. Provision both Linux guest architectures. Exercise checksum mismatch and failed download. Verify pinned versions, `gh` >= 2.81.0, GitHub CLI detection, and actual execution of Rust, .NET, Python, Node, Playwright, MCP and rootless container tooling as `smolsbx`. |
| AC-03 | `build` prepares a T3 Code workspace with no login machine; `login` reports the browser workflow without SmolVM access. | Record independent test-adapter command traces and exit results. Verify named and default definitions and build guidance; run `login` without a runtime. |
| AC-04 | Explicit server-port selection works, and invalid or missing mappings fail before machine mutation. Published ports remain an exact mutable set. | Exercise default and alternate server ports, additional ports, invalid values, missing mapping, duplicates, collisions and profile-specific rejection. Compare machine names and creation hashes across port-only changes. Verify no hidden mapping. |
| AC-05 | T3 Code serves the browser and WebSocket API from the guest on the selected port, registers the mounted project and issues a host-reachable native pairing grant after readiness. | Verify readiness precedes registration and pairing. Exercise stalled HTTP requests, deadline, premature server exit, project-registration failure and grant-creation failure. Restart and check that registration remains idempotent and existing titles, archived state and preferences persist. Pair with the loopback URL and five-minute token, reject unauthenticated operations, revoke a client and obtain a fresh link on restart. Repeat with an alternate port. |
| AC-06 | Codex runs in the guest as the selected unprivileged account, detects the pinned existing CLI, authenticates and edits the mounted project. The browser terminal supports interactive commands with the same account and tool environment. | Use a real Codex account for device-code sign-in and an API key for the alternative path. Run a thread containing a verifiable tool action, inspect child identity, absolute provider path and host file changes, restart and resume. Test absent, empty and nonempty host keys without recording values. Verify browser PTY input, output, resize, shell exit, working directory, tool paths, native module/helper permissions and cleanup on both guest architectures. |
| AC-07 | Workspace-specific state is private, stable across eligible replacement, and isolated from other profiles and workspaces. | Compare canonical path aliases and two distinct paths. Verify mount options, metadata, guest UID/GID and writability, host ownership preservation (including the workspace root), symlink-safe state initialization, seed preservation and independent thread histories/credentials. Verify Git configuration and GitHub CLI state paths and persistence. Change allowlist, template and runtime identity; verify the same workspace state path and preserved contents. |
| AC-08 | At most one server can write a workspace's persistent T3 state, including competing configurations and crash recovery. | Race overlapping starts for the same path and different paths. Simulate launcher death, inventory failure, a running old machine and name override. Verify no second exec for the same state and no automatic deletion of running machines. Test real SQLite WAL recovery and committed thread data after abrupt termination. |
| AC-09 | Normal foreground shutdown and failure cleanup preserve state and the existing VM lifecycle contract. | Test browser close, Ctrl-C, SIGTERM, server launch failure, nonzero exit, stop failure, forced removal, stale replacement success and replacement failure. Verify command ordering, shutdown of surviving startup helpers, PTYs and provider children, no lingering server after successful cleanup, and retained credentials, files and database. |
| AC-10 | The effective managed policy and guest network policy support local browser/Codex use without cloud relay, telemetry, public ingress, unapproved providers or floating updates. | Check policy syntax and effective state with upstream CLI commands. Verify the locked existing Codex provider, allowed driver, disabled updates, Connect, preview tunnel and telemetry, and successful forwarded browser pairing. Inspect effective allowlist and trace real guest traffic during provisioning, pairing and agent use. Reject non-loopback publishing and unauthorized operations, and verify an unlisted external host remains blocked. Check explicit `--allow-host` additions still work. |
| AC-11 | Existing machine operations and profiles retain their documented behavior. T3 Code metadata is recognized consistently in every listing format. | Run independent listing, identity, port, removal, purge, configuration adoption and lifecycle regressions. Check human/JSON/YAML output, invalid metadata handling, state preserved after removal, and the existing four templates' bytes and profile behaviors. |
| AC-12 | Documentation describes the complete supported workflow and state/recovery behavior. Application versions agree and validation is recorded. | Review README, operating reference, context glossary where applicable, CLI help, Cargo manifests and validation records. Run all seven independent Rust checks in AGENTS.md. |
| AC-13 | The supported native virtualization host matrix has real end-to-end T3 Code evidence, including bundled native runtime, PTY, tool, mount-permission and persistence compatibility. | Record the host OS/architecture, SmolVM version, guest architecture and kernel, T3 Code and Codex pins, GitHub CLI version, readiness, real browser pairing, project registration, native terminal, nonroot tool execution, provider operation, effective policy, persistence, shutdown and isolation observations for Linux x64, Linux ARM64, macOS ARM64 and Windows x64. Keep Windows ARM64 offline-only. |

## Implementation and validation

Update `src/cli.rs`, `src/config.rs`, `src/template_history.rs`,
`src/lifecycle.rs`, `src/metadata.rs` and the affected independent tests as
required by the profile contract. Review the existing `tests/application.rs`,
`tests/cli_contract.rs`, `tests/config_adoption.rs`, `tests/identity_metadata.rs`,
`tests/listing.rs`, `tests/removal.rs`, and `tests/differential.rs` coverage.
Preserve the template history for the four existing profiles and include the
new profile in current recognition. Update [README](../README.md),
[operating reference](../RUST-APPLICATION.md), and [context](../CONTEXT.md)
during implementation. Document any explicit additional configuration
requirements established by real guest validation.

Increment the minor version from the actual implementation baseline in
`Cargo.toml` and the matching `smolsandbox` entry in `Cargo.lock`, resetting
the patch to zero. From `0.17.2` the version would become `0.18.0`. Adding this
specification leaves the software version unchanged.

Run the seven independent Rust checks in [AGENTS.md](../AGENTS.md). Record
results in `FEATURES/feature-0024-validation.md` with each acceptance criterion,
tested revision, native host and toolchain, upstream artifact evidence, actual
commands, and pending guest or provider tests. Append observations and pending
native checks to [Feature 0010 validation](feature-0010-validation.md) while
preserving previous evidence and source revisions. Test-adapter execution and
cross-compilation establish their respective checks only. Real guest and
provider checks are required for acceptance of the runtime feature.

The preparation environment has no SmolVM executable or `/dev/kvm`. The
research record therefore establishes upstream capabilities and design inputs,
with all real guest acceptance checks pending. If the proposed guest user,
SQLite storage, pairing URL or pinned provider combination fails validation,
record the reproduction and resolve the affected design before marking the
feature `Implemented`.
