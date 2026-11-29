# Feature 0023: Adopt newer shipped configuration templates

## Status

Implemented. See [Feature 0023 validation](feature-0023-validation.md) for
the acceptance results and tested source revision.

## Outcome and baseline

Users can identify definitions that exactly match an older shipped template,
update those definitions in place, and explicitly reset a customized definition
to a shipped template with a recoverable backup.

The specification baseline is commit `8b8e74cee8b06cc0f90622df1a21326d76b19f6b`
with application version `0.16.3`. `Profile::template` in `src/config.rs` embeds
the four complete definitions from `templates/*.smlbx`. `create-config`
publishes a template to a new destination. Lifecycle commands select one
complete definition, and adoption currently requires generating a separate file
or editing the selected definition. See the operating reference for
[whole-file selection](../RUST-APPLICATION.md#whole-file-selection) and
[template adoption](../RUST-APPLICATION.md#template-adoption).

## Template recognition

1. Compute a SHA-256 digest over the complete file bytes, including comments,
   whitespace, and line endings. Compare the digest with the current embedded
   templates and the history shipped in the executable. A byte change that
   produces an unlisted digest makes the file unknown.
2. Classify the digest as current, historical, or unknown. A current match
   takes precedence if the same bytes appeared in an earlier release. Every
   recognized digest identifies one harness.
3. Backfill every historical template whose exact shipped bytes can be
   verified. Deduplicate identical digests and record the harness and source
   release evidence for each historical digest. Record gaps where exact shipped
   bytes cannot be established. In particular, verify any release build's
   line-ending handling before deriving a digest from source bytes.
4. Keep template history available offline. When shipping a template change,
   retain the outgoing template digest and its release evidence. Check the
   history for conflicting harness associations and verify that current
   recognition uses the embedded bytes for all four profiles.

## Warning on build and start

When `build` or `start` selects a definition with a historical digest, emit
one warning to stderr for that invocation. Identify the resolved definition
path and harness. Say that the file matches an older shipped template and
include an `update-config --smolfile` command with the explicit resolved path
quoted for the host shell.

Continue the operation with the selected definition bytes under the normal
lifecycle rules. Only a historical digest triggers this warning. Current and
unknown digests use the existing lifecycle behavior, including ordinary
diagnostics for invalid definitions.

## Command interface

```text
smolsbx update-config [--smolfile <name-or-path>] [WORKSPACE]
smolsbx reset-config --harness <profile> [--smolfile <name-or-path>] [WORKSPACE]
```

Both commands select the definition as `start` does. Use `--smolfile` first,
then nonempty `BASE_SMOLFILE`, then `default.smlbx`. Resolve names through the
workspace repository's `.smolsandbox/` directory followed by `~/.smolsandbox/`.
Resolve explicit relative paths against the invocation directory. With no
workspace argument, use the invocation directory as the workspace. A missing
or unreadable selected file fails without creating a definition or selecting
another file. Show the resolved path before replacing a file.

Both commands work offline and require only host file access. Their writes
are limited to the selected definition and, for reset, its sibling backup.
Preserve `create-config` as the command for publishing to a new destination.

### Update a recognized definition

| Digest classification | Result |
| --- | --- |
| Historical | Replace the selected file with the current embedded template for the matched harness. Report the updated path and harness. |
| Current | Report that the definition is current and succeed without writing. |
| Unknown | Refuse with a nonzero exit status and preserve the file. Explain that its bytes do not match a shipped template and identify `reset-config` as the explicit way to restore shipped defaults. |

The digest supplies the harness. A historical match can be updated without a
prompt or backup, including in a non-interactive invocation.

### Reset to a chosen harness

Require `--harness` with the same accepted values as `create-config`.
Accept `claude`, `codex`, `opencode`, and `hermes`. Accept readable definitions
with any digest, including customized files and files with unusable harness
markers. Use the explicit harness choice to choose the replacement template.

1. Show the resolved definition path and target harness. If the current
   harness can be identified and differs, show both harnesses and the direction
   of the switch.
2. Prompt on an interactive terminal with `Replace this definition with the
   shipped template? [y/N]`. Proceed only after an affirmative `y` or `yes`
   response. Enter, a negative response, or EOF cancels without writing.
   Refuse a non-interactive invocation with a nonzero exit status. The command
   requires interactive confirmation for every reset.
3. Save the original bytes to a uniquely named sibling backup. Create the
   backup without overwriting an existing file. If backup publication fails,
   preserve the selected definition and report the error.
4. Replace the selected definition with the current embedded template for the
   requested harness. Print the backup path and the result. If replacement
   fails after backup publication, preserve the backup and report its path.

### File and lifecycle guarantees

Publish replacements atomically so a failed write leaves a complete
definition. Recheck the selected file before replacement and refuse if a
change is detected since hashing or confirmation. A reset backup contains
the bytes the user authorized the command to replace.

After a write that changes definition bytes, report that the new bytes select
a new base on the next `build` or `start`. Explain that an existing workspace
machine may require explicit stale replacement. Keep base generation,
workspace reconciliation, and stale replacement under the existing lifecycle
commands. Retain the existing machine-creation policy revision.

## Acceptance criteria

| ID | Required observable result | Verification |
| --- | --- | --- |
| AC-01 | Exact embedded bytes for every harness are current. Verified historical bytes select the recorded harness. Unlisted comment or line-ending edits are unknown. Identical historical bytes are deduplicated. | Compare fixture digests with the embedded templates and recorded release sources. Include bytes shipped in multiple releases and a current template whose bytes were shipped before. |
| AC-02 | `build` and `start` warn once for a recognized historical file and use the original selected bytes. Current and unknown files produce no template warning. | Run both commands against the three digest classifications with the test adapter. Compare selected bytes and base identity with the expected independently computed inputs. Check that the suggested command targets the same file, including a path containing spaces. |
| AC-03 | Both commands honor `start` selection precedence and path semantics. Missing and unreadable selections fail without creating a new definition or falling back. | Exercise repository and home defaults, an optional workspace, a bare `--smolfile` name, an explicit relative path, `BASE_SMOLFILE`, and missing and unreadable selections. Verify the selected path and the bytes of other candidates. |
| AC-04 | `update-config` replaces a historical file with the current template for the matched harness. A current match succeeds without a write. An unknown file is refused without a write. | Compare bytes, write effects, and exit results for all three cases. Repeat update on the newly current file. Run without a SmolVM executable. |
| AC-05 | Reset requires a valid explicit harness and interactive approval. It allows a harness switch and a reset of a file with an unusable marker. Cancellation and non-interactive input leave the file and directory contents unchanged. | Exercise CLI parsing and interactive confirmation with affirmative input, Enter, negative input, and EOF. Run with piped affirmative input and verify refusal. Check the path and harness names shown before confirmation. |
| AC-06 | A confirmed reset writes the chosen template and preserves exact original bytes in a uniquely named sibling backup. Backup failure or a detected concurrent change prevents replacement. A failed replacement leaves the definition complete and reports the backup path if a backup was published. | Run confirmed resets with a preexisting backup name. Compare all backup bytes and exercise backup, recheck, and replacement failures. Verify that other files remain intact. |
| AC-07 | Configuration commands work offline without SmolVM or machine mutation. Subsequent lifecycle commands use the resulting definition and existing stale-machine behavior. | Run both commands with an empty `PATH`. Use the test adapter to verify new base selection for changed bytes and stale handling for a workspace with an existing managed machine. Check `create-config` still refuses an existing destination. |
| AC-08 | Operating guidance describes selection, warnings, update refusal, reset confirmation and recovery, and lifecycle effects. Both package entries carry the same minor version bump. | Review command help, `RUST-APPLICATION.md`, `Cargo.toml`, and `Cargo.lock`. |
| AC-09 | All seven independent Rust checks pass after implementation. | Run the commands in [AGENTS.md](../AGENTS.md) and record each exit result and tested revision. |

## Implementation and validation

Update command help and the operating reference during implementation. Bump the
minor version in `Cargo.toml` and the matching `smolsandbox` entry in
`Cargo.lock` from the implementation baseline. Adding this specification
leaves the software version unchanged.

Record validation in `FEATURES/feature-0023-validation.md`. Include each
acceptance result, the historical release evidence and gaps, the tested source
revision, and the host and toolchain. Run all seven Rust checks listed in
[AGENTS.md](../AGENTS.md). Append observations and pending native or real guest
checks to [Feature 0010 validation](feature-0010-validation.md) and preserve
earlier observations and source revisions. Mark Feature 0023 `Implemented`
after every mandatory criterion passes.
