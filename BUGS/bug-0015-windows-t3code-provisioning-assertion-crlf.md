# Bug 0015: T3 Code provisioning regression assertions reject CRLF

## Status and impact

Local correction implemented in `0.18.4`; native CI acceptance is pending.
Reported on 2027-01-01 after the Bug 0014 fix reached `develop` in
`smolsbx 0.18.3`. The standard Rust library tests fail on Windows before
adapter tests, release compilation, baseline-independence validation, and
packaging can run. Promotion to `main` is blocked by native validation.

The defect is in the regression assertions added for Bug 0014. The reported
failure concerns test interpretation of the T3 Code template. The failure
provides no guest execution evidence about the `passt` installation or the
Podman networking correction. Those guest acceptance checks remain pending.

## Reported failure and CI evidence

The user supplied the following output.

```text
---- config::tests::t3code_template_has_pinned_runtime_and_managed_policy stdout ----

thread 'config::tests::t3code_template_has_pinned_runtime_and_managed_policy' (4820) panicked at src\config.rs:565:9:
assertion failed: nonroot_smoke.contains("  command -v pasta\n  pasta --version\n")
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

failures:
    config::tests::t3code_template_has_pinned_runtime_and_managed_policy

test result: FAILED. 88 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.38s

error: test failed, to rerun pass `--lib`
Error: Process completed with exit code 1.
```

