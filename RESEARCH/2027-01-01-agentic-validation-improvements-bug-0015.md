# Proposal: prevent platform-sensitive agent regression escapes

Date: 2027-01-01. Status: proposed. The repository owner decides which
improvements to adopt. [Bug 0015](../BUGS/bug-0015-windows-t3code-provisioning-assertion-crlf.md)
provides the reproduction and CI evidence for this proposal.

## Problem and goal

The Bug 0014 agent added Rust assertions for multiline provisioning text.
The assertions passed the seven required local Rust checks on Linux and
failed in the Windows native matrix. The agent had verified CRLF release
bytes during the same change but omitted a CRLF test of the embedded
source. Independent agent review was unavailable. The feature PR merged
into `develop` before its native matrix finished.

The goal is to detect platform-sensitive assertion errors on an agent's
Linux host and require successful native validation before integration.
The repository already has a native matrix and a review checklist. These
improvements extend those controls.

## Recommended changes

| Priority | Proposal | Owner and location | Expected effect |
| --- | --- | --- | --- |
| P0 | Require completed native validation before merge | Repository owner, GitHub branch rules | Prevent a cancelled, failed, or pending matrix from reaching either integration branch. |
| P0 | Add a line-ending independent assertion review item | Maintainer, `AGENTS.md` | Prompt agents to distinguish exact bytes from semantic text and run a variant check. |
| P0 | Automate LF and CRLF template test replay | Maintainer, Rust example and CI workflow | Detect a recurrence on Linux without using a Windows runner. |
| P1 | Make independent review evidence explicit | Maintainer, `.codex/agents/feature-builder.toml` and `feature-reviewer.toml` | Make platform assumptions and absent review visible to the coordinator. |
| P1 | Record relevant historical regressions and test coverage | Maintainer, `AGENTS.md` and bug records | Reuse existing reproduction methods when changing similar test code. |

### 1. Enforce the existing native validation gate

