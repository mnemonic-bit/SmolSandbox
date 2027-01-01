# Bug 0016: Agentic validation allows platform-sensitive regressions to reach integration

## Status and scope

Repository controls implemented in `0.18.5`. Acceptance remains open
pending native validation and repository owner verification of GitHub branch
rules. Reported on 2027-01-01 against the Bug 0014 implementation at
`5a53c6174b82d742d8eefc8aadbe571d6d8fb784` (`smolsbx 0.18.3`).

The repository's agent instructions, local validation process, and merge
controls failed to prevent a platform-sensitive test regression from
reaching `develop`. The regression was detected when the Windows native
jobs ran for promotion to `main`.

This report tracks the prevention measures described in the
[agentic validation improvement proposal](../RESEARCH/2027-01-01-agentic-validation-improvements-bug-0015.md).
The specific T3 Code assertion correction is tracked by
[Bug 0015](bug-0015-windows-t3code-provisioning-assertion-crlf.md).

## Observed behavior and impact

During the Bug 0014 fix, the implementing agent added assertions that require
LF line endings in multiline template text. All seven required Rust checks
passed in the agent's Linux environment. The agent also verified that
Windows release executables contained CRLF template bytes, but did not
recompile the new tests using CRLF templates. Independent agent launches
failed with a collaboration database error.

