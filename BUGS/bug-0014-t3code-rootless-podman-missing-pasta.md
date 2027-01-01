# Bug 0014 — Missing `pasta` blocks T3 Code guest provisioning

## Reported behavior

Reported on 2027-01-01 for `smolsbx 0.18.2` with the T3 Code harness.
During the first build or start of the VM, `smolsbx --verbose` displayed
this error:

```text
Error: could not find pasta, the network namespace can't be configured: exec: "pasta": executable file not found in $PATH
```

Expected behavior is for a fresh T3 Code workspace to provision successfully,
pass its nested container smoke checks, start the web server and print a
pairing URL. The failure blocks initial use of the workspace. The exact
invocation, host platform, SmolVM version, selected definition bytes, exit
status and failing stage are unknown.

## Source analysis

The leading cause is a missing guest package, `passt`, which provides the
`pasta` executable at `/usr/bin/pasta`. Podman 5 uses `pasta` for rootless
container networking by default. Debian Trixie packages Podman 5.4.2 and
lists `passt` among its recommended dependencies. The T3 Code definition
uses `debian:trixie-slim` and installs Podman with `--no-install-recommends`.
The explicit package list includes `slirp4netns` and omits `passt`. The
presence of `slirp4netns` does not select it as the rootless networking
helper. [T3 Code package list](../templates/t3code.smlbx#L92) ·
[Debian Podman package](https://packages.debian.org/trixie/podman) ·
[Debian passt file list](https://packages.debian.org/trixie/amd64/passt/filelist) ·
[Podman networking documentation](https://docs.podman.io/en/v5.5.2/markdown/podman-network.1.html#pasta)

The reported message matches the error emitted by the containers/common
Pasta setup function when helper lookup fails. The nonroot T3 Code launcher
and provisioning smoke command already include `/usr/bin` in `PATH`. A
missing package is therefore more likely than a missing PATH entry.
Verify package presence and executable lookup in the failing environment.
[Upstream helper lookup](https://github.com/containers/common/blob/main/libnetwork/pasta/pasta_linux.go) ·
[Launcher environment](../templates/t3code.smlbx#L301) ·
[Nonroot smoke environment](../templates/t3code.smlbx#L418)

`Lifecycle::ensure_base` starts the builder using the selected definition
before packing the base artifact. Both `build` and an initial `start` can
enter this path. The T3 Code definition runs a nested `docker run` smoke
command as root, then runs the same command under the guest account
`smolsbx` in a `bash -euc` shell. The second command requests rootless
networking and is the most likely failing step. If it exits unsuccessfully,
provisioning can fail before the T3 Code server launches. The single log line
cannot establish whether this step or a different Podman invocation emitted
the error. [Base preparation](../src/lifecycle.rs#L341) ·
[Initial workspace preparation](../src/lifecycle.rs#L655) ·
[Root smoke](../templates/t3code.smlbx#L222) ·
[Nonroot smoke](../templates/t3code.smlbx#L451)

[Bug 0013](bug-0013-t3code-netavark-cannot-execute-nft.md) identified this
package omission as a separate rootless networking risk. Version 0.18.2
added `nftables` and corrected `/usr/sbin` lookup for that bug. The release
still omits `passt`. The other four templates also omit `passt`, but their
provisioning smoke commands run as root. The impact on their runtime
container use remains unverified.

## Reproduction

Use a new definition path and a disposable project on a compatible SmolVM
host with a free port 3773. Try `start` first to exercise initial provisioning.
If the failure occurs, try `build` with the same definition and project to
identify whether provisioning alone emits the error.

```sh
smolsbx create-config --harness t3code --smolfile ./t3code-repro.smlbx
smolsbx --verbose start --smolfile ./t3code-repro.smlbx --port 3773 /path/to/disposable-project
smolsbx --verbose build --smolfile ./t3code-repro.smlbx /path/to/disposable-project
```

Record the host platform, `smolsbx` and SmolVM versions, selected definition,
exit status and preceding guest output. Redact credentials and pairing URLs.
In the failing guest process environment, check `podman --version`,
`dpkg-query -W passt`, `command -v pasta` and the effective rootless network
configuration. Reproduce the nested `docker run` as `smolsbx` using the
storage configuration and environment of the provisioning smoke test.

## Proposed correction and acceptance criteria

Explicitly install `passt` in `templates/t3code.smlbx`. Verify that the
package supplies a working `pasta` executable under the guest `smolsbx`
account. Retain the default rootless network selection and exercise it
through the existing smoke command. As an alternative, explicitly selecting
`slirp4netns` in the guest container configuration would require verifying
all supported rootless network use with that helper.

- A fresh T3 Code definition includes the selected rootless network helper
  package. Add a template regression assertion for the package and verify
  executable lookup during guest provisioning.
- Both root and nonroot nested container smoke commands print
  `nested-podman-via-docker-ok` during a fresh build. The nonroot command
  uses the selected rootless network helper without a per-command override.
- A fresh `start` completes provisioning and prints a loopback pairing URL.
  A paired browser terminal runs a Docker-compatible container command as
  `smolsbx` with network access subject to the selected definition's policy.
- Verify DNS between Compose services by service name. The package simulation
  also omitted `aardvark-dns`, the recommended Netavark DNS component. Track
  a failure of that check independently if observed.
- For a software fix, update both Cargo version entries and verify template
  adoption. Preserve customized definitions. Users can adopt the corrected
  stock template with `update-config` or add `passt` to their customized
  definition. Changed definition bytes select a new base generation.
  [Template adoption](../RUST-APPLICATION.md#template-adoption)

## Investigation results

Source baseline is release `v0.18.2` at
`241285dc59ea7d56c43b16f990f4f08cd8ddf143`, verified against the checkout at
`0d6047f9e9306f2d5c5eabaf55c92bc101b97b8b`.

| Check | Result | Evidence |
| --- | --- | --- |
| Offline definition generation | `passed` | The local `smolsbx 0.18.2` release binary generated a definition byte-for-byte identical to `templates/t3code.smlbx`. |
| Debian package selection | `passed` | In a disposable `debian:trixie-slim` AMD64 container, `apt-get -s install --no-install-recommends` with the complete template package list selected Podman 5.4.2, `nftables` and `slirp4netns`. It omitted `passt`. Adding only `passt` to the same command selected `passt` version `0.0~git20250503.587980c-2+deb13u1`. Both simulations exited 0. |
| Exact failure in a real guest | `not_run` | No SmolVM executable or `/dev/kvm` is available in the investigation environment. The failing stage and rootless network configuration on the reported host remain unconfirmed. |
| Proposed correction and guest acceptance checks | `not_run` | Requires an updated definition and a compatible SmolVM host. |

The package simulation establishes the dependency omission. The real guest
failure and effectiveness of the proposed correction still require runtime
verification.
