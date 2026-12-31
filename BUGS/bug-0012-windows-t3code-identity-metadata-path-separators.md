# Bug 0012: T3 Code identity metadata fixture uses mixed Windows path separators

## Status and summary

Reported on 2026-12-31 against `smolsandbox 0.18.0`,
commit `1ea5bf3ddcfdc540adce44675f696e902747daf2` on
`feature/24-t3-code-sandbox-profile`.

The fixture correction is in the `0.18.1` working tree. Native Windows
verification is pending. See the [Bug 0012 validation record](../FEATURES/feature-0010-validation.md#bug-0012-validation-2026-12-31).

[Feature 0024](../FEATURES/feature-0024-t3-code-sandbox-profile.md) adds a
T3 Code workspace-specific harness home to the identity metadata integration
test. The expected host mount path contains embedded `/` separators. On
Windows, production uses `\` at those directory boundaries. The test compares
exact creation-input strings and fails despite agreement on the workspace
path, digest, and other creation options.

The defect repeats the fixture construction error corrected in
[Bug 0009](bug-0009-windows-identity-metadata-path-separators.md). The T3 Code
branch introduced in Feature 0024 is a new occurrence. The supplied log
establishes a CI test failure. Real SmolVM behavior remains unverified.

The diagnostic report used version `0.18.0`. The test correction requires
the patch increment in both Cargo files under [AGENTS.md](../AGENTS.md).

## Reported behavior and impact

The supplied GitHub Actions excerpt reports the following failure.

```text
---- every_profile_records_exact_inputs_for_all_machine_kinds stdout ----
thread 'every_profile_records_exact_inputs_for_all_machine_kinds' (9076) panicked at tests\identity_metadata.rs:323:21:
assertion `left == right` failed: t3code/workspace: SmolSandbox.machine-inputs

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.05s
error: test failed, to rerun pass `--test identity_metadata`
Error: Process completed with exit code 1.
```

The differing parts of the decoded `--volume` option are shown below. The
common home-directory prefix and the common workspace digest are abbreviated.

| Value | Host harness-home suffix and guest mount target |
| --- | --- |
| Actual (left) | `.smolsandbox\harness-home\t3code\<digest>:/home/smolsbx/.smolsandbox-state` |
| Expected (right) | `.smolsandbox/harness-home/t3code\<digest>:/home/smolsbx/.smolsandbox-state` |

Both values contain the full workspace digest
`bd461663ffa00cb5f673ce11ae8dd6b90027a26ffb6427c5d9d8b777d143ef62`.
The artifact path, workspace mount, memory, CPU count, network hosts,
`workspace_path`, and metadata schema version `1` also agree. The guest
mount target has the required Linux separators in both values.

Expected behavior is a passing exact-string comparison on all supported
native test targets, with the expected host path constructed using native
path components.

The [native CI matrix](../.github/workflows/rust.yml#L559) includes both
`windows-2025` (`x86_64-pc-windows-msvc`) and `windows-11-arm`
(`aarch64-pc-windows-msvc`). The adapter test step precedes release compilation,
baseline-independence validation, and packaging. A test failure stops the
affected job before those steps. The supplied excerpt does not identify the
runner architecture, run URL, or tested SHA. The inspected commit is the
report baseline. The path construction defect is expected on either Windows
architecture.

## Source analysis

1. [Fixture::new and Fixture::command](../tests/identity_metadata.rs#L26)
   supply a native temporary home via `SMOLVM_TEST_HOME` and use the Rust
   SmolVM test double. The fixture clears overrides, including `ARTIFACTS_DIR`
   and `CODEX_HOME_DIR`. The paths contain spaces, an equals sign, and a
   non-ASCII character.
2. [Config::resolve_inner](../src/config.rs#L307) constructs the T3 Code
   harness home from the application home using separate `join` calls for
   `harness-home`, `t3code`, and the SHA-256 digest of the canonical workspace
   path. [application_home](../src/config.rs#L359) adds `.smolsandbox` as a
   separate component. The resulting Windows path matches the left value.
3. The new T3 Code branch in
   [every_profile_records_exact_inputs_for_all_machine_kinds](../tests/identity_metadata.rs#L225)
   uses `f.home.join(".smolsandbox/harness-home/t3code")` and then joins the
   digest. Windows `PathBuf::join` preserves embedded `/` characters in the
   supplied string. The right value contains those two forward slashes and
   the native separator before the digest. The parent commit uses separate
   joins for the existing profiles. The Feature 0024 commit introduces the
   mixed path construction at line 227.
4. [CreationInputs::workspace](../src/lifecycle.rs#L32) formats the resolved
   harness home and guest target into an exact `--volume` option.
   [CreationInputs::metadata](../src/lifecycle.rs#L62) serializes the sorted,
   deduplicated options. The same creation inputs supply the actual create
   arguments through [creation_arguments](../src/lifecycle.rs#L310).
   These operations preserve path spelling. The test parses both label
   values as JSON and compares the resulting objects at line 323.
5. The test also hashes its expected option array and checks recorded create
   arguments, the `SmolSandbox.workspace-sha256` label, and the workspace
   machine name. Production uses [domain::hash_set](../src/domain.rs#L40)
   to hash the serialized canonical option array. Changing the host path
   spelling changes that array and its hash. The current assertion fails
   before those later checks for the T3 Code workspace.

The source and reported values support a fixture defect. A digest or workspace
canonicalization defect would produce different workspace paths or digest
components. A metadata serialization defect would require a change to the
resolved option string during serialization, while the implementation
preserves that string. The observed difference matches the fixture's two
embedded separators exactly. Linux uses `/` at all three directory boundaries,
so both constructions produce the same path there.

## Reproduction and diagnostic results

Run the failing test from the repository root on native Windows.

```text
cargo test --locked --features test-adapter --test identity_metadata every_profile_records_exact_inputs_for_all_machine_kinds -- --exact --nocapture
```

Run the full identity metadata suite with the same adapter enabled.

```text
cargo test --locked --features test-adapter --test identity_metadata -- --nocapture
```

| Check | Result | Evidence |
| --- | --- | --- |
| Supplied Windows CI adapter suite | failed | Exact T3 Code workspace label assertion; 2 passed, 1 failed; exit 1 |
| Full identity metadata suite on native Linux x86-64 at the report baseline | passed | Command above; Rust 1.100.0; 3 passed, 0 failed; 11.86 seconds; exit 0 |
| Disposable Windows path-spelling replay | passed | Python `ntpath.join` reproduced both reported volume strings using the supplied home and workspace paths. The computed SHA-256 workspace digest matched the log. JSON object comparison distinguished the spellings, and the option-array hashes differed. Separate joins produced the actual mount string. |
| Independent native Windows reproduction | not_run | The report environment is Linux x86-64 and has no Windows execution runtime. The Windows target installed for Rust does not provide native execution. |
| Full repository Rust checks and real SmolVM checks | not_run | Diagnostic report only; software correction and guest validation remain pending. |

The replay models Windows path spelling and the exact-string comparison with
Python standard-library functions. Native Rust Windows execution remains the
verification method for the correction. The supplied CI log provides the
observed failing integration test. No temporary replay files were retained.

## Proposed correction and acceptance

Change the T3 Code expected harness-home construction in
`tests/identity_metadata.rs` to use separate native joins while retaining the
independent digest calculation.

```rust
f.home
    .join(".smolsandbox")
    .join("harness-home")
    .join("t3code")
    .join(digest(f.workspace.to_str().unwrap().as_bytes()))
```

Preserve the exact decoded metadata comparison, independent SHA-256
calculation, create-argument checks, machine names, and listing checks. Keep
the guest target `/home/smolsbx/.smolsandbox-state` and the T3 Code expectation
of two create calls and one retained workspace machine, as specified by
Feature 0024. Limit the correction to test expectations and the required
version bump. Production path spelling, template bytes, and creation policy
revision `7` are required for identity compatibility.

The implementer owns the correction and validation. Each eventual-fix
acceptance criterion is `not_run` at report preparation.

- **AC-01** — The focused test and full identity metadata suite pass on both
  native Windows targets. Record the runner architecture, Rust host and
  target, tested SHA, and GitHub Actions run URL.
- **AC-02** — The test retains independent exact expectations across all
  five profiles, the three machine kinds used by the existing profiles,
  and the builder and workspace machine kinds used by T3 Code. The
  workspace-specific state digest, create options, metadata labels,
  workspace hash, machine names, and JSON/YAML listing comparisons pass.
- **AC-03** — Apply matching PATCH version increments in `Cargo.toml` and
  the `smolsandbox` entry in `Cargo.lock` (`0.18.1` if corrected directly
  from the report baseline). Verify the diff contains only the fixture
  correction, version increments, and associated records.
- **AC-04** — Run the seven Rust checks in [AGENTS.md](../AGENTS.md) from
  the repository root and verify the native CI matrix succeeds. Append
  results and pending native or real guest checks to
  [Feature 0010 validation](../FEATURES/feature-0010-validation.md) while
  preserving earlier observations. Update Feature 0024's validation
  evidence for AC-07 and AC-11 when the corresponding checks pass.

Native CI verification and Feature 0024 real guest acceptance remain open.