[PR 48](https://github.com/mnemonic-bit/SmolSandbox/pull/48) merged into
`develop` at `2027-01-01T16:24:42Z`, five seconds after creation of its
[native validation run](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165562141).
That run and the subsequent `develop` push run were cancelled. The
[PR 49 native matrix](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165635992)
reported standard Rust test failures on Windows x86-64 and ARM64. The
Bug 0015 report records the tested source tree, job links, failure output,
and reproducible LF/CRLF experiment.

The present controls allow an agent to finish local validation without
exercising a known platform-specific input variant. They also allowed the
observed PR to merge before successful native validation. The owner must
verify the effective branch rules and bypass configuration to establish why
GitHub permitted the merge. The anonymous branch protection endpoint
returned HTTP 401 during the investigation.

## Expected behavior

Agents identify platform-dependent inputs in each affected diff, run
applicable local input variants, and make missing review or execution
evidence visible. Native validation for the current candidate succeeds
before integration into `develop` or `main`.

Semantic text assertions accept supported line-ending formats while exact
byte comparisons continue to enforce publication, identity, hashing, and
template recognition contracts. Local checks exercise the actual compiled
or runtime input consumed by the affected assertion.

## Contributing causes

| Control | Observed gap | Source |
| --- | --- | --- |
| Review checklist | The checklist identifies native path spelling but lacks an explicit LF/CRLF review item. | [AGENTS.md](../AGENTS.md#minimum-review-checklist) |
| Local Rust checks | The baseline-independence check copies source bytes. Repeating tests from an LF checkout therefore leaves CRLF source compilation untested. | [check_baseline_independence.rs](../examples/check_baseline_independence.rs) |
| Agent review | Independent agent review was unavailable. The implementing agent continued without an independent review or CRLF replay. | [Bug 0015 analysis](bug-0015-windows-t3code-provisioning-assertion-crlf.md#why-the-original-validation-missed-the-defect) |
| Integration gate | The existing PR native matrix had not completed when the feature PR merged. The mechanism allowing the merge remains unverified. | [PR 48 native run](https://github.com/mnemonic-bit/SmolSandbox/actions/runs/53165562141) |
| Historical regression reuse | The earlier Bug 0001 correction demonstrated the same LF/CRLF assertion defect, but the new review did not apply that lesson. | [Bug 0001](bug-0001-windows-configuration-header-crlf.md) |

## Reproduction

Follow the [Bug 0015 reproduction](bug-0015-windows-t3code-provisioning-assertion-crlf.md#reproduction-and-candidate-correction)
in a disposable source copy of `5a53c61`. Run the focused T3 Code template
test first with LF and then with CRLF source bytes. The existing assertion
passes with LF and fails with CRLF. This demonstrates that ordinary local
validation of the LF checkout can miss the relevant failure.

For the integration control, inspect the recorded PR 48 merge time against
its native validation run and the later PR 49 failures. Verify current
branch protection using owner-authorized repository settings before
attempting remediation.

## Proposed correction

Implement the five controls in the linked research proposal.

1. The repository owner verifies GitHub branch rules for `develop` and
   `main`. Require successful `Native validation` for the current candidate
   on both branches. Preserve the existing `Release version eligibility`
   requirement for `main` and the documented release tag permissions.
2. Add the proposed line-ending review item to `AGENTS.md`. Extend native
   test evidence requirements to cover LF/CRLF-sensitive assertions on both
   Windows targets. Retain the existing host-path and lifecycle checks.
3. Implement an automated LF/CRLF template replay, proposed as
   `examples/check_template_line_endings.rs`. Run the semantic template test
   suite with both default and `test-adapter` features for both source byte
   variants. Use an isolated source copy so the replay preserves the user's
   worktree and definitions. Integrate the checker into the documented local
   checks and the Linux x86-64 native CI job.
4. Extend `.codex/agents/feature-builder.toml`,
   `.codex/agents/feature-reviewer.toml`, and the repository coordinator
   instructions to require applicable platform variant evidence for bug fixes
   and features. If independent review is unavailable, the coordinator
   records `not_run`, performs a separate diff-based review, and runs the
   available variant checks before handoff.
5. Add conditional references to Bugs 0001, 0008, 0009, 0012, and 0015 in
   the review checklist. Require agents to use the relevant reproduction
   technique when a diff touches the affected class of behavior. Record
   each future regression's distinguishing test input and where it is
   exercised after correction.

The owner controls changes to GitHub branch rules. The maintainer owns the
repository instructions, agent roles, checker, and CI integration. The
proposal provides detailed verification procedures for each control.

## Acceptance criteria

| ID | Criterion and verification | Result at report creation |
| --- | --- | --- |
| AC-01 | Both integration branches require the current candidate's `Native validation` from GitHub Actions. Verify pending, failed, and cancelled checks block integration, and a successful current-candidate check satisfies the gate. Record the effective rules and test PR evidence. | `inconclusive`: the historical premature merge is established, but the current effective rules require owner verification. |
| AC-02 | The minimum review checklist covers exact text and LF/CRLF semantics, includes Windows x86-64 and ARM64 native evidence when applicable, and references relevant historical bugs. Apply the checklist to the Bug 0014 diff and identify both LF-only assertions and the correct compiled-input boundary. | `not_run`: proposed instructions are pending. |
| AC-03 | The automated checker exercises LF and CRLF embedded templates with both feature configurations. On disposable source at `5a53c61`, it detects the original failure. With the Bug 0015 correction applied, all four runs pass. Removing a required provisioning command causes the checker to fail. The checker propagates subprocess failures and preserves the original worktree bytes and status. | `not_run`: the proposed checker has not been implemented. The focused Bug 0015 replay establishes feasibility. |
| AC-04 | The checker is documented in `AGENTS.md` and runs in the Linux x86-64 CI job. The existing five-target native matrix continues to execute. Verify workflow execution and results against the corrected candidate SHA. | `not_run`: CI integration is pending. |
| AC-05 | Builder, reviewer, and coordinator instructions require platform-sensitive assertions and input variants to be examined. Exercise the review against the historical Bug 0014 diff and simulate an agent launch failure. Confirm that the review identifies both assertions and the coordinator records the unavailable independent review, local variant checks, and pending native validation. | `not_run`: agent instruction changes are pending. |
| AC-06 | The implementation preserves byte-exact template publication, recognition, and identity checks. Run the seven required Rust checks, the new replay, and the complete native matrix. Record the commands, exit results, source SHA, target, and job links in Feature 0010 validation. Increment both Cargo version entries for the implementation's software and build-configuration changes. | `not_run`: prevention controls have not been implemented. |

## Dependencies and validation record

Bug 0015 supplies the known failing baseline and the corrected assertion
needed to verify AC-03. The repository owner must supply evidence for
AC-01 through authorized GitHub settings and test PRs. Local variant
validation does not establish native execution or real SmolVM guest
behavior. The separate Bug 0014 guest checks remain pending.

The evidence from the original investigation is retained in
[Feature 0010 validation](../FEATURES/feature-0010-validation.md#bug-0014-native-follow-up-and-bug-0015-investigation-2027-01-01).
Append results when the controls are implemented and verified.

The initial report added documentation only and retained Cargo version `0.18.3`.

## Implementation

Version `0.18.5` adds the isolated LF/CRLF template checker and runs it
in the Linux x86-64 native CI job. The five-target matrix and native
validation summary remain in place. The review checklist and builder,
reviewer, and coordinator instructions cover platform-sensitive input
variants, historical reproduction methods, and unavailable independent
review evidence. The operating reference specifies the owner-controlled
current-candidate integration gate.

See the [Bug 0016 validation record](../FEATURES/feature-0010-validation.md#bug-0016-validation-2027-01-01)
for acceptance results and outstanding checks.
