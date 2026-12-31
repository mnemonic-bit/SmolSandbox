# Bug 0013 — Netavark cannot execute `nft` during T3 Code startup

## Reported behavior

Reported on 2026-12-31 when starting `smolsbx` for T3 Code. The terminal showed:

```text
Error: netavark: nftables error: unable to execute nft: No such file or directory (os error 2)
```

Expected behavior is for a fresh T3 Code workspace to provision successfully,
start the guest web server, and print a pairing URL. The report supplied one
terminal line. The exact invocation, exit status, selected definition, host
platform, and installed `smolsbx` and SmolVM versions are unknown. The source
analysis used `smolsandbox 0.18.1` at `da7f4dea0a94e914e31165090932a0de17cb9864`.

## Source analysis

The error says Netavark could not launch the `nft` executable. The leading
explanation is a missing `nftables` package in the guest. The T3 Code definition
starts from `debian:trixie-slim` and installs Podman with
`--no-install-recommends`. Debian's Podman package depends on Netavark, which
only recommends `nftables`. The definition does not explicitly install that
package. Debian provides the executable at `/usr/sbin/nft`. The nonroot T3 Code
launcher also sets `PATH=/usr/local/bin:/usr/bin:/bin`. If Netavark inherits
that `PATH` when a command runs from the browser terminal, an installed `nft`
may still be undiscoverable. Check package presence and lookup in the failing
process's environment. [Guest package list](../templates/t3code.smlbx#L92) ·
[Launcher environment](../templates/t3code.smlbx#L302) ·
[Debian Podman](https://packages.debian.org/trixie/podman) ·
[Debian Netavark](https://packages.debian.org/trixie/netavark) ·
[Debian `nft` file list](https://packages.debian.org/trixie/amd64/nftables/filelist)

On a fresh workspace, `start` can prepare a base before launching T3 Code.
`Lifecycle::ensure_base` starts the builder with the selected definition before
packing the artifact. The guest initialization runs the nested `docker run`
smoke command as root and later as `smolsbx`. These are two places the error
could occur. The excerpt does not identify which process or stage emitted it.
The other four profiles also install Podman without recommended packages and
run a nested container smoke command. Whether they fail under the same runtime
conditions remains unverified. [Base preparation](../src/lifecycle.rs#L341) ·
[Root smoke](../templates/t3code.smlbx#L219) ·
[Nonroot smoke](../templates/t3code.smlbx#L418)

## Upstream T3 Code prerequisites

Compared the guest definition with the GitHub documentation and manifests at
the pinned T3 Code release `v0.1.18`. The documented headless startup path
uses `t3 serve`. The reviewed upstream requirements do not list Podman or
`nftables`. The nested container smoke commands come from SmolSandbox.
[T3 Code release](https://github.com/pingdotgg/t3code/releases/tag/v0.1.18) ·
[Pinned install guide](https://github.com/pingdotgg/t3code/blob/v0.1.18/docs/user/install.md#requirements)

| Prerequisite | Comparison with the guest definition |
| --- | --- |
| Server executable and Node.js | The guest installs the prebuilt Linux x86-64 or ARM64 archive. It also installs Node.js 26, which satisfies the server package's `>=24.10` range. The monorepo's exact Node.js and pnpm pins apply to building from source. [Server manifest](https://github.com/pingdotgg/t3code/blob/v0.1.18/apps/server/package.json#L118-L120) · [Monorepo manifest](https://github.com/pingdotgg/t3code/blob/v0.1.18/package.json#L76-L79) · [Guest release install](../templates/t3code.smlbx#L228) |
| Coding agent | The guest installs Codex CLI `0.171.0` and configures its persistent `CODEX_HOME`. Upstream requires one authenticated provider to start a thread. The server can start before sign-in. Verify device-code or API-key authentication and an actual Codex thread in the guest. [Pinned install guide](https://github.com/pingdotgg/t3code/blob/v0.1.18/docs/user/install.md#requirements) · [Pinned Codex guide](https://github.com/pingdotgg/t3code/blob/v0.1.18/docs/user/providers-codex.md) · [Guest Codex install](../templates/t3code.smlbx#L146) |
| Git and GitHub | The guest installs `git` and `gh`. Git-backed features require a Git checkout. GitHub operations such as opening pull requests require authentication. [Pinned user guide](https://github.com/pingdotgg/t3code/blob/v0.1.18/docs/user/README.md#prerequisites-and-expectations) · [Guest GitHub CLI install](../templates/t3code.smlbx#L253) |
| Native terminal | The guest checks for the archive's `node-pty` binary and probes PTY allocation with Python. Feature 0024 records that neither archive had a compiled `spawn-helper`. Verify opening a browser terminal, running a command, and receiving output through the actual T3 Code server on both guest architectures. Whether any native component is missing remains open. [Feature 0024 validation](../FEATURES/feature-0024-validation.md#upstream-artifacts) |

Two other guest networking dependencies warrant focused checks. Debian's
Netavark also recommends `aardvark-dns`, which supplies name resolution on
DNS-enabled Podman networks. Debian's Podman recommends `passt`, which
supplies `pasta`, the default rootless network helper in Podman 5. The template
explicitly installs `slirp4netns` and does not explicitly select it for the
rootless smoke test. Verify DNS between Compose services by service name and
record which rootless helper the guest actually selects. Neither candidate
explains the reported failure to execute `nft`.
[Debian Netavark](https://packages.debian.org/trixie/netavark) ·
[Debian Podman](https://packages.debian.org/trixie/podman) ·
[Debian `passt` file list](https://packages.debian.org/trixie/amd64/passt/filelist) ·
[Podman networking guide](https://docs.podman.io/en/v5.5.2/markdown/podman-network.1.html)

## Reproduction and verification

Use a new definition path and a disposable project on a host with SmolVM,
virtualization support, and a free port 3773. Try `start` first to exercise
initial provisioning. If the error occurs, run `build` separately with the
same definition and project to see whether provisioning alone emits it.

```sh
smolsbx create-config --harness t3code --smolfile ./t3code-repro.smlbx
smolsbx --verbose start --smolfile ./t3code-repro.smlbx --port 3773 /path/to/disposable-project
smolsbx --verbose build --smolfile ./t3code-repro.smlbx /path/to/disposable-project
```

Record the failing step, the host platform and versions, and the relevant
guest output with credentials and pairing URLs redacted. In the environment
that launches Podman, compare `dpkg-query -W nftables` and `command -v nft`
with `/usr/sbin/nft --version`. If the builder emits the error, compare two
fresh builds with identical definitions apart from explicitly installing
`nftables` in one copy. If the executable exists and only the command lookup
fails, verify the `PATH` used by Netavark before retrying.

After correcting the confirmed cause, verify both existing nested Podman
smoke commands print `nested-podman-via-docker-ok` in a fresh guest. Verify
`start` prints a loopback pairing URL, a paired browser can run a terminal
command, and an authenticated Codex thread completes a turn. Record the
Compose DNS and rootless network checks separately.

| Check | Result | Evidence |
| --- | --- | --- |
| Offline definition generation | `passed` | The local `smolsbx 0.18.1` executable generated a T3 Code definition byte-for-byte identical to `templates/t3code.smlbx`. |
| Reproduction of the reported Netavark error | `not_run` | A disposable `start` selected the T3 Code definition and exited `1` at SmolVM discovery. The investigation environment has no SmolVM executable or `/dev/kvm`. |
| Proposed correction and real guest checks | `not_run` | The report records the suspected cause and verification steps. Guest tests require a compatible SmolVM host. |
