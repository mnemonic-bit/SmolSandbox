# smolsandbox: operation and validation

This is the authoritative operating reference for the Rust `smolsandbox`
application, invoked with `smolsbx`. Start with the
[README first-use sequence](README.md#first-use).
The application supports Claude, Codex, OpenCode, Hermes Agent, and T3 Code through
complete user-owned Smolfile definitions and a separately installed SmolVM.

The Rust documentation reflects source removal in commit
`28087885c2b84077c62ee92c5560a2cab1b68997`. Final cutover acceptance remains
pending because real guest validation has not been established for every
required profile and supported virtualization host. The
[Feature 0010 validation record](FEATURES/feature-0010-validation.md) separates
observed checks from outstanding gates. The historical completion decisions
for Features 0004 and 0009 remain recorded in their validation records.

## Executable and host requirements

Use the README's platform download buttons or open the
[latest release](https://github.com/mnemonic-bit/SmolSandbox/releases/latest).
Select the binary ZIP for the host's operating system and architecture.
Each binary ZIP contains only `smolsbx` (Windows: `smolsbx.exe`) at its root.
Extract the executable to a directory on `PATH`; use an extractor that retains
Unix executable permissions on Linux and macOS. GitHub's source-code ZIP and
tarball links contain source and are separate from the binary ZIPs.

Build the application from this checkout with a Rust toolchain:

```text
cargo build --locked --release --bin smolsbx
```

Copy `target/release/smolsbx` (Windows: `smolsbx.exe`) to a directory
on `PATH`. The executable embeds every configuration template at compile
time. Running the copied executable needs no checkout, adjacent resources,
host Bash/Python, host harness installation, or Rust toolchain. Guest
provisioning can use shell commands, Python, and other tools from its template.

Install [SmolVM](https://github.com/smol-machines/smolvm#install) separately.
SmolVM is neither bundled nor downloaded by this application. Runtime
selection uses `--smolvm <path>`, then nonempty `SMOLVM_BIN`, then `PATH`.
An explicit selection that fails is an error; another executable is not
silently selected. Capability preflight checks the required SmolVM operations,
inventory JSON, and native virtualization prerequisites before lifecycle
mutation. Help, version, and configuration generation require no SmolVM.

The [native CI matrix](.github/workflows/rust.yml) defines five CLI distribution
targets. The sandbox prerequisites distinguish compatible virtualization hosts
from the Windows ARM64 CLI-only target:

| Host | Architecture | Sandbox prerequisite | Rust target |
| --- | --- | --- | --- |
| Linux | x86-64 | Read/write access to `/dev/kvm` | `x86_64-unknown-linux-gnu` |
| Linux | ARM64 | Read/write access to `/dev/kvm` | `aarch64-unknown-linux-gnu` |
| macOS | ARM64 | Hypervisor.framework | `aarch64-apple-darwin` |
| Windows | x86-64 | Windows Hypervisor Platform | `x86_64-pc-windows-msvc` |
| Windows 11 | ARM64 | Unsupported sandbox runtime | `aarch64-pc-windows-msvc` |

Windows ARM64 supports help, version, and configuration generation without
SmolVM. Sandbox creation and guest execution remain unsupported on Windows
ARM64; production virtualization preflight rejects that host before lifecycle
mutation. A compatible upstream runtime and real guest evidence are required
before enabling Windows ARM64 virtualization in a separate feature.

macOS Intel remains outside this release matrix. A configured CI job or
successful cross-compilation does not establish native execution or real guest
compatibility. Recorded native mocked results and real guest
procedures have separate evidence requirements under
[validation and cutover gates](#validation-and-cutover-gates).

### Command migration

Version `0.10.0` renames the command from `smolsandbox` to `smolsbx` and the
Windows executable from `smolsandbox.exe` to `smolsbx.exe`. Update scripts
and shell aliases to invoke `smolsbx`; subcommands and options keep their
existing syntax. This breaking change provides no compatibility binary,
wrapper, symlink, or second Cargo target named `smolsandbox`. Previously
installed executables remain the user's responsibility; `smolsbx` neither
finds nor removes those files.

To install from this checkout instead of copying the release executable:

```text
cargo install --locked --path . --bin smolsbx
```

The Cargo package and library crate remain `smolsandbox`. User and repository
`.smolsandbox` directories retain their names, including definitions,
credentials, artifacts, caches, locks, and persistent harness homes. Keep
using existing definitions and authentication state. The rename alone does
not regenerate definitions, require authentication again, or recreate managed
machines. Machine identity, policy revision, metadata, and template bytes
remain unchanged. Existing installed commands can share those retained paths;
the application does not migrate files to `.smolsbx`.

## Configuration and profiles

Generate one complete definition without network access or SmolVM:

```text
smolsbx create-config --harness codex
```

The command accepts exactly `claude`, `codex`, `opencode`, `hermes`, and `t3code`.
Each embedded template installs development tools and one harness in the
guest. The default destination is `~/.smolsandbox/default.smlbx`.
Creation is atomic and refuses to replace an existing destination, including
one published concurrently. Invalid choices create no directories or files.

Use `--smolfile <path>` to choose a destination. Relative destinations resolve
against the invocation directory; absolute paths are accepted. Missing parent
directories are created. Existing destination files are never overwritten,
and existing directory permissions are preserved for a custom destination.
Configuration creation ignores `BASE_SMOLFILE` and repository discovery.

```text
smolsbx create-config --harness claude --smolfile claude.smlbx
smolsbx build --smolfile ./claude.smlbx /path/to/project
smolsbx login --smolfile ./claude.smlbx
smolsbx start --smolfile ./claude.smlbx /path/to/project
```

Inspect and edit the generated file. Preserve its single
`# codex-sandbox-harness: <identifier>` metadata line. The definition marker
remains a compatibility identifier. New machines use the `SmolSandbox.`
managed-label namespace for every profile and machine kind. Updating the
executable does not rewrite existing definitions, credentials, or machine
metadata.

### Machine label namespace transition

The Bug 0007 correction replaces `codex-sandbox.` with `SmolSandbox.` for
new creation labels. Existing old-prefix machines remain readable without
relabeling. Ownership readers accept either prefix and combine fields from
both prefixes. If both prefixes contain the same ownership key, their values
must agree exactly. Any unequal duplicate ownership value makes the machine
ambiguous and blocks lifecycle mutation; `--force` does not override the
contradiction. Inspect the raw SmolVM inventory and resolve the conflicting
labels or remove the affected machine through SmolVM before retrying.

Descriptive labels alone never establish ownership. Descriptive readers use
the new key with old-key fallback. Unequal duplicate descriptive values mark
the metadata invalid without changing ownership authority. The raw query
below uses the new creation key; for an old-only machine, query
`codex-sandbox.machine-inputs` instead.

Existing machines retain their creation-time policy revision. The policy
revision increment selects new login and workspace machine names under the
normal stale-machine rules. Use `smolsbx repair --check` to inspect workspace
selection and `smolsbx repair --replace-stale` for an eligible stale
replacement; the existing definition and harness home remain user-owned. The label
namespace is not a base-generation or workspace-hash input. Base artifacts
and base-generation cache paths retain their identity for unchanged
definition bytes and SmolVM version.

### Whole-file selection

Lifecycle commands, `update-config`, and `reset-config` select one complete
file. Selection uses this precedence.

1. Use `--smolfile <name-or-path>` when supplied.
2. Otherwise, use nonempty `BASE_SMOLFILE` as an explicit path.
3. Otherwise, select the filename `default.smlbx`.

A bare flag filename is matched exactly under the selected workspace's
repository `.smolsandbox/` directory, then under `~/.smolsandbox/`. The
repository is the nearest workspace ancestor with a `.git` directory or file.
Without a workspace argument, selection uses the invocation directory.
Outside a repository, filename lookup searches only the user directory.
A missing named file never selects the default. An invalid, unreadable, or
unsupported nearer file fails instead of falling back to a farther candidate.

An absolute path or a value containing a native path delimiter is an explicit
path. Relative explicit paths resolve against the invocation directory,
including when another workspace is supplied. Explicit paths bypass filename
lookup. `BASE_SMOLFILE` always has explicit-path semantics, even for a bare
filename. The executable's directory is not a search path.

```text
smolsbx start --smolfile claude.smlbx /path/to/project
smolsbx build --smolfile ./configs/custom.smlbx /path/to/project
```

In the first example, `claude.smlbx` must already exist in the repository or
user lookup directory. A file generated in the invocation directory is selected
with an explicit path such as `./claude.smlbx`.

### Template adoption

When `build` or `start` selects a definition that matches an older shipped
template byte for byte, it prints one warning with the definition path,
harness, and a quoted `update-config --smolfile` command. The operation
continues with the selected definition.

```text
smolsbx update-config [--smolfile <name-or-path>] [WORKSPACE]
smolsbx reset-config --harness <profile> [--smolfile <name-or-path>] [WORKSPACE]
```

`update-config` replaces an exact older match with the current embedded
template for the same harness. A current match succeeds without writing.
Changes to comments, whitespace, or line endings can produce an unrecognized
digest. The command refuses an unrecognized definition and preserves its bytes.

Use `reset-config` to restore shipped defaults for a customized definition or
switch harnesses. Choose `claude`, `codex`, `opencode`, `hermes`, or `t3code`. Review the
displayed path and target harness, then enter `y` or `yes` at the interactive
prompt. Enter, a negative reply, or end of input cancels. Piped confirmation
is refused. The command saves the original bytes to a unique sibling backup
before replacing the definition. To recover, copy the printed backup over the
definition before running another lifecycle command.

Both commands work offline with host file access. They fail if the selected
file is missing or unreadable. If a recheck detects a change, the command
refuses to publish the replacement. If the selected file is a symbolic link,
the command replaces its target and places any backup beside that target.
Use `create-config` to publish to a separate destination. It refuses to
overwrite an existing file.

Changed definition bytes select a new base generation on the next `build` or
`start`. An existing workspace machine may require
`smolsbx repair --replace-stale` with the same definition selection. A separate
creation-policy revision change can also require stale replacement.

To review the shipped Codex skills defaults against a customized definition,
generate a separate file and compare the two definitions.

```text
smolsbx create-config --harness codex --smolfile ./codex-all-skills.smlbx
git diff --no-index ./codex-current.smlbx ./codex-all-skills.smlbx
smolsbx build --smolfile ./codex-all-skills.smlbx /path/to/project
smolsbx login --smolfile ./codex-all-skills.smlbx
smolsbx start --smolfile ./codex-all-skills.smlbx /path/to/project
```

Replace `./codex-current.smlbx` with the existing selected definition.
`git diff --no-index` exits 1 when the files differ. Review the differences
before running the lifecycle commands, or carry the desired changes into
your existing definition and explicitly select that file. Reusing unchanged
definition bytes retains the previous tool pins and runtime selection.
Keep the persistent harness home: missing-files-only seeding preserves
existing credentials, settings, skills, and sessions. Upstream Codex may
migrate its own state; compatibility of migrated state with older Codex
releases requires separate validation.

New Codex definitions install every installable skill discovered by skills CLI
`1.8.1` in `mattpocock/skills`, including `grill-me` and `grilling` while those
skills remain upstream. Provisioning resolves the unpinned upstream repository;
reusing an existing base does not fetch newer skills. The prepared Codex home
contains complete skill directories and supporting files without depending on
the installer source directories. Missing-files-only seeding adds missing skill
resources to an empty or retained persistent home. Existing skill files,
including user edits, remain byte-for-byte unchanged across repeated seeding.
Seeding does not force skill updates or delete skills removed upstream.

### Guest toolchain migration

Feature 0016 templates select Debian trixie, Node channel 26, and .NET SDK
channel 10.0. Fresh provisioning resolves the available channel patches.
The shared global EF tool is `dotnet-ef` 10.0.15, intended for EF 10 projects.
Install any additional .NET runtime through an explicitly edited user
definition. Select another EF major through that definition or a
project-local tool manifest, with the tool's required runtime installed.
The templates install no additional .NET 8 runtime. Validate restore, build,
migrations, and diagnostics against each project's runtime after adopting a
definition.

The Codex template selects Codex 0.171.0, skills CLI 1.8.1, and
codebase-memory-mcp v0.12.1. Upstream MCP release guidance calls for a
one-time rebuild of existing project indexes after the update. Reindex the
project before checking MCP queries, while retaining the persistent Codex
home and MCP registration.

The shared tools move to Vitest 5.1.0, npm Playwright 1.65.0, Python
Playwright 1.65.1, uv 0.13.8, pytest 9.2.0, and Ruff 0.17.5. Install and
launch Chromium separately through both Playwright bindings; their package
versions do not establish equal browser revisions. uv and Ruff cross minor
version boundaries. Check dependency resolution, lint results, and formatting
on representative project files before adopting their changed behavior.
The [Feature 0016 validation record](FEATURES/feature-0016-validation.md)
tracks observed checks and outstanding native and guest evidence.

### Harness profiles and authentication

The application uses these profile-specific commands and mounts:

| Profile | Guest launch | Guest authentication command | Persistent guest state mount |
| --- | --- | --- | --- |
| Codex | `codex --no-daemon` | `codex login --device-auth` | `/root/.codex` |
| Claude | `env CLAUDE_CONFIG_DIR=/root/.claude claude` | `env CLAUDE_CONFIG_DIR=/root/.claude claude auth login` | `/root/.claude` |
| OpenCode | `opencode` | `opencode auth login` | `/root/.local/share/opencode` |
| Hermes Agent | `hermes` | `hermes setup` | `/root/.hermes` |
| T3 Code | `/usr/local/bin/smolsbx-t3-start PORT` | Browser Codex authentication | `/home/smolsbx/.smolsandbox-state` |

Run `smolsbx login` after `build` to execute the selected authentication
command. Login requires an existing current-generation login machine and
never creates a missing one. Use the same `--smolfile` selection as the build.
Only the selected harness's persistent home is mounted. Initial seeding copies
missing files without overwriting existing credentials, settings, or sessions;
a seed failure produces a warning and preserves existing contents.

Each login machine has the profile's authentication allowlist. If a selected
provider needs other hosts, authenticate inside the harness on a workspace
machine with the required `--allow-host` additions. Harnesses manage their own
provider settings and credentials. Claude also supports `/login` within its
interactive harness; OpenCode login selects a provider; Hermes login runs its
setup workflow.

For Codex and T3 Code workspace starts, a nonempty host `OPENAI_API_KEY` is passed by a
SmolVM environment-variable secret reference. The value is never written into
machine arguments or the definition. Other profiles do not receive Codex
launch flags or that secret reference by default.

### T3 Code workspaces

T3 Code uses upstream 0.1.18, Codex CLI 0.171.0 and GitHub CLI 2.83.2.
The server, browser terminal and Codex processes run under the guest account
`smolsbx`. The dedicated account uses the UID and GID reported by the host
state mount. The launcher checks write access before starting the server.
A permissions mismatch fails startup. Resolve the host mount permissions
before retrying.

```text
smolsbx create-config --harness t3code --smolfile t3code.smlbx
smolsbx build --smolfile ./t3code.smlbx /path/to/project
smolsbx start --smolfile ./t3code.smlbx --port 3773 /path/to/project
```

The required `--port` must equal the server port selected by `--t3-port`
(default 3773). Additional explicitly published development ports are allowed.
For concurrent workspaces, select distinct ports. A host or guest port
collision fails startup. Host forwarding must use a loopback listener.
The server listens inside the guest, waits for its environment endpoint,
registers the mounted project, and prints a native five-minute pairing URL.
Browser pairing grants guest access under the dedicated account. Revoke
clients through the T3 Code authentication settings. Restart the server to
obtain a fresh pairing link. Keep the invoking terminal open while using the
web interface. Ctrl-C ends the invocation. The informational guest arguments
`--help` and `--version` are supported with the required port selection.

Use Codex device-code sign-in or API-key configuration in the paired browser.
A nonempty host `OPENAI_API_KEY` can also supply a runtime secret reference.
The precedence of stored login and an explicitly supplied key still requires
verification with the pinned provider. Optional GitHub CLI sign-in can use
`gh auth login` in the browser terminal. Use `--allow-host` to authorize any
additional remote repository hosts required for your workflow.

The host state directory is
`~/.smolsandbox/harness-home/t3code/<canonical-workspace-path-sha256>/`.
The guest exposes `t3/` as `T3CODE_HOME`, `codex/` as `CODEX_HOME`, `gh/` as
`GH_CONFIG_DIR` and `gitconfig` as `GIT_CONFIG_GLOBAL`. State is private to the
canonical workspace and survives machine removal and eligible replacement.
Moving a checkout changes the digest. The previous directory remains at its
original digest for user-managed recovery. Keep the server stopped during
manual state recovery. If a previous launcher exited abruptly, inspect the
related machine with `smolsbx list --all` and stop it before retrying. The host
lock prevents overlapping starts for the same canonical workspace.

Use local workspace threads in `/workspace/myrepo`. Managed Git worktrees,
other provider drivers, cloud relay, desktop and mobile clients, streamed
browser previews and background services are outside the initial support
scope. Preserve existing worktree data when recovering or replacing machines.
Native guest provisioning, browser pairing, provider operation, mount
permissions, SQLite persistence and PTY compatibility remain pending in the
[Feature 0024 validation record](FEATURES/feature-0024-validation.md).

## Lifecycle commands

All lifecycle commands accept `--smolvm`. Commands other than `remove` accept
`--smolfile`. `build`, `start`, `list`, `remove`, and `repair` accept an optional
workspace; `clean` accepts a workspace only with `--workspace`. The current
directory is the default workspace. `remove --global` rejects a workspace.

| Command | Effect |
| --- | --- |
| `build [WORKSPACE]` | Build or reuse the selected base, then prepare login and workspace machines. |
| `start [WORKSPACE] [-- HARNESS_ARGS...]` | Reconcile the workspace and exact port set, then launch the selected guest harness. |
| `login` | Run the selected profile's authentication workflow in its prepared login machine. |
| `repair --check [WORKSPACE]` | Inspect workspace reconciliation without writing state or taking lifecycle locks. |
| `repair --replace-stale [WORKSPACE]` | Prepare and verify the desired machine before deleting eligible stale machines. |
| `list [WORKSPACE] [--all] [--format yaml\|json]` | Inspect managed machines and compare identities without lifecycle locks or application writes. |
| `clean [--workspace [WORKSPACE]]` | Delete the selected generation or one workspace's managed machines. |
| `remove [WORKSPACE] [--global] [--all] [--force] [--dry-run]` | Delete eligible older-policy machines, with independent scope, revision, running-state, and preview options. |
| `purge [--force \| --force-all]` | Delete eligible stopped machines and unprotected superseded artifacts. |

A completed build attempts conservative purge. A refusal or failure in that
post-build purge is reported as a warning and does not change a successful
build into a failure.

All commands accept the Boolean global option `--verbose` before the
subcommand or among application arguments, before or after WORKSPACE.
Repeating the flag has the same effect as specifying it once. No environment
variable or persistent setting enables verbosity.

By default, routine SmolVM management output and internal noninteractive
guest-command output are suppressed on success and failure. Application
results, selection information, warnings, and errors remain visible. Failures
identify the operation and explain how to enable runtime diagnostics.
With `--verbose`, management stdout and stderr stream live to application
stderr. Version, inventory, and capability query stdout remains internal;
verbose mode exposes query stderr. Structured `list` output writes the same
single YAML document or JSON object to stdout in either mode, with empty
stdout on inventory failure.

```text
smolsbx build /path/to/project
smolsbx --verbose build /path/to/project
smolsbx build --verbose /path/to/project
smolsbx start /path/to/project --verbose
smolsbx list --all --format json --verbose
smolsbx start /path/to/project -- --verbose
```

Interactive shell, harness, and login sessions inherit stdin, stdout, and
stderr in both modes. Prompts, authentication instructions, and terminal
control remain visible. Preparations before the session and cleanup after
the session follow the management output policy. Runtime connection messages
from the attached interactive process remain visible with the guest output.
`start --verbose` configures application output; `start -- --verbose` passes
the flag unchanged to the guest harness. Application flags before the first
standalone `--` are never forwarded to the guest.

Application help and version require neither a definition nor SmolVM.
Arguments after the first standalone `--` on `start` belong to the guest
harness and retain their argument boundaries:

```text
smolsbx --help
smolsbx --version
smolsbx start --help
smolsbx start /path/to/project -- --help
```

The third command displays application options; the fourth launches the guest
harness with its own `--help` argument. Unknown options, conflicting modes,
excess positional arguments, and invalid option values exit `2`. Operational
failures exit nonzero.

### Identity and additional hosts

The complete selected definition bytes and SmolVM version determine the base
generation. Workspace identity covers the base artifact path, runtime CPU and
memory allocation, canonical workspace and harness-state mounts, and the
complete effective network allowlist. The runtime revision also participates
in managed machine names and ownership. Reopening the same configuration and
runtime revision reuses the workspace machine and its writable overlay.

Repeat `--allow-host` on `start` or `repair` to extend the selected definition's
allowlist. Values are sorted and deduplicated. Additional hosts may appear
before or after the workspace, before the standalone `--`. A host is nonempty,
contains no line breaks, and does not begin with `-`.

```text
smolsbx start --allow-host packages.example.com /path/to/project --allow-host downloads.example.com
smolsbx repair --check --allow-host packages.example.com --allow-host downloads.example.com /path/to/project
```

Repeat the same additions when inspecting or replacing that workspace
configuration. A host already in the definition does not make a configuration
custom; an additional host beyond the definition does. Changing immutable
options selects a different workspace machine. Ports are mutable and excluded
from immutable identity.

### List machines and compare selection

List all workspace generations, profiles, revisions, and configurations
associated with the canonical current directory or an explicit workspace:

```text
smolsbx list
smolsbx list /path/to/project
smolsbx list --all
smolsbx list --all --format yaml
smolsbx list /path/to/project --format=json
smolsbx list --all --json
smolsbx list --smolfile ./codex.smlbx --allow-host packages.example.com /path/to/project
```

`--all` adds other workspaces, shared builders and login machines, and
unassociated legacy rows. An explicit workspace still selects the comparison
context with `--all`. A repository subdirectory remains a separate workspace.
The workspace path hash establishes association across generations; a legacy
name or configuration hash cannot recover a path. Scoped output counts
workspace candidates with missing or malformed path hashes without claiming
that those candidates belong to the reference workspace.

The reference uses the same selected definition, runtime version, artifact
directory, harness home, immutable options, and machine-name override as
`start`. Repeat the same `--allow-host` additions to compare a custom
configuration. `list` rejects `--port`, mutation flags, and guest arguments.
The raw runtime state remains separate from the identity assessment:
`selected`, `different-policy`, `different-base`, `different-configuration`,
`other-workspace`, `shared`, `unassessed`, or `unknown`. Reasons describe all
known differences relative to the invocation. An unfamiliar runtime state
remains visible with an explanation that lifecycle compatibility is unknown.
Assessments neither authorize deletion nor guarantee artifact availability,
port reconciliation, guest boot, or authentication.

When automatic lookup finds no default definition, listing still succeeds
and reports unavailable reference fields. Explicit missing definitions,
including `BASE_SMOLFILE`, and invalid or unreadable selected definitions
remain errors. `--allow-host` requires an available definition. Listing never
falls back past an invalid nearer definition.

With neither output selector, `list` prints human-readable text. The default
does not depend on terminal detection, redirection, or environment variables.
Use `--format yaml` or `--format json` before or after WORKSPACE; equals-sign
syntax such as `--format=yaml` is also supported. Acceptable values are exactly
the lowercase strings `yaml` and `json`; `--format text` is invalid.
`--json` remains a supported compatibility alias for `--format json` without
a deprecation warning. Combining `--json` with any `--format`, or repeating
`--format`, is an argument error regardless of order or value. Argument errors
exit 2 with empty stdout before any SmolVM query. `--format` is specific to
`list`; it does not configure other commands or persist a setting.

Human output prints the reference, full machine identities, `WORKSPACE`, and
`HARNESS`. One blank line separates the reference, optional warnings, summary,
and machine table. One blank line separates complete machine entries; their
reason and metadata lines stay adjacent. Empty scopes print `No matching
machines.` in place of the table. New machines record their full canonical
workspace path and profile.
Builders and login machines display `shared`. For older workspace machines,
a matching reference association hash permits a path display with source
`reference`; other unknown paths display `unknown`. Listing does not search
other workspace directories or read historical definition paths.

New builders, login machines, and workspace machines carry two compact JSON
labels: `SmolSandbox.base-inputs` and `SmolSandbox.machine-inputs`, each
with label schema version `1`. Base inputs record the normalized SmolVM
version, selected definition path, full SHA-256 of the exact definition bytes,
and harness profile. Machine inputs record the workspace path (`null` for
shared machines) and sorted, deduplicated creation options. Human output
prints every recorded input without truncation and escapes terminal controls.
These values describe the creation request, not subsequent external edits or
current guest state. Definition contents and credentials are excluded.
The fingerprint identifies bytes; reproducing the base ID requires those
original bytes and the recorded runtime version. The recorded source path
does not establish that a file still exists or matches the fingerprint.

Workspace options include the artifact path, memory, CPUs, both volume
mappings, and every effective host. Their canonical JSON array reproduces
`workspace-sha256`. Login options contain their artifact, harness mount, and
separate authentication hosts; builder options contain their selected
definition path. Names, labels, ports, guest arguments, and secret references
are excluded from these arrays. Existing machines retain their original
labels when reused. There is no metadata backfill or automatic replacement.
Definition, artifact, harness-home, and workspace paths must be UTF-8;
unsupported path bytes fail before lifecycle writes.

`--format json` writes one compact object followed by a newline, byte-for-byte
equivalent to `--json`. `--format yaml` writes one YAML 1.2 mapping document
with two-space indentation, block mappings and nonempty sequences, and no
tags, anchors, or document markers. Both formats preserve native string
values, nested metadata, integer types, `null` values, and empty arrays (`[]`).
YAML quotes and escapes strings where required to preserve their values.
Both outputs end with one newline and retain schema `version: 1`.

The report contains `version`, `scope`, canonical `workspace`,
`reference`, `unassociated_workspace_count`, `warnings`, and sorted `machines`.
The reference contains `definition`, `base_id`, `revision`,
`workspace_sha256`, and `desired_machine`; unavailable values are null.
Each row contains `name`, raw `state`, `kind`, `base_id`, `revision`,
`workspace_path_sha256`, `workspace_sha256`, `configuration`, `source`,
`assessment`, and `reasons`. Sources are `labels`, `legacy-name`, or `unknown`.
Every row also contains `workspace_path`, `workspace_path_source` (`label`,
`reference`, or `unknown`), `harness`, decoded `base_inputs` and
`machine_inputs`, `metadata_status`, and `metadata_reasons`. Unavailable
components are null. Shared rows always have a null path and source `unknown`.
Metadata status precedence is `invalid`, `unsupported`, `complete`, `partial`,
then `unavailable`. Invalid or future components remain null while an
independently valid component remains visible. Descriptive metadata never
changes ownership, association scope, identity assessments, or deletion
authorization. Malformed inventory is fatal and leaves structured stdout empty;
invalid descriptive JSON strings remain per-row diagnostics.
Warnings belong to the report's `warnings` array. Verbose diagnostics and
external query stderr remain on stderr. Serialization completes before any
structured stdout write; a write failure returns a nonzero exit status and
may leave bytes already written. Empty scopes succeed with `machines: []`.
Format selection does not change discovery, sorting, assessments, or metadata
validation. YAML mapping order is deterministic; consumers should use field
names rather than depend on mapping order.

Filter recorded paths by exact equality or hosts by exact array membership
with the optional user tool `jq`:

```bash
smolsbx list --all --format json |
  jq --arg path '/home/me/projects/myrepo' \
    '.machines[] | select(.workspace_path == $path)'

smolsbx list --all --format json |
  jq --arg option '--allow-host=packages.example.com' \
    '.machines[] | select((.machine_inputs.options // []) | index($option))'
```

SmolVM retains the same metadata independently of the listing formatter:

```bash
smolvm machine ls --json |
  jq --arg path '/home/me/projects/myrepo' '
    .[] |
    (.labels["SmolSandbox.machine-inputs"]? | fromjson?) as $inputs |
    select($inputs.workspace_path == $path)
  '
```

`list --allow-host` extends the comparison identity; it does not filter inventory.

Listing calls only SmolVM's version and inventory interfaces. It skips
virtualization and mutation capability preflight, takes no lifecycle locks,
and does not create directories, rewrite caches, seed credentials, recover
port journals, or mutate machines. The report describes one snapshot.
SmolVM itself may maintain its own registry while answering inventory queries.

### Remove managed machines

`remove` deletes guest writable state without an interactive confirmation.
By default, removal selects managed workspace machines whose policy revision
is older than the executable's current revision (`7`), across profiles,
bases, and configurations. Package version changes, different definitions,
and different configurations alone do not make a machine stale. Revisions
compare numerically, including leading zeros and values too large for native
integers. Current and newer revisions remain protected unless `--all` is set.

```text
smolsbx remove --dry-run
smolsbx remove
smolsbx remove /path/to/project --all --force
smolsbx remove --global --all --force --dry-run
smolsbx remove --smolvm /path/to/smolvm /path/to/project
```

Workspace scope uses the canonical invocation directory or explicit WORKSPACE,
including symlink resolution. Git roots do not widen the scope; repository
subdirectories and directories without Git metadata are valid workspaces.
Only a valid full workspace path hash establishes association. Machines with
missing or malformed path hashes are counted without assigning a workspace;
workspace removal excludes those machines. Other workspaces and shared login
and builder machines remain preserved in workspace scope.

The three selection options compose independently:

| Scope and revision options | Selected identities |
| --- | --- |
| No options | Associated workspace machines with older policy revisions |
| `--all` | Associated workspace machines of every revision |
| `--global` | Managed workspace and login machines with older policy revisions |
| `--global --all` | Managed workspace, login, and revisionless builder machines |

For each row, omission of `--force` deletes only stopped or created machines
and reports eligible running machines as skipped. Adding `--force` stops
selected running machines, verifies the same incarnation is stopped, and
then deletes them. An unknown selected runtime state refuses the operation.
`--all` never changes ownership, workspace scope, or permission to stop.
Global scope includes only the selected runtime's visible user registry.
Complete managed labels can establish ownership for custom names. Complete
supported legacy names establish global ownership but cannot recover a path.
Incomplete or contradictory in-scope metadata refuses removal even with force.

`--dry-run` composes with every combination and reports planned `delete`,
`stop-and-delete`, and `skip-running` actions. Preview queries inventory and
runtime version without lifecycle locks, application directory creation,
permission changes, port recovery, or cache updates. SmolVM may maintain its
own registry while answering queries. A preview is one snapshot, so later
execution can find a different inventory. Empty selection and bounded skips
exit successfully; invalid arguments exit `2`, and operational failures exit
nonzero.

Removal needs no definition, artifact, generation cache, replacement, or guest
boot. `--smolvm` and `SMOLVM_BIN` select the runtime. `--smolfile`,
`--allow-host`, `--port`, `--replace-stale`, `--check`, `--workspace`,
`--force-all`, and guest arguments are rejected. Mutation preflight checks only
required inventory, deletion, and stop capabilities; virtualization, creation,
packing, and guest execution are not prerequisites.

Execution sorts the plan by full machine name, validates selected creation
timestamps and safe state filenames, then acquires the application mutation
lock and checks fresh inventory before mutations. Each target is revalidated
immediately before stop or deletion. Changed identity, incarnation, reported
ports, or relevant state refuses further processing. Planned running skips
remain skipped; a planned stopped target starting does not authorize a new
stop. Runtime queries and deletion are not an atomic transaction because
external SmolVM clients do not honor application locks.

After deletion succeeds, fresh inventory must confirm the name is absent
before the configured `STATE_ROOT` port manifest and pending journal are
removed. Failure preserves port state when deletion or absence verification
fails. A local cleanup failure after confirmed deletion reports the partial
result. Processing stops on any failure, reports completed and unprocessed
targets, and never claims rollback or restarts stopped machines.

Every cached base artifact, definition, generation and compatibility cache,
host harness home, credential, and unrelated resource remains preserved.
Missing lock directories may be created during execution. Existing startup
recovery handles removed machines; `purge` remains responsible for artifacts.

### Exact-set TCP ports

Repeat `--port` on `start` to publish the same guest and host TCP port numbers:

```text
smolsbx start --port 3000 /path/to/project --port 5173 --port 9229
```

Ports are ASCII decimal integers from 1 through 65535. Duplicates and leading
zeros are normalized; at most 64 distinct ports are accepted. Listeners bind
to host loopback by default, so port 3000 can be reached at
`http://127.0.0.1:3000`. Publishing a port neither starts the guest service nor
changes the service's guest bind address.

Every start requests an exact set. Omitting all `--port` values clears previous
mappings; adding or removing ports preserves machine identity and writable
state. Port manifests and pending journals track the machine incarnation and
requested set. Interrupted updates recover from that journal before start.
A running machine with a different or unknown port set is refused without
stopping it. Stop the active session before requesting another set.

### Reconciliation and replacement

Normal reconciliation derives desired identity from the selected definition,
runtime version, and immutable options, then checks SmolVM inventory. Missing
or stale compatibility caches do not prevent recovery of a verified matching
machine. Malformed inventory fails, and ambiguous ownership never authorizes
replacement. A verified desired machine may be reused while other stale or
ambiguous candidates remain; the application warns about those candidates.
If only stale machines match the workspace, normal startup refuses rather
than creating or deleting machines.

Every stale candidate includes an explanation. Diagnostics show the existing
and required creation-policy revisions, base identities, or explicit machine
names when those differences are established. Legacy-name evidence is marked
as inferred, with ownership metadata unknown. A base-identity difference alone
does not identify whether definition bytes or the runtime version changed.
An executable update can advance the required policy revision while leaving
the selected definition unchanged.

Inspect candidates and then explicitly authorize replacement:

```text
smolsbx repair --check /path/to/project
smolsbx repair --replace-stale /path/to/project
smolsbx repair --replace-stale --force /path/to/project
```

The application displays complete commands with the resolved workspace,
selected definition path, runtime executable, and additional hosts. Use those
commands to retain the effective selection, including a definition chosen
through `BASE_SMOLFILE`. Commands use POSIX shell quoting on Linux/macOS and
PowerShell quoting on Windows. Guest harness arguments and secret values are
excluded from recovery commands.

`repair --check` is read-only and lock-free. Inspection reports whether the
desired machine exists, names eligible stale deletion candidates, explains
replacement consequences, and supplies the applicable replacement command.
A running stale machine requires stopping or explicit `--force`
authorization. Ambiguous ownership requires inspection and resolution;
replacement and `--force` cannot bypass that conflict.

Before mutation, replacement displays its desired machine and stale deletion
candidates. Deletion discards guest-local writable disk state in the deleted
machines. Mounted project files, the selected definition, and persistent
harness home remain. Replacement prepares the current
base, creates the desired machine if needed, and verifies readiness from fresh
inventory before deleting eligible stale machines. `--force` authorizes
stopping running stale machines only after that readiness verification. Only
positively associated workspace machines are eligible; unrelated machines
remain untouched.

A failed preparation or verification preserves stale machines and caches.
A newly registered desired machine is retained for inspection after failure.
If later deletion fails, cleanup stops, leaving the verified desired machine
and unprocessed stale machines available; compatibility caches are not
rewritten after that partial handoff.

Successful replacement prints a complete `smolsbx start` command with the
same effective selection. Repair does not launch the guest harness. Failed
preparation, verification, or partial deletion does not print a successful
handoff command. Updating the executable and replacing machines preserve
user-owned definitions; follow [template adoption](#template-adoption) to
generate a separate file, compare it with the selected definition, and
explicitly select or edit the desired file.

### Session completion and failures

The application stops a workspace machine that the invocation started after
the guest exits or an interceptable termination. A workspace machine already
running before `start` remains running. Login stops its login machine after
the authentication command. Forced termination or a host crash cannot
guarantee cleanup.

The guest's nonzero exit status remains primary when stopping the machine also
fails. A cleanup failure after a successful guest command produces an
operational failure. Failed start attempts still attempt owned-machine stop;
seeding failure warns and continues with existing harness contents.

### Cleanup and purge

Cleanup deletes managed guest disk state. Select the definition and scope
before invoking a cleanup command:

```text
smolsbx clean --workspace /path/to/project
smolsbx clean
smolsbx purge
smolsbx purge --force
smolsbx purge --force-all
```

`clean --workspace` stops and deletes positively owned workspace machines for
the canonical path across generations and configurations. It preserves
builders, login machines, artifacts, generation caches, and other workspaces.
Default `clean` stops and deletes the selected generation's managed machines,
then removes its cached artifact and generation caches. Both clean modes can
stop a selected running machine. Both preserve definition files, harness
homes, and unrelated resources.

Purge policies operate only on eligible stopped managed machines:

| Policy | Selected machines |
| --- | --- |
| `purge` | Superseded generations; refuses all cleanup if a current custom workspace configuration exists. |
| `purge --force` | Superseded generations and current custom workspace configurations, while preserving current defaults. |
| `purge --force-all` | All stopped managed builders, login machines, and workspaces in scope. |

Every purge policy preserves running machines, their artifact generations,
and the current artifact. Purge never stops a running machine. Ambiguous
managed metadata or a relevant inventory change stops cleanup. A missing
current artifact permits only the bounded recovery of a stopped current
builder; other machines and artifacts remain preserved for that recovery.

Machine deletion precedes removal of the machine's port manifest and pending
journal. A failed deletion preserves that port state and stops processing later
machines. Generation clean and purge preserve artifacts when a machine
deletion fails. Definitions and harness state survive every cleanup policy.

## State and overrides

The application uses the native current user's `~/.smolsandbox/` directory:

```text
~/.smolsandbox/
  default.smlbx
  artifacts/
    codex-devtools-<base-id>.smolmachine
  state/
    generation.json
    base-id
    machine-revision
    ports/
      <machine>.json
      <machine>.pending.json
  locks/
    artifacts.lock
    workspace-<workspace-path-sha256>.lock
  codex-home/
  harness-home/
    claude/
    opencode/
    hermes/
```

`generation.json` records versioned generation state; `base-id` and
`machine-revision` are compatibility caches. Port manifests store committed
sets, and pending journals permit recovery of interrupted updates. Unknown
newer state formats fail while preserving the files. Locks coordinate artifact
cleanup and workspace lifecycle work. Codex uses `codex-home/`; the other
profiles have separate directories under `harness-home/`.

The canonical workspace is mounted at `/workspace/myrepo` in the Linux guest.
Only the selected profile's host harness home is mounted at the guest state
path listed in the profile table. No generated application state is written
to the workspace by default.

| Environment variable | Meaning |
| --- | --- |
| `BASE_SMOLFILE` | Explicit definition path when `--smolfile` is absent; relative to the invocation directory. |
| `SMOLVM_BIN` | Runtime executable path when `--smolvm` is absent. |
| `ARTIFACTS_DIR` | Override the artifact directory. |
| `STATE_ROOT` | Override generation caches and port-state directory. |
| `CODEX_HOME_DIR` | Override persistent Codex state for the Codex profile. |
| `BUILDER_MACHINE` | Override the builder machine name. |
| `LOGIN_MACHINE` | Override the login machine name. |
| `CODEX_MACHINE` | Override the workspace machine name; ownership validation still applies. |
| `OPENAI_API_KEY` | Forward a nonempty key to Codex workspace execution by secret reference. |

Nonempty relative directory overrides resolve against the invocation directory.
Native temporary-file creation follows platform conventions, including
`TMPDIR` on Unix. `SMOLVM_TEST_HOME` is available only in `test-adapter` builds;
it is not a production application-home override. There is no production
`CODEX_SANDBOX_HOME` or `SANDBOX_ENSURE_LOGIN` interface.

## Historical shell workflow and state

The shell workflow, Python helpers, definition, shell tests, and fixture were
removed from `src-old/` in commit `28087885c2b84077c62ee92c5560a2cab1b68997`.
The sources remain available in Git history at the preceding revision,
`16318afadc4b37fc5ec7919997ee83de1b19abcf`. Earlier feature specifications and
research preserve historical command names and paths.

Rust starts with fresh application state. It neither imports nor removes
legacy repository-local `artifacts/` or `.smolvm/` contents. Those paths remain
legacy state; automatic migration and automatic deletion are not provided.
The historical executable name `codex-sandbox` has no executable wrapper or
alias. Existing native Rust definitions and state survive the executable
rename. Returning users can map historical shell actions to Rust commands:

| Removed historical shell entry point | Rust command |
| --- | --- |
| `build-sandbox.sh`, `build-login.sh` | `build` |
| `start-codex.sh`, `codex-sandbox.sh` | `start` |
| `start-login.sh` | `login` |
| `repair-sandbox.sh` | `repair` |
| `clean-sandbox.sh` | `clean` |
| `purge-sandbox.sh` | `purge` |

The table maps actions; the former shell names are not Rust compatibility
commands. The metadata marker and managed resource names retain their
historical spelling. New labels use `SmolSandbox.`; compatible readers
continue to recognize old-prefix ownership labels.
[Feature 0008](FEATURES/feature-0008-provisioning-download-integrity.md) tracks
additional provisioning-download integrity independently of migration and
documentation completion.

## GitHub releases

The [Rust application validation workflow](.github/workflows/rust.yml) builds
and tests pushes to `main` and `develop` and proposed merge commits for pull
requests targeting either branch. Pushes to feature branches do not start
the workflow. On pull requests, `Native validation` passes only when all
five native matrix jobs succeed. Pull requests into `main` also run the
read-only check `Release version eligibility`. Pull requests start validation
on `opened`, `reopened`,
`synchronize`, `edited`, and `ready_for_review` events, including draft PRs
and pull requests that leave both version files unchanged. The check parses
the proposed merge commit's `Cargo.toml` and `Cargo.lock` without building
code, running repository scripts, or installing project dependencies.

After a merge reaches `develop`, all five native matrix jobs validate the
committed source. After a merge reaches `main`, an early eligibility check
validates the actual push commit before the native matrix starts. Publication
requires that check and every native job to succeed in the same run. Failed,
cancelled, or skipped validation publishes nothing. Manual validation accepts
only `main` and `develop`; manual runs on other branches or tags skip builds.
Manual runs never publish. Tag pushes start no builds or publication.

### Repository prerequisites

The repository owner configures GitHub rules before enabling publication:

1. Keep a pull-request requirement for exact branches `main` and `develop`.
2. Keep repository write access limited to the owner while the owner is the
   only intended merger. A pull-request requirement does not restrict which
   users can merge.
3. After the check appears, require the exact check `Native validation` for
   `main` and `develop` instead of requiring individual matrix jobs. Select
   GitHub Actions as the expected source. Require an up-to-date candidate
   through strict status checks or an equivalent merge queue. Verify that
   bypass permissions do not permit routine integration while native
   validation is pending, failed, or cancelled.
4. After the first metadata check appears, require the exact check
   `Release version eligibility` in a ruleset targeting only `main`. Select
   GitHub Actions as the expected source. Keep bypass permissions empty.
   Do not require this check in a shared `main`/`develop` ruleset: feature
   pull requests into `develop` do not report release eligibility.
5. Permit the release identity to create tags matching `v*`. Resolve any
   tag-creation restriction before enabling publication. Restrictions on
   updating or deleting existing tags can remain active without a bypass.

The workflow uses the automatically supplied `GITHUB_TOKEN`. Its default
permission is `contents: read`; only the release job receives
`contents: write`. No personal access token is required. Token permissions
do not override rulesets. A ruleset rejection fails publication; the workflow
does not weaken rules, change repository access, or commit version changes.

### Select and publish a version

1. Select an unused `MAJOR.MINOR.PATCH` version through a reviewed software
   change on `develop`, following [AGENTS.md](AGENTS.md). Update
   `[package].version` in `Cargo.toml` and the root `smolsandbox` entry in
   `Cargo.lock` together. Components are nonnegative decimal integers;
   leading zeros are invalid except for the component `0`.
2. Wait for the `develop` push validation. Building on `develop` creates no
   tag and reserves no version.
3. Open a release pull request into `main`. Retain the selected version when
   promoting the validated `develop` commit; the merge itself requires no
   additional version bump.
4. Inspect `Release version eligibility` and its summary for the candidate
   version, selected tag, and any conflicting tag or release URL. The check
   rejects an existing tag or release, including a draft. Resolve merge
   conflicts before expecting the proposed merge metadata check to pass.
5. If `Release version eligibility` and `Native validation` pass and other
   branch rules permit merging, merge the pull request. Wait for main
   eligibility and all five native jobs.
6. Find the resulting `v<version>` tag and normal GitHub Release in
   [repository releases](https://github.com/mnemonic-bit/SmolSandbox/releases).
   The release title is `v<version>` and the release has GitHub-generated
   notes. The tag identifies the validated push SHA, even if `main` advances
   before publication finishes.
7. Wait for the release job to succeed before treating the binary release as
   complete. Verify that the release page lists all five binary ZIP assets.

A successful PR eligibility check records GitHub state at check time; the
check does not reserve the version. Another tag or release can appear later.
Rerun the check to refresh a stale result or recover from a transient API
failure. The workflow repeats eligibility after merging and immediately
before publication. API errors fail eligibility instead of treating an
unverifiable version as unused.

Version `0.13.0` introduced four executable-only binary ZIPs with stable
filenames alongside the generated notes. Version `0.15.0` adds Windows ARM64
as the fifth ZIP. Releases using the Feature 0021 workflow require these five
uploaded assets:

| Operating system and architecture | Release asset name | Sole ZIP entry |
| --- | --- | --- |
| Linux x86-64 | `smolsbx-x86_64-unknown-linux-gnu.zip` | `smolsbx` |
| Linux ARM64 | `smolsbx-aarch64-unknown-linux-gnu.zip` | `smolsbx` |
| macOS ARM64 | `smolsbx-aarch64-apple-darwin.zip` | `smolsbx` |
| Windows x86-64 | `smolsbx-x86_64-pc-windows-msvc.zip` | `smolsbx.exe` |
| Windows ARM64 | `smolsbx-aarch64-pc-windows-msvc.zip` | `smolsbx.exe` |

The README buttons use GitHub's `releases/latest/download/<asset-name>` route.
The Windows ARM64 button requires the first normal release containing the
fifth stable asset name. Until that release is published, the latest release
may contain only the original four ZIPs; use the release-page link to select
an available binary. The other buttons require the stable names introduced
in `0.13.0`. Later releases reuse the same filenames; the tag, title,
and executable version still identify `v<version>`. A version-specific URL uses
`releases/download/v<version>/<asset-name>`.

Earlier releases used `smolsbx-v<version>-<target>.zip`. Preserve those published
names, asset IDs, bytes, and tags. No duplicate versioned aliases are uploaded
for new releases. This transition supersedes Feature 0017's filename rule for
new releases while preserving its historical observations.

Feature 0021 supersedes the four-target counts in Features 0017 and 0019 for
releases using the new workflow. Their previous acceptance evidence remains
historical; the fifth distribution target does not establish Windows ARM64
sandbox support.

Each archive contains one regular file at the archive root. Templates are
embedded in the executable; the ZIPs contain no separate resources, source,
documentation, checksums, debug symbols, directories, or nested artifact ZIPs.
Linux and macOS ZIP entries retain executable permissions. Native jobs package
the default-feature production builds, verify the target architecture, and run
the extracted executables with `--version`. Distributed builds exclude
`test-adapter`.

The publication job downloads packaged artifacts from its own workflow run.
All five executables therefore come from successful native builds of the exact
validated release commit, rather than a moving branch or another run. The
release job validates every local ZIP before release writes and verifies
uploaded bytes before reporting completion. Missing artifacts, packaging
failures, and upload failures fail the job with the affected target named in
the diagnostic. A visible release page alone does not establish that all
binary uploads completed. GitHub's automatically generated source archives
remain separate from uploaded binary assets.

GitHub determines the latest release using its version rules, so an older run
finishing later does not explicitly replace a newer release as latest.

### Recover a release attempt

After a transient validation or API failure, rerun the original workflow for
the original main push commit. Recovery uses that workflow revision and its
original filename scheme and required target set: versioned names for releases
before the stable-name transition, four stable ZIPs before Feature 0021, and
five stable ZIPs for releases using the Feature 0021 workflow. Do not backfill
older releases or recover them with the new five-target requirements.
A manual dispatch performs validation only
and cannot replace that publication attempt. Inspect the failed job output
before rerunning; ruleset rejection requires the owner to resolve the tag
creation policy while preserving branch requirements.

Recovery verifies the selected tag's resolved commit, including annotated
tags. If the tag matches the original commit, recovery creates a missing
release or publishes a matching draft while retaining existing draft notes.
A matching published release recovers missing binary ZIPs while preserving
the release and its notes. A failure after tag creation leaves the tag
available for recovery. Concurrent attempts verify resulting state before
accepting a duplicate.

After successful tag creation, or an HTTP 409/422 creation response,
publication verifies the tag through at most five reads, with a one-second
wait between missing reads. Publication creates the tag only once and
requires a read that resolves to the original push commit before proceeding.
Conflicting commits, malformed tag metadata, and other API failures stop
verification immediately. If the five reads remain missing, publication
preserves the tag and fails before creating a release or uploading assets.
The diagnostic identifies the tag, expected commit, attempt count, and
original-workflow rerun procedure.

Recovery compares existing asset bytes against the expected ZIPs from the
original run. Matching assets retain their IDs and bytes; missing ZIPs are
uploaded. A complete matching release succeeds without duplicate uploads or
metadata edits. Conflicting asset contents or unexpected uploaded assets fail
explicitly without silent replacement or deletion. Inspect the named target
and conflict diagnostic before deciding on a reviewed version change. The
release job reports completion only after every asset required by the original
workflow revision verifies; the Feature 0021 workflow requires all five.

After a successful release creation or draft publication, recovery retains
the returned release ID and verifies that release through direct reads.
Verification makes at most five attempts, with a one-second wait between
attempts. A missing release, a stale draft response, or a temporarily missing
tag consumes an attempt. Every attempt resolves the tag against the original
push commit. Verification performs no additional publication writes. An
exhausted limit fails with the release ID and attempt count so the owner can
rerun the original workflow. Conflicting tags, invalid metadata, authorization
failures, and rate limits fail without being treated as successful publication.

If the tag resolves to another commit, or a release's expected tag cannot be
verified, publication fails without changing existing state. Resolve a
version conflict through another reviewed version change before a new merge
into `main`. Never move or delete a published tag to make a conflicting run
pass. A later merge that retains an already released version cannot create
another release, even when compilation and tests would pass.

### README version badges

The README's Release badge reads the latest published normal release from
`mnemonic-bit/SmolSandbox`; drafts and prereleases are excluded. If no normal
release exists, the badge does not substitute the unreleased main manifest.
Its link to the [latest release](https://github.com/mnemonic-bit/SmolSandbox/releases/latest)
is authoritative. The Pre-release badge reads `[package].version` from
[`develop/Cargo.toml`](https://github.com/mnemonic-bit/SmolSandbox/blob/develop/Cargo.toml)
with a `v` prefix, regardless of which branch's README is viewed. The committed
development version remains visible even when its validation is pending or
failed; the development build-status badge reports that result separately.

Pre-release is a display label. The badge creates no Git tag or GitHub
prerelease and appends no suffix to the package version. Both badges can
display the same version immediately after a release. Badge-service caching
can delay updates; use the linked release or manifest to check the current
version.

## Validation and cutover gates

Run the independent Rust checks from the checkout:

```text
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --features test-adapter --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --features test-adapter --all-targets
cargo build --locked --release --bin smolsbx
cargo run --locked --example check_baseline_independence
```

The tests use fixed expectations and a Rust SmolVM test double.
`check_baseline_independence` copies the source while excluding `src-old/`,
builds and runs both feature configurations, builds a release executable,
and runs the compiled tests with an empty `PATH`. This checks that the Rust
suite needs neither historical shell/Python sources nor host script tools.

`test-adapter` enables native-home injection and a virtualization bypass for
the Rust test double. Distributed executables use the default features;
exclude `test-adapter` from release builds. The
[regression coverage map](FEATURES/feature-0009-coverage.md) identifies the
independent policy tests. [AGENTS.md](AGENTS.md) contains the maintenance rules
for templates, runtime revision, and lifecycle regression checks.

The [native CI matrix](.github/workflows/rust.yml) runs mocked suites and builds
the executable on each release target, including Windows credential-permission
tests. The [Feature 0009 validation record](FEATURES/feature-0009-validation.md)
records the user's confirmation that CI was green; no CI run URL accompanied
that confirmation. Preserve the dated observations separately from new results.
The [Feature 0004 validation record](FEATURES/feature-0004-validation.md) retains
its user-directed `Implemented` marker and historical execution results;
that marker does not establish real guest validation. Physical baseline
removal is now recorded separately in the
[current Feature 0010 audit](FEATURES/feature-0010-validation.md#source-removal-and-documentation-audit-2026-11-04).

Final cutover acceptance requires recorded native mocked execution, real
guest validation for every profile and supported virtualization host, and
physical baseline removal. Source removal has passed. Keep final acceptance
pending until the remaining execution evidence is recorded. The configured CI workflow runs
mocked checks; real guest authentication and terminal checks require separate
native execution.

On compatible native hosts, use a disposable native user account and workspace
for the real guest procedure. For each profile:

1. Generate and retain a complete profile definition with `create-config`.
2. Build the guest and inspect `smolvm machine ls --json` for managed labels.
3. Run authentication and the interactive guest harness.
4. Publish a guest service, change the exact port set, and clear the mappings.
5. Check guest exit status, terminal resize, Ctrl-C, and stop behavior.
6. Replace an eligible stale machine and verify creation precedes deletion.
7. Exercise workspace clean, generation clean, and purge with unrelated state.
8. Copy only the release executable to an unrelated directory and repeat
   startup without host Bash/Python on `PATH`.

Record the source revision, native target, profile, commands or smoke procedure,
and `passed`, `failed`, `not_run`, or `inconclusive` for each result. Include
CI run links when CI supplies the evidence. Real provisioning, interactive
terminal behavior, and authentication require observed results of their own.
