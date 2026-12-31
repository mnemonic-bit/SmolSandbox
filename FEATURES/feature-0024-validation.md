# Feature 0024 validation

## Implementation baseline and status

Date: 2026-12-30.

The implementation changes application version `0.17.4` to `0.18.0` and
retains machine creation policy revision `7`. The existing four embedded
definitions have no byte changes. The implementation working tree is based on
`0f0cd8e9b4ede5925e7f078bcdc854ae09d6840e`. The SHA-256 of
`templates/t3code.smlbx` is
`b9e290ab998d171bd033909ea8721ebf76290eea354587a070e49a25afc72074`.
The aggregate SHA-256 of sorted file paths and bytes under `src/`, `templates/`,
`tests/`, `examples/`, and both Cargo manifests is
`eb0e494861188821ba998dc1313d05bc00514d79a3138d7b15e37f4669b4f891`
(paths and contents separated by NUL bytes).

The implementation environment is Debian 12 on Linux x86-64, Rust `1.100.0`
(`0ef1bc386`) and Cargo `1.100.0` (`3acc79c0c`), both with native host
`x86_64-unknown-linux-gnu`. No SmolVM executable or `/dev/kvm` is available.
No Codex account or API key was used. Feature 0024 requires real guest
acceptance before its status can change to `Implemented`.

## Upstream artifacts

The release manifests were retrieved from the following official sources.
Both T3 Code archives and both GitHub CLI archives were downloaded and checked
against the listed SHA-256 values with `sha256sum -c`. All four checksum checks
passed. The x86-64 archives were extracted into a temporary host directory.
The T3 Code executable reported `t3 v0.1.18`; GitHub CLI reported `gh version
2.83.2 (2025-12-10)`. These commands ran on the implementation host.

| Asset | SHA-256 |
| --- | --- |
| `t3-0.1.18-linux-x64.tar.gz` | `f0e117ca1fd9319a6161db432f99db7f51ef26d59e1efdb5dd3001eab97f75b2` |
| `t3-0.1.18-linux-arm64.tar.gz` | `2ca70437fa3e5ab01db0c9f97a8d4a8e9cd5f774815522816536f1ba6ed09bb5` |
| `gh_2.83.2_linux_amd64.tar.gz` | `ca6e7641214fbd0e21429cec4b64a7ba626fd946d8f9d6d191467545b092015e` |
| `gh_2.83.2_linux_arm64.tar.gz` | `b1a0c0a0fcf18524e36996caddc92a062355ed014defc836203fe20fba75a38e` |

