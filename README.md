# smolsandbox

[![Release](https://img.shields.io/github/v/release/mnemonic-bit/SmolSandbox?label=Release)](https://github.com/mnemonic-bit/SmolSandbox/releases/latest)
[![Pre-release](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fmnemonic-bit%2FSmolSandbox%2Fdevelop%2FCargo.toml&query=%24.package.version&label=Pre-release&prefix=v&color=blue)](https://github.com/mnemonic-bit/SmolSandbox/blob/develop/Cargo.toml)
[![Build and tests (develop)](https://github.com/mnemonic-bit/SmolSandbox/actions/workflows/rust.yml/badge.svg?branch=develop&event=push)](https://github.com/mnemonic-bit/SmolSandbox/actions/workflows/rust.yml?query=branch%3Adevelop+event%3Apush)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

[![Download smolsbx for Linux x86-64 (ZIP)](assets/badges/download-linux-x86-64.svg)](https://github.com/mnemonic-bit/SmolSandbox/releases/latest/download/smolsbx-x86_64-unknown-linux-gnu.zip)
[![Download smolsbx for Linux ARM64 (ZIP)](assets/badges/download-linux-arm64.svg)](https://github.com/mnemonic-bit/SmolSandbox/releases/latest/download/smolsbx-aarch64-unknown-linux-gnu.zip)
[![Download smolsbx for macOS Apple Silicon (ARM64, ZIP)](assets/badges/download-macos-arm64.svg)](https://github.com/mnemonic-bit/SmolSandbox/releases/latest/download/smolsbx-aarch64-apple-darwin.zip)
[![Download smolsbx for Windows x86-64 (ZIP)](assets/badges/download-windows-x86-64.svg)](https://github.com/mnemonic-bit/SmolSandbox/releases/latest/download/smolsbx-x86_64-pc-windows-msvc.zip)
[![Download smolsbx for Windows ARM64 (ZIP)](assets/badges/download-windows-arm64.svg)](https://github.com/mnemonic-bit/SmolSandbox/releases/latest/download/smolsbx-aarch64-pc-windows-msvc.zip)

Run Claude, Codex, OpenCode, Hermes Agent, or T3 Code in a persistent SmolVM sandbox
with `smolsbx`.
The Rust executable embeds the five configuration templates. Workspace files
are mounted into the guest, while each harness keeps its own persistent state.

The Windows ARM64 executable supports help, version, and configuration
generation without SmolVM. Windows ARM64 sandbox creation and guest execution
remain unsupported; virtualization preflight rejects that host before lifecycle
mutation.

## Prerequisites

1. **`smolsbx`.** Download the ZIP for your operating system and CPU architecture
   from the [SmolSandbox releases page](https://github.com/mnemonic-bit/SmolSandbox/releases/latest).
   Extract `smolsbx` (`smolsbx.exe` on Windows) to a directory on `PATH`.
   For T3 Code, run `smolsbx create-config --help` and check that `t3code` is
   listed. If it is missing, [build from this checkout](#build-or-copy-the-executable)
   with a Rust toolchain from [rustup](https://rustup.rs/).
2. **SmolVM.** Install SmolVM separately and make `smolvm` (`smolvm.exe` on
   Windows) available on `PATH`. Follow the
   [SmolVM installation instructions](https://github.com/smol-machines/smolvm#install).
3. **Hardware virtualization.** On Linux (x86-64 or ARM64), enable KVM and
   make sure your user can read and write `/dev/kvm`. On Apple Silicon macOS,
   use the built-in Hypervisor.framework. On Windows x86-64, enable the
   Windows Hypervisor Platform optional feature. See the
   [host requirements](RUST-APPLICATION.md#executable-and-host-requirements).

Run `smolsbx --version` and `smolvm --version` to confirm both commands are
available before building a sandbox.

## First use

Generate a default definition, build its guest, authenticate, and launch the
selected harness in a project:

```text
smolsbx create-config --harness codex
smolsbx build /path/to/project
smolsbx login
smolsbx start /path/to/project
```

Choose `claude`, `codex`, `opencode`, `hermes`, or `t3code` with `--harness`. Generation
is offline and writes `~/.smolsandbox/default.smlbx` atomically. An existing
file is never overwritten. Inspect the generated definition before building.
The selected template installs the harness and development tools in the guest.

To keep another profile in a named file, use `--smolfile` for creation and
selection:

```text
smolsbx create-config --harness claude --smolfile claude.smlbx
smolsbx build --smolfile ./claude.smlbx /path/to/project
smolsbx login --smolfile ./claude.smlbx
smolsbx start --smolfile ./claude.smlbx /path/to/project
```

For `create-config`, a relative destination is relative to the current
directory. For lifecycle commands, `./claude.smlbx` is an explicit path;
a bare `claude.smlbx` searches the workspace repository's `.smolsandbox/`
directory, then `~/.smolsandbox/`. See the authoritative
[configuration rules](RUST-APPLICATION.md#configuration-and-profiles) for
precedence, whole-file selection, and explicit template adoption.

## T3 Code browser workflow

Create `t3code.smlbx` alongside your user-level `default.smlbx`. Replace
`/path/to/project` with your project directory.

```bash
smolsbx create-config --harness t3code --smolfile "$HOME/.smolsandbox/t3code.smlbx"
smolsbx build --smolfile "$HOME/.smolsandbox/t3code.smlbx" /path/to/project
smolsbx start --smolfile "$HOME/.smolsandbox/t3code.smlbx" --port 3773 /path/to/project
```

If `t3code.smlbx` already exists at that path, start with `build`.
Passing just `--smolfile t3code.smlbx` to `create-config` writes to the
current directory. Omitting `--smolfile` targets `~/.smolsandbox/default.smlbx`.

Open the pairing URL printed by the foreground invocation in your host
browser. Pair the browser, select the registered project, configure Codex,
and create a local workspace thread. Use the browser terminal for guest shell
commands. Keep the invocation running while using the browser. Closing the
browser leaves the server running. Ctrl-C ends the invocation. Restart to
obtain a fresh five-minute pairing link.

A second workspace can use `--t3-port 3774 --port 3774`. Each workspace has
its own T3 Code, Codex, GitHub CLI and Git state. T3 Code uses browser-based
Codex authentication. The profile has no `smolsbx login` workflow.
See the [T3 Code operating reference](RUST-APPLICATION.md#t3-code-workspaces)
for recovery, provider scope, and pending guest validation.

## Launch options and help

Select a separately installed runtime with `--smolvm`:

```text
smolsbx build --smolvm /path/to/smolvm /path/to/project
```

Repeat `--allow-host` to extend the selected definition's network policy.
Repeat `--port` to publish guest TCP services on the same host loopback ports:

```text
smolsbx start --allow-host packages.example.com --allow-host downloads.example.com --port 3000 --port 5173 /path/to/project
```

Each start requests an exact port set. Omitting every `--port` clears previous
mappings. Port changes preserve machine identity; host additions affect
immutable workspace identity. The guest service must listen on the requested
port. See [lifecycle commands](RUST-APPLICATION.md#lifecycle-commands) for
limits, running-machine refusal, replacement, and exit-status behavior.

Application help is available without configuration or SmolVM. Arguments
after `--` are passed to the guest harness:

```text
smolsbx --help
smolsbx start --help
smolsbx --version
smolsbx start /path/to/project -- --help
```

Routine SmolVM management and provisioning output is suppressed by default.
Application results, warnings, and errors remain visible. Add `--verbose`
before the command or among its application arguments to stream runtime
stdout and stderr live to application stderr:

```text
smolsbx build /path/to/project
smolsbx --verbose build /path/to/project
smolsbx start /path/to/project --verbose
smolsbx list --all --format json --verbose
```

Interactive shell, harness, and login sessions always inherit terminal input
and output, including prompts and authentication instructions. Preparations
and cleanup follow the management output policy. Query stdout remains
internal, so structured `list` output keeps its single YAML document or JSON
object on stdout in both modes. Failures include application diagnostics even
without `--verbose`.
`start --verbose` configures smolsandbox output; `start -- --verbose` passes
`--verbose` unchanged to the guest harness. Repeating the application flag
has the same effect as specifying it once.

## Inspect and clean up

List machines associated with the current directory, or inspect every managed
machine including shared builders and login machines:

```text
smolsbx list
smolsbx list /path/to/project
smolsbx list --all
smolsbx list --all --format yaml
smolsbx list --all --format=json
smolsbx list --all --json
```

With no output selector, `list` prints human-readable text with blank lines
between the reference, warnings, summary, and machine entries. Use
`--format yaml` or `--format json` for one structured report; both formats
retain the same schema and values. `--json` remains a supported alias for
`--format json`. Do not combine `--json` with `--format` or repeat `--format`.
Only the lowercase values `yaml` and `json` are accepted. Place the option
before or after the workspace; both `--format VALUE` and `--format=VALUE`
are supported.

Listing compares each machine's identity with the current invocation and
shows runtime state separately. Repeat the selected definition and any
`--allow-host` additions used by `start` to compare that configuration.
Legacy workspace names cannot establish a path association; use `--all` to
see those rows. Listing takes no lifecycle locks and writes no application
state. Assessments do not authorize deletion or guarantee a successful start.

New machines retain readable workspace paths, harness profiles, definition
fingerprints, runtime versions, and creation options in structured SmolVM
labels. Human output shows the full inputs; YAML and JSON expose decoded objects for
path and host filtering. Shared machines display `shared`. Older machines
can display the reference path when its association hash matches; other
missing paths remain `unknown`. Recorded inputs describe creation requests,
not current guest state. See the [inventory guide](RUST-APPLICATION.md#list-machines-and-compare-selection)
for label schemas, compatibility behavior, and JSON filtering examples.

Remove older-policy workspace machines for the canonical current directory:

```text
smolsbx remove --dry-run
smolsbx remove
smolsbx remove /path/to/project --all --force
smolsbx remove --global --all --force --dry-run
```

`remove` deletes guest writable state without a confirmation prompt. Stale
means a policy revision older than the executable's current revision; a
different base or configuration alone is not stale. `--all` includes current
and newer revisions, `--force` permits stopping selected running machines,
and `--global` includes all managed workspaces and shared machines visible
to the selected runtime. These options are independent. Builders have no
revision and require `--global --all`. Without `--force`, eligible running
machines are skipped. A repository subdirectory is its own workspace;
unassociated legacy workspaces require global scope.

`--dry-run` previews the selection without application writes or locks.
Removal needs no definition, base artifact, or generation cache. Artifacts,
definitions, generation caches, host credentials, and persistent harness state
survive removal. See the [removal rules](RUST-APPLICATION.md#remove-managed-machines)
for validation, concurrency, and partial-failure behavior.

After an executable update, a workspace can require a newer creation-policy
revision even when its definition has not changed. Stale candidate diagnostics
show existing and required revisions or base identities when inventory supplies
that evidence. Inspect stale machines before authorizing replacement:

```text
smolsbx repair --check /path/to/project
smolsbx repair --replace-stale /path/to/project
```

Use the complete inspection and replacement commands displayed by the
application: they retain the resolved workspace, selected definition, runtime,
and additional `--allow-host` options. Displayed commands use POSIX shell
quoting on Linux/macOS and PowerShell quoting on Windows.

Inspection names the desired machine and eligible stale machines, explains
replacement consequences, and supplies the next command. Ambiguous ownership
requires inspection and resolution; `--force` cannot bypass ambiguity.
Replacement verifies the desired machine before deleting eligible stale
machines. Add `--force` only when authorizing a running stale machine to be
stopped after that verification. Deletion discards each stale machine's
guest-local writable disk state. Mounted project files, the selected
definition, and the persistent harness home remain. Successful repair displays
a complete `smolsbx start` command to launch the harness separately.

Updating the executable preserves existing definitions. Replacement uses the
selected definition. To adopt a newer embedded template, generate the selected
profile into a new file, compare that file with the displayed selected
definition, and explicitly select or edit the desired file. Generation refuses
to overwrite an existing destination. Follow
[template adoption](RUST-APPLICATION.md#template-adoption) for commands;
machine replacement does not adopt a newer template.

The cleanup commands delete managed machines and can discard their guest disk
state. `clean --workspace` targets one workspace across generations; `clean`
targets the selected generation. `purge` removes eligible superseded resources
and refuses when a current custom configuration exists. Purge force policies
expand eligibility while preserving running machines and protected artifacts.
Definitions and persistent harness state survive these commands. Review the
[cleanup and purge rules](RUST-APPLICATION.md#cleanup-and-purge) before use.

```text
smolsbx clean --workspace /path/to/project
smolsbx clean
smolsbx purge
smolsbx purge --force
smolsbx purge --force-all
```

## Build or copy the executable

Building from this checkout requires a Rust toolchain:

```text
cargo build --locked --release --bin smolsbx
```

Copy `target/release/smolsbx` to a directory on `PATH`. On Windows, copy
`target/release/smolsbx.exe`. A copied executable needs no checkout,
adjacent templates, host Bash/Python, host harness installation, or Rust
toolchain. Guest provisioning still uses the commands in the selected template.

Alternatively, install the command from this checkout:

```text
cargo install --locked --path . --bin smolsbx
```

If you previously used the `smolsandbox` command, update scripts and shell
aliases to invoke `smolsbx`. Existing `.smolsandbox` definitions, credentials,
and machines remain available. See [command migration](RUST-APPLICATION.md#command-migration)
for the retained state paths and installation behavior.

Install [SmolVM](https://github.com/smol-machines/smolvm#install) separately.
The application does not install or bundle SmolVM. CLI downloads cover Linux
x86-64 and ARM64, macOS ARM64, and Windows x86-64 and ARM64. Sandbox hosts require
Linux x86-64 or ARM64 with KVM, macOS ARM64 with Hypervisor.framework, or Windows
x86-64 with Windows Hypervisor Platform. Windows ARM64 has no supported sandbox
runtime.
See [host requirements and validation scope](RUST-APPLICATION.md#executable-and-host-requirements)
for native prerequisites and the distinction between mocked and real guest
validation.

## Operating reference and project status

[Operation and validation](RUST-APPLICATION.md) is the authoritative reference
for profiles, environment overrides, application state, lifecycle safeguards,
and contributor checks. Repository maintenance instructions are in
[AGENTS.md](AGENTS.md).

The former shell/Python sources and fixtures were removed in commit
`28087885c2b84077c62ee92c5560a2cab1b68997`; they remain available in Git history.
Rust uses `~/.smolsandbox/` and neither imports nor removes the legacy
repository-local `artifacts/` or `.smolvm/` state.

Features 0004 and 0009 retain their recorded `Implemented` status following
the user's CI confirmation. Feature 0010 is marked `Implemented` at the user's
request on 2026-11-13. Its
[completion decision](FEATURES/feature-0010-validation.md#completion-decision-2026-11-13)
preserves previous validation results and pending native and real guest checks.