The workflow already runs all five native targets for PRs into `develop`
and `main`. [`native-validation`](../.github/workflows/rust.yml#L683) reports
success only when all native jobs succeed. The repository prerequisites in
[RUST-APPLICATION.md](../RUST-APPLICATION.md#repository-prerequisites)
already require the `Native validation` check for both branches.

The owner should verify the effective GitHub branch protection and ruleset
configuration for both branches. Require the exact `Native validation`
check from GitHub Actions before merging either branch. Require `Release
version eligibility` for `main` as specified in the existing operating
reference. Require the candidate to be current with its target branch,
through strict status checks or an equivalent merge queue. Review ruleset
bypass permissions and remove any bypass that allows a pending or failed
native matrix to merge under normal maintenance. Preserve the existing
release tag permissions.

The agent should check the run for the current PR head and proposed merge
SHA using GitHub Actions metadata before recommending or executing a merge.
Record each affected target's conclusion and job URL. If the run is
cancelled or still running, treat validation as incomplete and wait for or
request a rerun of the current candidate before merging. A previous green
run against another source tree does not establish a passed check for the
current candidate.

**Verification:** Open a draft or test PR with the native matrix still
pending. Inspect the merge status and confirm the configured rules block
merge. Confirm the same behavior when the native summary reports failure
or cancellation. Confirm that a current-candidate success can satisfy the
gate. Record the observed results without merging a deliberately failing PR.
Current enforcement is unverified. In the Bug 0015 investigation, the
branch protection API required authorization and the public branch rules
endpoint returned an empty list.

### 2. Add a precise review rule for line endings

Add the following proposed item to the Minimum review checklist in
`AGENTS.md`, adjacent to the existing host-path item.

> **Line endings and exact text assertions.** If the diff changes an
> embedded text file, a multiline fixture, or an assertion that assumes a
> newline sequence, trace the bytes from checkout or input through parsing
> to comparison. Determine whether the comparison specifies exact bytes or
> semantic text. Use exact logical-line comparisons for semantic assertions
> that support LF and CRLF. Preserve byte-exact assertions for publication,
> identity, hashing, and template recognition. Run the affected tests with
> LF and CRLF inputs. If the text is embedded at compile time, rebuild the
> test with each byte variant. Record the source revision, variant, target,
> command, and result. See Bug 0001 and Bug 0015.

Extend the existing native test evidence item to identify LF/CRLF-sensitive
assertions, alongside host path spelling, as requiring native evidence on
both Windows targets. For a test defect that can be replayed locally, record
local variant results and the remaining native checks. Cross-compilation
continues to have its existing evidentiary limits.

For implementation, prefer `str::lines()` with exact comparisons and
`windows()` for adjacent lines. Keep command checks within the actual
provisioning element or section under test. Avoid indiscriminate whitespace
trimming or relaxed matching that also accepts a missing, commented, or
altered required command. Retain the byte-exact tests in
`src/template_history.rs` and `tests/config_adoption.rs`.

**Verification:** Apply the checklist to the Bug 0014 diff and reproduce
both LF-only comparisons. Record the original CRLF failure, a passing
corrected test, and a negative case detecting a missing command. A review
that marks line endings as inapplicable to this diff fails this check.

### 3. Automate the two template byte variants

Add a targeted check, proposed as `examples/check_template_line_endings.rs`,
that builds and runs semantic template tests against both LF and CRLF
source templates. The program can reuse the disposable source-copy pattern
from `examples/check_baseline_independence.rs`. Keep the two checks focused
on their respective guarantees.

Proposed execution contract:

1. Copy the current source tree into a temporary directory, including
   uncommitted changes under test. Exclude `.git`, `target`, and runtime
   state using the existing source-copy conventions.
2. Convert every `templates/*.smlbx` source to LF. Record the byte variant
   and run `cargo test --locked --lib config::tests::` and the same command
   with `--features test-adapter` in the copy.
3. Convert every template in the copy to CRLF. Ensure no bare LF remains.
   Rebuild and rerun both commands. The tests must read the compiled
   template bytes through their normal entry points.
4. Return a failing exit status if any subprocess fails. Include the
   variant, feature configuration, command, and failing test in the output.
   Use one isolated Cargo target directory for the four runs so dependencies
   can be reused. Remove the temporary source copy on completion.
5. Leave the source worktree and user-owned definitions byte-for-byte
   intact. Report the `git ls-files --eol templates/*.smlbx` output when
   diagnosing actual checkout differences. For tests that consume runtime
   fixture files, extend the variant check with explicit LF and CRLF
   fixtures at the relevant input boundary.

Add the command to `AGENTS.md` for template and multiline assertion changes.
Run it in the Linux x86-64 native job in `.github/workflows/rust.yml` so that
both byte variants are checked regardless of CI checkout defaults. Continue
running the native matrix. Add a small regression for the checker itself
that demonstrates propagation of a failing subprocess result.

An implementation can also use a temporary Git checkout with controlled
`core.autocrlf` settings. Explicit byte conversion is preferable for this
check because it guarantees the compiled input and works identically on
any host. A `.gitattributes` policy forcing template LF would change
shipped Windows template bytes and require a separate release-history
and definition-adoption decision. The proposed replay accommodates both
existing release formats.

**Verification:** Run the checker against a disposable copy of
`5a53c61`. The LF case must pass and the CRLF case must fail at the reported
assertion. Run it against a Bug 0015 correction. Both variants and feature
configurations must pass. Remove or comment out `pasta --version` in the
disposable copy and confirm the checker returns failure. Compare the
original template bytes and worktree status before and after the check.

### 4. Strengthen agent roles and fallback review

The existing [feature builder](../.codex/agents/feature-builder.toml)
reports acceptance results and the [feature reviewer](../.codex/agents/feature-reviewer.toml)
works through the minimum review checklist. The coordinator retains the
completion decision. Add the following requirements to those roles and
apply them for bug fixes as well as features.

- Builder: identify platform-specific representations introduced or
  consumed by the diff, including path separators, line endings, native
  OS APIs, encodings, and architecture constraints. Run the corresponding
  test variants. Report an explicit `not_run` or `inconclusive` result when
  the environment cannot execute a required variant.
- Reviewer: inspect the actual diff independently of the builder's
  completion claim. Check newly added tests for assumptions about checkout
  bytes and host path spelling. Run a different input variant or a negative
  case when the diff introduces a platform-sensitive assertion. Compare
  with prior similar failures. Verify that native results refer to the
  intended source revision and target.
- Coordinator: request independent review for changes to templates,
  native-sensitive behavior, and their assertions. If agent launch fails,
  record the independent review as `not_run` with the concrete error.
  Perform a separate diff-based review and the available variant checks
  before preparing the handoff. Identify any missing independent review
  and native evidence explicitly. Obtain successful current-candidate
  native validation before integration.

**Verification:** Give the reviewer the Bug 0014 diff and the existing
Bug 0014 validation report. The resulting review must flag both newline
comparisons and distinguish CRLF adoption testing from CRLF source
compilation. Simulate an agent launch failure and confirm the coordinator
records absent independent review, performs the LF/CRLF check, and makes
pending native validation visible.

### 5. Turn historical failures into review inputs

Add a short list of recurring cross-platform fixture defects to the
conditional checklist in `AGENTS.md`.

- Embedded or generated text: [Bug 0001](../BUGS/bug-0001-windows-configuration-header-crlf.md)
  and [Bug 0015](../BUGS/bug-0015-windows-t3code-provisioning-assertion-crlf.md).
  Replay LF and CRLF at the boundary the new assertion actually consumes.
- Native paths in generated metadata: [Bug 0009](../BUGS/bug-0009-windows-identity-metadata-path-separators.md)
  and [Bug 0012](../BUGS/bug-0012-windows-t3code-identity-metadata-path-separators.md).
  Construct native expected paths independently and preserve exact serialized
  comparisons.
- Filesystem names and platform capabilities: [Bug 0008](../BUGS/bug-0008-non-utf8-path-fixture-on-apfs.md).
  Check affected platform-specific fixtures and native test execution.

Keep the list conditional on the diff. Each bug report should identify the
input variant that would have revealed the failure before integration and
where that variant is executed after correction. Use the existing validation
record for results instead of replacing earlier observations.

## Implementation sequence and acceptance

1. Repository owner verifies and enforces the existing native validation
   check for both integration branches.
2. Maintainer corrects Bug 0015, adds the line-ending checklist item, and
   runs the focused LF and CRLF replay with both feature configurations.
3. Maintainer adds the automated variant checker and Linux CI step. Update
   both Cargo version entries for software or build-configuration changes
   according to `AGENTS.md`.
4. Maintainer updates the builder and reviewer role instructions and the
   coordinator checklist. Verify their behavior using the historical diff.
5. An independent reviewer checks the implementations and their acceptance
   evidence. Complete the native matrix on the resulting PR before merging.

The proposed controls complement one another. The semantic assertion rule
addresses the specific source mistake. The deterministic byte-variant check
can expose the same failure on the agent's Linux host. The merge gate
catches remaining platform-dependent regressions using actual native jobs.

All proposals remain `not_run` as repository or GitHub configuration
changes. The focused Bug 0015 experiment establishes the feasibility of
LF/CRLF replay and the candidate line comparison. This document proposes
improvements for the owner to approve and implement in subsequent changes.