- [T3 Code v0.1.18 manifest](https://github.com/pingdotgg/t3code/releases/download/v0.1.18/SHA256SUMS)
- [GitHub CLI v2.83.2 manifest](https://github.com/cli/cli/releases/download/v2.83.2/gh_2.83.2_checksums.txt)

Host failure probes also passed. `sha256sum -c` returned exit 1 when the
expected digest was replaced with 64 zeroes. `curl -fLS` returned exit 22
for an absent release asset and produced no nonempty archive. These checks
exercise the download and digest utilities used by the template. Failure
handling during real guest provisioning remains pending.

The x86-64 T3 Code archive contained `node_modules/node-pty/prebuilds/linux-x64/pty.node`
and the executable `resource-monitor/linux-x64/t3-resource-monitor`. Archive
listing confirmed the corresponding ARM64 files. Neither inspected Linux
archive contained a compiled `spawn-helper`; each contained its C++ source.
The provisioning command makes any bundled compiled helper executable and
checks the resource monitor and PTY module paths. Native PTY allocation through
T3 Code remains pending.

The official x86-64 `t3 policy check policy.json` exited 0 with fingerprint
`eeafd07cae99` for the template's managed policy. The output showed the
locked Codex executable and explicit `CODEX_HOME`, a single allowed driver,
and disabled Connect, telemetry, preview tunnel and update checks.
The policy's effective application in SmolVM remains pending. The isolated
host smoke below also exercised `t3 policy show` under a nonroot account.

The template relocates Rust, .NET tools, pipx and Playwright's browser cache
to `/opt`, installs a portable MCP executable in `/usr/local/bin`, and
installs the full T3 Code runtime at `/opt/t3`. It adds UID/GID selection,
rootless container storage, file-backed Codex credentials, and nonroot tool
smoke commands. The 43 TOML initialization commands, three guest launch
scripts, and nested tool smoke script passed `bash -n` on the implementation
host. Tool smoke execution inside the guest remains pending.

## Isolated host runtime smoke

The official Linux x86-64 T3 Code archive was launched twice each in two temporary
directories under UID/GID `65534`, with separate Linux network namespaces,
an empty environment apart from required tool and state paths, and no provider
credentials. The following observations passed on the host filesystem.

- `t3 serve --mode web --no-browser --host 0.0.0.0 --port PORT --base-dir STATE`
  served `/.well-known/t3/environment` with the expected version, Linux
  platform and persisted environment ID on both launches.
- `t3 project add WORKSPACE --base-dir STATE` registered the temporary Git
  checkout. `t3 project rename WORKSPACE 'Preserved title' --base-dir STATE`
  changed its title. A read-only query of `projection_projects` returned one
  active project with the same title before and after restart.
- `t3 auth pairing create --base-dir STATE --base-url http://127.0.0.1:PORT
  --ttl 5m --json` returned a nonempty credential and a `pairUrl` with the
  selected loopback origin on both launches. The test recorded no credentials.
- The server exited with code 0 after SIGTERM on each of the four launches.

The first pair of launches used the upstream CLI directly. The host refused
a private `/etc` overlay mount. The second pair used a private mount namespace
with a bound temporary system configuration containing the template policy.
`t3 policy show` reported SmolSandbox and the allowed provider driver under UID
65534. Both sets of launches passed. The host smoke used a local filesystem.
SmolVM forwarding, the provisioning script, host-mounted SQLite behavior,
real browser pairing and Codex session operation remain pending.

The host also installed `@openai/codex@0.171.0` into a temporary npm prefix.
`codex --version` reported `codex-cli 0.171.0`, and `codex app-server --help`
exited 0. An unauthenticated JSON-RPC `initialize` request to `codex app-server`
returned a successful result in a separate network namespace with a temporary
`CODEX_HOME`. This checks the pinned CLI independently. The T3 Code provider
integration and both forms of Codex authentication remain pending.

## Independent Rust checks

The table records results for the implementation working tree.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | passed (exit 0) |
| `cargo clippy --locked --all-targets -- -D warnings` | passed (exit 0) |
| `cargo clippy --locked --features test-adapter --all-targets -- -D warnings` | passed (exit 0) |
| `cargo test --locked --all-targets` | passed (exit 0; 170 tests) |
| `cargo test --locked --features test-adapter --all-targets` | passed (exit 0; 256 tests) |
| `cargo build --locked --release --bin smolsbx` | passed (exit 0) |
| `cargo run --locked --example check_baseline_independence` | passed (exit 0; 11 compiled executables per configuration with empty `PATH`) |

The release executable reported `smolsbx 0.18.0`. In a temporary application
home with an empty `PATH` and a nonexistent `SMOLVM_BIN`, `create-config
--harness t3code` and `update-config` exited 0. The created definition matched
the embedded template bytes. `login` and `start` without the required port
exited 1 before SmolVM discovery.

## Acceptance criteria

| ID | Result | Observed evidence and remaining verification |
| --- | --- | --- |
| AC-01 | inconclusive | Offline help, creation, current-template adoption and reset coverage on Linux x86-64. Repeat on the other distributed native targets. |
| AC-02 | inconclusive | Official archive hashes, host executable versions, layout, policy syntax and standalone Codex initialization passed. Provision both real guest architectures and execute the checksum failure paths and nonroot tool smoke commands. |
| AC-03 | passed | Linux test-adapter build creates a workspace without a login machine; `login` fails before runtime invocation. T3 Code build guidance includes the required port. |
| AC-04 | inconclusive | Test-adapter default and alternate ports, missing mapping, exact published ports, non-loopback override rejection and immutable metadata comparisons. Exercise guest and host collision behavior on the real runtime. |
| AC-05 | inconclusive | Isolated host upstream readiness, project registration, persisted project title, native pairing URL structure and restart passed. Run the guest startup helper, stalled-request, premature exit, registration and grant-failure tests with SmolVM and pair a real browser. |
| AC-06 | inconclusive | Test-adapter runtime key reference appears without its value. Validate Codex compatibility, device-code and API-key sign-in, session resume, browser PTY, effective identity and native tool execution. |
| AC-07 | inconclusive | The creation metadata test independently computes the canonical workspace path digest and expected T3 state mount; listing recognizes current metadata. Verify guest write permissions, actual host ownership preservation, symlink-safe initialization, independent credential/thread data and persistence. |
| AC-08 | inconclusive | Focused test-adapter tests reject simultaneous starts with an override, running previous machines, an incomplete running override and a stopped desired machine with missing creation metadata. Run launcher crash, actual cross-VM exclusion and SQLite WAL recovery tests. |
| AC-09 | inconclusive | Test-adapter foreground execution and stop verification under lifecycle locks, plus four isolated host T3 server SIGTERM exits with code 0. Exercise real server/helper/provider/PTY shutdown, interruption, failure and replacement behavior. |
| AC-10 | inconclusive | Official host `t3 policy check` and nonroot `t3 policy show` passed, and the test adapter rejects a non-loopback publish override. Verify effective guest policy, browser authentication, provider detection, network traffic and an unlisted host. |
| AC-11 | passed | Final native Linux Rust test suites passed, including listing, identity, port, removal, purge, adoption and lifecycle. T3 Code metadata matched across JSON and YAML. Existing four template bytes match the source revision. |
| AC-12 | passed | README, operating reference, context and matching Cargo versions updated. All seven independent Rust checks passed on native Linux x86-64. |
| AC-13 | not_run | Real T3 Code end-to-end execution remains pending on Linux x86-64, Linux ARM64, macOS ARM64 and Windows x86-64. Windows ARM64 remains offline-only. |

## Native and real guest follow-up

Run Feature 0024's real-guest acceptance matrix on compatible virtualization
hosts. Record SmolVM version, host and guest architecture, guest kernel and
page size where relevant, all pinned executable versions, mount UID/GID and
writability, rootless Podman and browser tool results, browser and PTY
operation, Codex provider operation, effective policy, egress, SQLite WAL
persistence and server shutdown. Record the observed provider authentication
precedence without recording credential values or one-time pairing URLs.

## Bug 0012 follow-up: 2026-12-31

The `0.18.1` working tree corrects the expected T3 Code host mount path
in `tests/identity_metadata.rs`. The focused test and all three
`identity_metadata` tests passed on Linux x86-64.

| ID | Result | Follow-up evidence |
| --- | --- | --- |
| AC-07 | inconclusive | The fixture uses separate native path joins and computes the workspace digest independently. The Linux adapter test and Windows path spelling replay passed. Real guest ownership, write permissions, credential isolation and persistence remain pending. |
| AC-11 | passed | The Linux x86-64 adapter test preserved exact create arguments, metadata, machine names and JSON/YAML listing comparisons across all five profiles. Native Windows x86-64 and ARM64 adapter jobs remain pending. |

See the [Bug 0012 validation record](feature-0010-validation.md#bug-0012-validation-2026-12-31).
