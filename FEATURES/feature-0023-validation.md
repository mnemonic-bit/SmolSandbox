# Feature 0023 validation

Validation ran on 2026-11-26 against working tree `1f0f42d114007c96785346f3d6cbb2947ebdffb8`
based on `bee79975aacd9bf31cf3dcb7875449d5fde2fc06`. The tree identifies the
implementation, fixtures, and operating guidance before the completion records.
The application version is `0.17.0`.

The native host was Debian 12 on `x86_64-unknown-linux-gnu` with Linux
`6.18.60`, rustc `1.100.0 (0ef1bc386 2026-11-09)`, and Cargo
`1.100.0 (3acc79c0c 2026-11-05)`. Lifecycle checks used the Rust SmolVM
test double. Offline and terminal checks launched the application directly.

## Acceptance

| Criterion | Result | Evidence |
| --- | --- | --- |
| AC-01 | passed | Exact embedded templates were current for all four harnesses. The history tests checked old LF and CRLF fixtures, current precedence, unlisted single-line ending and comment edits, and digest uniqueness. Complete byte checks of 23 published binary ZIPs produced 12 distinct digests. The Linux release executable adopted the verified CRLF variant for every harness and reported each LF replacement as current on repeat. [Release evidence and gaps](feature-0023-template-history.md). |
| AC-02 | passed | Adapter tests ran `build` and `start` against historical, current, customized, and invalid files. Historical files produced one warning per command. Independent hashes and runtime arguments identified the original definition and base. A POSIX shell executed the suggested command for filenames with spaces, an apostrophe, and a non-UTF-8 byte. |
| AC-03 | passed | Both commands exercised default and named repository and home lookup, workspace arguments, invocation-relative paths, and `BASE_SMOLFILE` precedence. Missing paths and non-file selections failed. A separate check ran both commands as UID 65534 against a mode-000 repository definition and confirmed permission errors with a writable home candidate left intact. |
| AC-04 | passed | The historical definition was replaced with the embedded Codex template. Current and unknown decisions preserved file bytes, modification time, and directory entries. The commands ran with an empty `PATH` and a missing SmolVM executable. |
| AC-05 | passed | CLI tests checked explicit harness parsing and piped affirmative refusal. Unix pseudoterminal tests checked `y`, `yes`, Enter, a negative reply, and EOF. They also checked the displayed path, harness switch, and reset of a file with unusable metadata. |
| AC-06 | passed | A confirmed reset preserved the exact original bytes in a unique sibling backup. Tests covered backup-name collision, changed bytes, competing adoption, stale file handles, symbolic link retargeting, and atomic replacement failure after backup publication. |
| AC-07 | passed | Both adoption commands ran with an empty `PATH`. Adapter tests confirmed that adoption preserved machine inventory, runtime call log, and base cache. A subsequent `start` selected the new base. A stale policy revision for the selected configuration required explicit repair. `create-config` refused an existing destination. |
| AC-08 | passed | CLI help tests covered both commands. The [operating reference](../RUST-APPLICATION.md#template-adoption) covers selection, warnings, refusals, reset recovery, and lifecycle effects. The matching Cargo package entries both report `0.17.0`. |
| AC-09 | passed | All seven independent Rust checks exited 0 on the tested tree. The results below include both feature configurations and the isolated source run. |

The release history records LF for the verified Linux and macOS binaries and
CRLF for the verified Windows binaries. The `v0.11.0` source release and the
`v0.16.1` and `v0.16.2` tags have gaps in binary release evidence. The
history records the checked sources and the scope of each gap.

Replacement holds an open-file lock through the ordinary publication path.
Windows sharing or access failures can trigger a retry after releasing that
handle and rechecking the live path, bytes, metadata, and native file ID. A
filesystem change by another writer after the final recheck can race with
atomic publication.

## Independent Rust checks

| Command | Result | Evidence |
| --- | --- | --- |
| `cargo fmt --all -- --check` | passed | Exit 0 |
| `cargo clippy --locked --all-targets -- -D warnings` | passed | Exit 0 |
| `cargo clippy --locked --features test-adapter --all-targets -- -D warnings` | passed | Exit 0 |
| `cargo test --locked --all-targets` | passed | Exit 0 with 166 tests, including six configuration adoption integration tests |
| `cargo test --locked --features test-adapter --all-targets` | passed | Exit 0 with 250 tests, including nine configuration adoption integration tests |
| `cargo build --locked --release --bin smolsbx` | passed | Exit 0. The executable reports `smolsbx 0.17.0`. |
| `cargo run --locked --example check_baseline_independence` | passed | Exit 0. The isolated source copy passed all checks and ran 11 compiled test executables per feature configuration with an empty `PATH`. |

`cargo check --locked --all-targets --features test-adapter --target
x86_64-pc-windows-msvc` and `cargo clippy --locked --target
x86_64-pc-windows-msvc --features test-adapter --all-targets -- -D warnings`
both exited 0 from the Linux host.

## Native and real guest checks

Native Linux ARM64, macOS ARM64, and Windows x86-64 and ARM64 execution
were not run. Native PowerShell invocation and interactive Windows reset
remain pending. Real SmolVM guest provisioning and stale-machine recovery
were not run because SmolVM and `/dev/kvm` were unavailable on the test host.

## CI follow-up for 0.17.1

The `develop` workflow for merge commit
`d1607e019080d237220f49cf2c5e09dd47ed4180` passed on both Linux runners.
The macOS job failed in the default configuration adoption test at the
backup-path assertion. Both Windows jobs failed in the test-adapter step.
GitHub returned HTTP 403 for the Windows job logs, so the causes of those
failures remain undetermined. [Workflow run](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/46255716628).

The terminal test previously waited for the reset process to exit before
draining its remaining output. Process exit closed the last slave
descriptor, and macOS can discard unread terminal output at close. The
fixture now keeps a slave descriptor open until it drains the master.
The test still checks the reported path and the exact backup bytes.
[Darwin terminal close implementation](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/kern/tty.c#L347-L402).

On Linux x86-64, a temporary read interceptor simulated loss of unread
output at pseudoterminal hangup. The original focused test reproduced the
reported backup-path assertion and exited 101. The corrected test passed
20 consecutive runs with the interceptor. The interceptor was used only
for local validation.

The correction was tested on the Debian 12 Linux x86-64 host with Rust
and Cargo `1.100.0` against working tree
`55de3eea1b01d91670eef9f00ce578a47140bdbe`, based on
`9b89ed621baf70956eeb90da8e1d27eaa53dc00a`. Both Cargo package entries
are `0.17.1`. The baseline commit and the failed `develop` merge have the
same Git tree.

| Command | Result | Evidence |
| --- | --- | --- |
| `cargo fmt --all -- --check` | passed | Exit 0 |
| `cargo clippy --locked --all-targets -- -D warnings` | passed | Exit 0 |
| `cargo clippy --locked --features test-adapter --all-targets -- -D warnings` | passed | Exit 0 |
| `cargo test --locked --all-targets` | passed | Exit 0 |
| `cargo test --locked --features test-adapter --all-targets` | passed | Exit 0 |
| `cargo build --locked --release --bin smolsbx` | passed | Exit 0. The executable reports `smolsbx 0.17.1`. |
| `cargo run --locked --example check_baseline_independence` | passed | Exit 0. Eleven compiled test executables per feature configuration ran with an empty `PATH`. |
| `cargo check --locked --features test-adapter --all-targets --target x86_64-pc-windows-msvc` | passed | Exit 0 from Linux |

The corrected test awaits a native macOS rerun. Native Windows results
and real SmolVM guest results for `0.17.1` remain pending.

## Windows selection assertion follow-up for 0.17.2

The supplied Windows test-adapter log shows
`update_uses_start_selection_precedence` failing at its stdout assertion
after the command exited successfully. The test compared path strings.
The repository default joins `.smolsandbox/default.smlbx` in one call
while the fixture joins the directory and filename separately. Windows can
print the selected path with a mix of forward slashes and backslashes.
[Rust Windows path separators](https://github.com/rust-lang/rust/blob/1.100.0/library/std/src/sys/path/windows.rs#L11).

The shared update and reset selection test now extracts the displayed
path and compares it as a Rust `Path`. It still checks the bytes of every
candidate definition. The test covers both spellings of an invocation
relative `BASE_SMOLFILE` and builds the expected explicit path from native
components.

On Linux x86-64, adding `./` to the invocation-relative selection
reproduced the false failure with the original assertion. The focused
test exited 101 before the correction and 0 after it.

Validation ran on Debian 12 Linux x86-64 with Rust and Cargo `1.100.0`
against working tree `af1e3f1b996cbe1b2752a91d76e10707e30be91b`, based on
`51f8eea4c01866f8a277855bca901f757657d228`. Both Cargo package entries
are `0.17.2`.

| Command | Result | Evidence |
| --- | --- | --- |
| `cargo fmt --all -- --check` | passed | Exit 0 |
| `cargo clippy --locked --all-targets -- -D warnings` | passed | Exit 0 |
| `cargo clippy --locked --features test-adapter --all-targets -- -D warnings` | passed | Exit 0 |
| `cargo test --locked --all-targets` | passed | Exit 0 |
| `cargo test --locked --features test-adapter --all-targets` | passed | Exit 0 |
| `cargo build --locked --release --bin smolsbx` | passed | Exit 0. The executable reports `smolsbx 0.17.2`. |
| `cargo run --locked --example check_baseline_independence` | passed | Exit 0. Eleven compiled test executables per feature configuration ran with an empty `PATH`. |
| `cargo check --locked --features test-adapter --all-targets --target x86_64-pc-windows-msvc` | passed | Exit 0 from Linux |

Native Windows and macOS verification and real SmolVM guest checks for
`0.17.2` remain pending.