The [implementation commit](https://github.com/mnemonic-bit/SmolSandbox/commit/5a53c6174b82d742d8eefc8aadbe571d6d8fb784)
introduced both failing comparisons. [PR 48](https://github.com/mnemonic-bit/SmolSandbox/pull/48)
merged the fix into `develop` at `5a109cb9d7c5f9285d25a8eee48d1c9ab6fb856a`.
The [promotion PR 49](https://github.com/mnemonic-bit/SmolSandbox/pull/49)
has head SHA `5a109cb9d7c5f9285d25a8eee48d1c9ab6fb856a` and the GitHub API
reported proposed merge SHA `7c302c80c1bfbc2d788b7fa92f975844a9588ae8`.
The three commits have identical Git tree SHA
`b8486a9a5faa106de338e96bdce870cc80d25dd9`, so the local reproduction uses
identical tracked source.

The [Actions run 53165635992](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165635992)
reported the following results for PR 49 at the time of investigation.
The workflow checks out `github.sha`. Its job API identifies the PR head SHA
above. Anonymous access to the full job logs returned HTTP 403, so the exact
checkout SHA, checkout line endings, and attribution of the supplied excerpt
to an individual job remain unconfirmed. Both Windows jobs reported failure
in the standard `cargo test --locked --all-targets --target ...` step.

| Target | Result | Evidence |
| --- | --- | --- |
| `x86_64-pc-windows-msvc` | `failed` | [Windows x86-64 job](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165635992/job/164635958010) |
| `aarch64-pc-windows-msvc` | `failed` | [Windows ARM64 job](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165635992/job/164635958038) |
| `x86_64-unknown-linux-gnu` | `passed` | [Linux x86-64 job](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165635992/job/164635957998) |
| `aarch64-unknown-linux-gnu` | `passed` | [Linux ARM64 job](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165635992/job/164635957988) |
| `aarch64-apple-darwin` | `inconclusive` | [macOS ARM64 job](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165635992/job/164635957962) was still running when inspected. |
| Both Windows targets, `test-adapter` | `not_run` | The preceding standard test step failed in both jobs. |

## Root cause

1. [`Profile::template`](../src/config.rs#L135) embeds the complete file
   `templates/t3code.smlbx` with `include_str!`. The file bytes can contain
   LF (`\n`) or CRLF (`\r\n`) line endings. There is no repository attribute
   forcing LF for this file. The actual v0.18.2 Linux and macOS release
   executables embedded LF template bytes, and both Windows release
   executables embedded CRLF bytes. See the [release verification](../FEATURES/feature-0023-template-history.md#v0182-t3-code-verification).
2. The test [`t3code_template_has_pinned_runtime_and_managed_policy`](../src/config.rs#L506)
   parses the embedded template with `toml::from_str`, extracts `[dev].init`
   strings, and joins those strings using `\n`. The nonroot smoke command is
   a multiline literal string. In this dependency version (`toml 1.2.1`),
   the CRLF sequences inside the relevant string survive parsing. Joining
   different array elements does not change newline sequences inside an
   element.
3. The test extracts the suffix starting at the `runuser -u smolsbx` smoke
   command. At line 565, `contains` searches for adjacent lines with literal
   LF separators. The CRLF sequence introduces a carriage return between
   `pasta` and `\n`. The exact comparison fails although both required
   commands are present in the template.
4. The following comparison at line 566 also requires an LF after the
   `docker run --rm docker.io/library/alpine echo nested-podman-via-docker-ok`
   command. Local reproduction with only the first assertion corrected
   reached and failed the second assertion.

The earlier portion of the same test uses `str::lines()` to find the
launcher PATH. That approach accepts LF and CRLF while preserving the line
contents. [Bug 0001](bug-0001-windows-configuration-header-crlf.md) previously
corrected the same class of error in template header assertions using
`lines()`.

## Reproduction and candidate correction

Use a disposable checkout of
`5a53c6174b82d742d8eefc8aadbe571d6d8fb784` with a separate Cargo target
directory. Run the existing focused test with the committed LF template.

```sh
cargo test --locked --lib config::tests::t3code_template_has_pinned_runtime_and_managed_policy -- --exact
```

Convert the template bytes in the disposable checkout to CRLF.

```python
from pathlib import Path

path = Path("templates/t3code.smlbx")
lf = path.read_bytes().replace(b"\r\n", b"\n")
path.write_bytes(lf.replace(b"\n", b"\r\n"))
```

Run the same Cargo command again. The test fails at the exact assertion
reported by the user. For a minimal reproduction, restore the original
LF bytes and convert only the newline after `  command -v pasta` to CRLF.
That single carriage return is sufficient to cause the same failure.

The proposed correction is to compare exact logical lines within the
nonroot smoke command. The following form was tested in the disposable
checkout. It retains the required adjacency of the `pasta` commands and
checks the exact nested container command line.

```rust
let smoke_lines: Vec<_> = nonroot_smoke.lines().collect();
assert!(smoke_lines
    .windows(2)
    .any(|lines| lines == ["  command -v pasta", "  pasta --version"]));
assert!(smoke_lines.contains(
    &"  docker run --rm docker.io/library/alpine echo nested-podman-via-docker-ok"
));
```

Apply the correction within the semantic provisioning test. Preserve
byte-exact template publication, template recognition, and definition
identity. Their byte comparisons intentionally distinguish content and line
endings. A repository-wide change to template checkout line endings would
also affect embedded bytes and requires its own template adoption review.

### Local observations

Experiments used native Linux x86-64, Rust `1.100.0`, and the focused Cargo
command above. For adapter runs, add `--features test-adapter`. Each
experiment started from the implementation commit or the specified
candidate assertion changes. The working repository was left untouched.

| Condition | Result | Observation |
| --- | --- | --- |
| Original test, LF | `passed` | Exit 0, one test passed. |
| Original test, CRLF | `failed` | Exit 101, exact reported assertion. |
| Original test, CRLF, `test-adapter` | `failed` | Exit 101, same assertion. |
| Original test, only one target newline CRLF | `failed` | Exit 101, same assertion. |
| First comparison corrected, second unchanged, CRLF | `failed` | Exit 101, Docker smoke comparison. |
| Both comparisons corrected, mixed newline, LF, and CRLF | `passed` | Exit 0 for each of the three focused runs. |
| Both comparisons corrected, CRLF, `test-adapter` | `passed` | Exit 0, one test passed. |
| Both comparisons corrected, CRLF, `pasta --version` commented out | `failed` | Exit 101, adjacency assertion. The candidate still detects a missing required command. |
| Native Windows with corrected comparisons | `not_run` | Candidate changes were evaluated solely in a disposable Linux source copy. |

## Why the original validation missed the defect

- The Bug 0014 agent authored both literal-newline assertions. The local
  checkout embedded LF bytes, so both assertions passed. The two Clippy
  configurations and all 426 test executions across the standard and
  adapter suites exercised the same LF checkout. The baseline-independence
  example copies the source with `fs::copy`, preserving LF, and reruns the
  compiled tests without host tools. Its additional execution therefore
  replicated the newline assumption.
- The agent separately verified LF and CRLF released definitions for
  `update-config`. That exercise passed because it tested classification
  and byte-preserving publication by a Linux-built executable. It did not
  recompile the test with a CRLF embedded template. The agent had direct
  evidence of Windows CRLF bytes from the same investigation and did not
  apply that evidence to the newly written assertions.
- The agent did not relate the new comparisons to the historical Bug 0001
  or the existing `lines()` use in the same function. The minimum review
  checklist in `AGENTS.md` explicitly covers host paths in exact assertions
  and requires native evidence for platform-sensitive assertions. It does
  not explicitly prompt the reviewer to check line endings in embedded
  files, making recognition of this platform dependence dependent on the
  reviewer. The Bug 0014 validation report recorded the absent Windows
  runs but did not identify this source-level sensitivity or run the
  inexpensive CRLF replay.
- The user requested agents for Bug 0014. Both agent launch attempts failed
  with a collaboration database error. The implementing agent continued
  directly, as reported in its final response. There was no independent
  review of the newly authored assertions during that session.
- PR 48 was created at `16:24:32Z` and merged into `develop` at `16:24:42Z`.
  Its [native matrix run 53165562141](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165562141)
  was created at `16:24:37Z` and was cancelled. Its [Native validation job](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165562141/job/164636074462)
  eventually reported failure. Both Windows jobs were cancelled during
  Clippy, before their standard test steps. The subsequent [develop push
  run 53165578502](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165578502)
  was also cancelled. The first observed Windows standard-test failures
  for the fix were in PR 49. The native matrix already existed, but its
  successful completion on the exact candidate was not enforced before
  PR 48 merged. The mechanism allowing the merge is unknown. The branch
  protection endpoint returned HTTP 401, and the public branch rules
  endpoint returned an empty list. Rule configuration and bypass settings
  require owner verification.

The failure pattern can be prevented by a local CRLF replay, an independent
review of text assertions, or completed native Windows validation before
merging into `develop`. See the separate [agentic validation improvement
proposal](../RESEARCH/2027-01-01-agentic-validation-improvements-bug-0015.md).

## Acceptance criteria for the software correction

- AC-01: The focused T3 Code test passes with LF, CRLF, and mixed line
  endings in the embedded template, with and without `test-adapter`. The
  expected command lines remain exact, and the test fails if either pasta
  command or the nested Docker command is absent or altered.
- AC-02: Fresh T3 Code generation and stock-template adoption continue to
  preserve the selected bytes. Customized definitions remain protected.
  Existing template history and identity regressions pass.
- AC-03: Increment both Cargo version entries under `AGENTS.md` when the test
  correction is implemented. Run the seven required Rust commands and
  record their results. The report-only change retains `0.18.3`.
- AC-04: The native matrix passes on the corrected proposed merge SHA,
  including standard and `test-adapter` test steps on Windows x86-64 and
  ARM64. Record the SHA, target, job links, and results before merging.
- AC-05: Record the continuing real SmolVM guest acceptance checks for Bug
  0014 separately from the assertion correction.

The candidate correction has focused local evidence only. AC-01 is
`inconclusive` because the full negative-case and adapter-variant matrix has
not been executed. AC-02 through AC-04 are `not_run` for a committed
correction. Bug 0014's real guest checks remain `not_run`.

## Review checklist

| Item | Result | Evidence |
| --- | --- | --- |
| Versioning and lifecycle policy for Bug 0014 | `passed` | Commit `5a53c61` increments both Cargo entries to `0.18.3`; its template change selects a different base generation and retains machine-creation revision 7. |
| Host paths in exact assertions | Not applicable | The failing comparisons concern provisioning text line endings. |
| Native test evidence for Bug 0014 | `failed` | Both Windows jobs on PR 49 failed the standard test step. The native results and missing adapter checks appear above. |

No production or test source changes are included in this report. Full Rust
checks are pending the software correction. The local focused experiments
establish the cause and demonstrate a candidate fix.

## Correction validation (2027-01-01)

The `0.18.4` correction replaces the two literal-newline assertions with
exact logical-line comparisons and exercises LF, CRLF, and mixed input in
the existing provisioning test. AC-01, AC-02, AC-03, and AC-05 `passed`.
AC-04 is `not_run` pending native CI on the corrected proposed merge SHA.
The real SmolVM guest checks for Bug 0014 remain `not_run`.

See the [Bug 0015 correction validation](../FEATURES/feature-0010-validation.md#bug-0015-correction-validation-2027-01-01)
for the local results and pending checks.
