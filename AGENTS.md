# Repository instructions

- Start repository exploration with `codebase-memory-mcp` for coding and
  non-coding tasks, including questions about bugs, features, documentation,
  and project status. Read the relevant repository files to verify findings
  and fill gaps in the index.
- Use the installed `codebase-memory` skill for structural codebase exploration.
- Before writing natural-language text to any file, read AGENT-LANG.md and apply its rules to that text.

## Versioning

- Include a version bump in `Cargo.toml` and the matching `smolsandbox` package
  entry in `Cargo.lock` with every software change, including changes to tests,
  dependencies, and build configuration.
- Use `MAJOR.MINOR.PATCH`: increment `PATCH` for bug fixes, `MINOR` for features,
  and `MAJOR` for breaking changes. Reset lower components to zero when
  incrementing `MINOR` or `MAJOR`.
- If a change only adds feature specifications or bug reports, leave the
  software version unchanged.

## Rust policy and regression checks

- Use [RUST-APPLICATION.md](RUST-APPLICATION.md) for operating commands,
  configuration selection, state locations, and lifecycle guarantees.
- Edit generated provisioning and network defaults in `templates/*.smlbx`.
  `Profile::template` in `src/config.rs` embeds those files in the executable.
  Lifecycle operations use the complete selected user-owned definition;
  `Definition::parse` supplies its `[network].allow_hosts` values to
  `Lifecycle::new` in `src/lifecycle.rs`. Additional `--allow-host` values
  extend that set. Login-only authentication allowlists are defined separately
  by `Profile::login_hosts` in `src/config.rs`. There is no second Rust workspace
  allowlist to synchronize.
- Preserve user-owned definitions when changing templates. Changed definition
  bytes select a new base generation automatically. The SmolVM version also
  participates in the base identity; immutable machine-creation options select
  the workspace configuration. Port mappings are mutable and do not change
  workspace identity.
- When Rust machine-creation policy changes for unchanged definition bytes,
  increment `REVISION` in `src/lifecycle.rs`. Existing machines retain their
  creation-time policy. Update the independent revision expectations in
  `startup_has_independent_names_labels_order_arguments_and_exit_status` and
  `creation_uses_selected_default_hosts_plus_normalized_additions_and_revision`
  in `tests/application.rs`.
- For template policy changes, review `four_templates_are_complete_and_isolated`,
  `codex_template_default_hosts_are_exposed_by_definition`,
  `codex_template_preserves_provisioning_tools_pins_and_verification`, and
  `codex_template_seed_settings_are_parsed_and_explicit` in `src/config.rs`.
- For network and identity changes, review
  `allowlist_is_a_set_and_ports_do_not_change_immutable_hash` and the creation
  checks above. For replacement changes, review
  `replacement_prepares_and_verifies_before_deleting_stale_machine` and the
  failure-preservation checks in `tests/application.rs`. Use the
  [Feature 0009 coverage map](FEATURES/feature-0009-coverage.md) to find the
  remaining independent lifecycle, purge, and port regressions.

Run the independent Rust checks from the repository root:

```text
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --features test-adapter --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --features test-adapter --all-targets
cargo build --locked --release --bin smolsbx
cargo run --locked --example check_baseline_independence
```

`test-adapter` enables test-only home injection and virtualization bypass for
the Rust SmolVM test double. Distribute builds without `test-adapter`.
`check_baseline_independence` runs the checks in a source copy without the
historical shell/Python baseline and executes compiled tests with an empty
`PATH`. Native CI targets are defined in
[rust.yml](.github/workflows/rust.yml); cross-compilation does not establish
native execution or real guest behavior.

For changes to embedded templates or multiline text assertions, also run
`cargo run --locked --example check_template_line_endings`. The checker
rebuilds the semantic template tests with LF and CRLF source bytes in an
isolated copy, with default features and `test-adapter`. Replay runtime
fixtures separately when the assertion consumes text at runtime.

## Coordination and integration

For features and bug fixes that change templates, platform-sensitive
behavior, or their assertions, request independent agent review. If the
agent launch fails, record the independent review as `not_run` with the
launch error. Perform a separate diff-based review and run available input
variants before handoff. Report missing independent review and native
execution evidence explicitly.

Before integrating into `develop` or `main`, verify successful GitHub
Actions `Native validation` for the current PR head and proposed merge SHA.
Record affected target conclusions and job URLs. Pending, failed, cancelled,
or superseded runs leave validation incomplete. For `main`, also verify
`Release version eligibility`. The repository owner controls branch rules
and bypass permissions under [RUST-APPLICATION.md](RUST-APPLICATION.md#repository-prerequisites).

## Minimum review checklist

For every code review, check which items apply to the diff. In the review
report, give each applicable item a result (`passed`, `failed`, `not_run`,
or `inconclusive`) and cite the evidence or name the missing check. Record
`Not applicable` with a brief reason for other items.

- **Versioning and lifecycle policy.** Check the Cargo version entries,
  machine-creation revision, and regression expectations against the rules
  above when the diff changes software or machine-creation policy.
- **Host paths in exact assertions.** If the diff changes a host path used
  in an exact argument, metadata string, or identity hash, trace its spelling
  from construction to comparison. Check that fixtures build expected host
  paths independently, joining one directory component at a time. Check
  that assertions preserve exact strings and guest mount targets use Linux
  separators. Repeat the relevant reproduction in
  [Bug 0009](BUGS/bug-0009-windows-identity-metadata-path-separators.md) and
  [Bug 0012](BUGS/bug-0012-windows-t3code-identity-metadata-path-separators.md).
- **Line endings and exact text assertions.** If the diff changes an
  embedded text file, multiline fixture, or newline-dependent assertion,
  trace bytes from checkout or input through parsing to comparison.
  Determine whether the comparison specifies exact bytes or semantic text.
  Use exact logical-line comparisons for semantic assertions supporting LF
  and CRLF. Preserve byte-exact publication, identity, hashing, and
  template recognition checks. Run affected tests with LF and CRLF at the
  actual input boundary. Rebuild tests for each variant of compile-time
  embedded text. Record revision, variant, target, command, and result.
  Repeat the relevant reproduction in
  [Bug 0001](BUGS/bug-0001-windows-configuration-header-crlf.md) and
  [Bug 0015](BUGS/bug-0015-windows-t3code-provisioning-assertion-crlf.md).
- **Filesystem names and platform capabilities.** If the diff changes
  filesystem fixtures or platform capability handling, exercise the
  affected platform-specific fixtures and verify native test execution.
  Repeat the relevant reproduction in
  [Bug 0008](BUGS/bug-0008-non-utf8-path-fixture-on-apfs.md).
- **Native test evidence.** If the diff changes platform-sensitive behavior
  or assertions, check execution on the affected targets in the native CI
  matrix. For host path spelling or LF/CRLF-sensitive assertions, check
  execution on Windows x86-64 and ARM64, including `test-adapter`. Cite
  the tested SHA, target, and run link. Record `not_run` for a target with no execution and `inconclusive` when the
  evidence is insufficient to determine its result.

For each new regression, record the distinguishing test input in the bug
report and identify where the corrected regression test exercises it.

## Historical baseline and cutover evidence

The shell/Python baseline and its tests were removed in commit
`28087885c2b84077c62ee92c5560a2cab1b68997`; consult Git history for those sources.
Use the Rust templates, policy, and checks above for maintenance.
When recording validation, preserve previous observations and their source
revisions. Append new results and pending native or real guest checks to
[Feature 0010 validation](FEATURES/feature-0010-validation.md).
For cutover status, use the latest dated audit in that record. Source removal
and baseline-independent tests do not establish passing real SmolVM checks.
