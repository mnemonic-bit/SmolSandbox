# Feature 0023 template release evidence

`src/template_history.rs` records 14 distinct SHA-256 digests for the five
harnesses. Each verified Linux and macOS release executable embeds LF
template bytes. Each verified Windows release executable embeds CRLF
template bytes. Recognition compares the entire file with the current
embedded templates first, so a digest in this record can still be current.

## Verified digests

| Harness | Line endings | SHA-256 | Releases with these bytes |
| --- | --- | --- | --- |
| `claude` | LF | `4feaf28a5c58dcb94885ee8855bac4ae54d6542110a06818c745e7e732bad06f` | [`v0.11.0`][v0.11.0], [`v0.11.2`][v0.11.2], [`v0.13.0`][v0.13.0], [`v0.15.0`][v0.15.0], [`v0.16.0`][v0.16.0], [`v0.16.3`][v0.16.3] |
| `claude` | CRLF | `7daddf2b7c4e6a3607e0b93327f6ab301f901cd6fd2f44480722df7ec089d51a` | [`v0.11.2`][v0.11.2], [`v0.13.0`][v0.13.0], [`v0.15.0`][v0.15.0], [`v0.16.0`][v0.16.0], [`v0.16.3`][v0.16.3] |
| `codex` | LF | `555c0968909e87c15810a1aaed1a6a5ca0a23a66d4f37715758b3f006da5d1cb` | [`v0.11.0`][v0.11.0], [`v0.11.2`][v0.11.2] |
| `codex` | CRLF | `db5dc8e2e414c776899e134839f8446795894dba41ef855cc01bb7273a2bfd61` | [`v0.11.2`][v0.11.2] |
| `codex` | LF | `47361b95176cb9dc55483958cc3be875fab83713e87cec338150fbfc39649e70` | [`v0.13.0`][v0.13.0], [`v0.15.0`][v0.15.0] |
| `codex` | CRLF | `b945a7ba57ff8de1e2ac2f04c467b91658d1f11bdce2dffa08a1be0c323c25ad` | [`v0.13.0`][v0.13.0], [`v0.15.0`][v0.15.0] |
| `codex` | LF | `b0fbeb983bae1dd624e6070ed99a130c28a0b26070c363713b46a6689dea6cfd` | [`v0.16.0`][v0.16.0], [`v0.16.3`][v0.16.3] |
| `codex` | CRLF | `2600ab40285bcb69f4883efddec71fbbfc367fd1ca46cc8ebe0a4986bc1fa8c1` | [`v0.16.0`][v0.16.0], [`v0.16.3`][v0.16.3] |
| `hermes` | LF | `9395ffdfeb732ee88f5264988a403211b6b70bcdf91057a9cf932c2e8f9657db` | [`v0.11.0`][v0.11.0], [`v0.11.2`][v0.11.2], [`v0.13.0`][v0.13.0], [`v0.15.0`][v0.15.0], [`v0.16.0`][v0.16.0], [`v0.16.3`][v0.16.3] |
| `hermes` | CRLF | `2db58fc808c36f9a9ac0f7ea8bd1eb1d70dc532fa7f33ea6f183296e838860bd` | [`v0.11.2`][v0.11.2], [`v0.13.0`][v0.13.0], [`v0.15.0`][v0.15.0], [`v0.16.0`][v0.16.0], [`v0.16.3`][v0.16.3] |
| `opencode` | LF | `093c954746cc07e86873e3503d244e9de84931908c08fd491af84e80b60b5afe` | [`v0.11.0`][v0.11.0], [`v0.11.2`][v0.11.2], [`v0.13.0`][v0.13.0], [`v0.15.0`][v0.15.0], [`v0.16.0`][v0.16.0], [`v0.16.3`][v0.16.3] |
| `opencode` | CRLF | `bc3e7ece94d2f02d096473cdc637b78fd6582d3f1621af129ab076e2887c149c` | [`v0.11.2`][v0.11.2], [`v0.13.0`][v0.13.0], [`v0.15.0`][v0.15.0], [`v0.16.0`][v0.16.0], [`v0.16.3`][v0.16.3] |

## Verification

The release inventory came from the [GitHub Releases API][release-api].
For each of the 23 binary assets, verification downloaded the ZIP and
confirmed that its SHA-256 matched the API digest. Verification read
the executable entry and matched the complete bytes of each of the four
templates. For each harness, the candidate sequences were the tagged Git
blob and the blob with every LF replaced by CRLF. Exactly one candidate
matched per harness and executable. The matched sequence supplied the
digest above. All tagged source blobs used in the comparison contained LF.

The release source for each binary asset is the commit named by its release
tag.

| Release | Source commit |
| --- | --- |
| [`v0.11.2`][v0.11.2] | `18d81d8e4a6ff51b115086b93ca892bf62b783ec` |
| [`v0.13.0`][v0.13.0] | `9bde98d0c0b8be5f84a71dc2b94df41f46559dd8` |
| [`v0.15.0`][v0.15.0] | `4873b6e2f9833b8bc6a88e97dbff4eb068a6f979` |
| [`v0.16.0`][v0.16.0] | `a5392e8e92969a11414c2ec1e55fe558908cae8f` |
| [`v0.16.3`][v0.16.3] | `8222224b57b1f9fae54d5e35d6371c16c045a541` |

The ZIPs below can be downloaded from their respective release pages.

| Release | Binary target | GitHub asset ID | ZIP SHA-256 |
| --- | --- | --- | --- |
| [`v0.11.2`][v0.11.2] | `aarch64-apple-darwin` | `776054171` | `3f31517363f3158d03133096479d68aa5a222de9fe0b4f234451c46ef2847dcc` |
| [`v0.11.2`][v0.11.2] | `aarch64-unknown-linux-gnu` | `776054110` | `2944ab6c47f222713e234587af5497ccd96886763c05df1d18c94b5b44e154df` |
| [`v0.11.2`][v0.11.2] | `x86_64-pc-windows-msvc` | `776054261` | `4fc421d1a65c26b36f77e16b61dfbef8997592252bfd13708d33b317ad927cad` |
| [`v0.11.2`][v0.11.2] | `x86_64-unknown-linux-gnu` | `776054005` | `3c7287a72ebb5f31109a346d671c408217d0813c4a747aa59dcd8a842a6d0913` |
| [`v0.13.0`][v0.13.0] | `aarch64-apple-darwin` | `778769279` | `e438eb83cd04b1f5ad94202da0c7bed66c19e9d498133c1150b4a2ffd1f12f5d` |
| [`v0.13.0`][v0.13.0] | `aarch64-unknown-linux-gnu` | `778769222` | `4b5d633452e282dd934aba2e2a5fff36016de988569bfa8cd6c9e9493a48e90d` |
| [`v0.13.0`][v0.13.0] | `x86_64-pc-windows-msvc` | `778769354` | `ef51293a29802aa4fffaedb99dc034104baf46d2c602c90460475bb6c5fe5263` |
| [`v0.13.0`][v0.13.0] | `x86_64-unknown-linux-gnu` | `778769158` | `803559adc2d0f531f9df84cab381b52b777bc4b1b0d3ef1bfc9f9350ca3d652d` |
| [`v0.15.0`][v0.15.0] | `aarch64-apple-darwin` | `780852938` | `e054bfb55d196191a076afc80883ae8cd92c2426782be9a9fa0859a7d58485eb` |
| [`v0.15.0`][v0.15.0] | `aarch64-pc-windows-msvc` | `780853080` | `2c4509f610d497b5a3bb45bac48f99cbe738c78379185c3e2fb6fd3336013804` |
| [`v0.15.0`][v0.15.0] | `aarch64-unknown-linux-gnu` | `780852880` | `4ae42d9fd4a5d71a6f2f186ffda7fb58d4fefca094b7c4d97ca32bd9aa8e3782` |
| [`v0.15.0`][v0.15.0] | `x86_64-pc-windows-msvc` | `780852984` | `b1f26a5fa82b7746f5d856f15fc4a70a9e5b06d710b05e122c1fd279c0d98b04` |
| [`v0.15.0`][v0.15.0] | `x86_64-unknown-linux-gnu` | `780852837` | `2b0f58e187b72ee77b2a15e8fd430e0bbdb48107fbf005276588ea4c273b2971` |
| [`v0.16.0`][v0.16.0] | `aarch64-apple-darwin` | `780942890` | `069a27a5c1aaecf64d8d9edf6b18d161b3a7bc9af279b1d30d9dd36c83506697` |
| [`v0.16.0`][v0.16.0] | `aarch64-pc-windows-msvc` | `780942977` | `090c1079ee7e5f5f774985b4aaceac07a8795258923ca2b9592ade1e39f99128` |
| [`v0.16.0`][v0.16.0] | `aarch64-unknown-linux-gnu` | `780942839` | `02c2cffa7f8df735b2b63432499b9115b2c653b312f5e1eb805f975821e36b7e` |
| [`v0.16.0`][v0.16.0] | `x86_64-pc-windows-msvc` | `780942934` | `96f373ea6c4e248b56045369ffbfcdb8edba61bb9e66cb57a228fc37ea78b741` |
| [`v0.16.0`][v0.16.0] | `x86_64-unknown-linux-gnu` | `780942793` | `9b1913e8938d5a74d9cc4203ba4ef3fc28f204d2b0a2a9231023d43c276f6716` |
| [`v0.16.3`][v0.16.3] | `aarch64-apple-darwin` | `792990969` | `596e50ece273da53a1ed18bd7587619d8755c014bd0b2cafaa034a479aabc9f9` |
| [`v0.16.3`][v0.16.3] | `aarch64-pc-windows-msvc` | `792991149` | `8726ec9ebe28f7e11cc16ec6678e9b48b170f2c85eca47e2fa8cd2cb998df4b8` |
| [`v0.16.3`][v0.16.3] | `aarch64-unknown-linux-gnu` | `792990896` | `330d7fe37888c20865532cd3e4dae836e6cd5123b10f67a8caa1f45abb62b68f` |
| [`v0.16.3`][v0.16.3] | `x86_64-pc-windows-msvc` | `792991042` | `23af0f388745a1adacf80db710dc4c48a863bd1b2ed8f2ad1c1f96160ff0a930` |
| [`v0.16.3`][v0.16.3] | `x86_64-unknown-linux-gnu` | `792990796` | `8ecb6bad4dcd6200df1ae133f9f3754b0d02024cd760eebb087e7af00ab12c95` |

The [`v0.11.0` source ZIP][source-zip] contains the same LF bytes as the Git
blobs at `b025321647c5c0bc2719bf12fbc3650a0156c6b4` for all four harnesses.
The GitHub release has no downloadable binary asset. Its binary template
bytes and release-build line endings are unverified. The verified source
ZIP digests already appear in the history from later binary releases.

The GitHub Releases API returned HTTP 404 for the `v0.16.1` and `v0.16.2`
release endpoints. Both tags exist and their four Git blobs match
`v0.16.0` and `v0.16.3`. Binary assets for those two tags are unavailable
through GitHub Releases.

GitHub Actions lists CI artifacts for all three tags. Anonymous requests for
artifact ZIPs `14704756239` from `v0.11.0`, `14954406883` from `v0.16.1`,
and `15048691316` from `v0.16.2` returned HTTP 401. The CI executable bytes
remain unverified.

`tests/data/template-history/codex-v0.11.2.smlbx` and
`tests/data/template-history/codex-v0.13.0.smlbx` contain the verified LF
bytes. The tests derive the verified CRLF variants by replacing each LF.
`v0.13.0` and `v0.15.0` published identical Codex bytes for each
line-ending format.

## v0.18.1 verification

The five [v0.18.1 release assets][v0.18.1] matched their SHA-256 values in
the [GitHub Releases API response][v0.18.1-api]. Each executable contained
exactly one line-ending variant of each template from
`da7f4dea0a94e914e31165090932a0de17cb9864`. Claude, Codex, Hermes, and
OpenCode matched the existing v0.16.3 digests. T3 Code added two digests.

| Harness | Release targets | Line endings | SHA-256 |
| --- | --- | --- | --- |
| `t3code` | Linux x86-64, Linux ARM64, macOS ARM64 | LF | `b9e290ab998d171bd033909ea8721ebf76290eea354587a070e49a25afc72074` |
| `t3code` | Windows x86-64, Windows ARM64 | CRLF | `b51004cb7efe11a728a2393a5c100ff6ab0c3546d607547e5a8b60c93600f157` |

## v0.18.2 T3 Code verification

For Bug 0014, the five v0.18.2 ZIP assets were downloaded from the
[v0.18.2 release](https://github.com/mnemonic-bit/SmolSandbox/releases/tag/v0.18.2).
Each ZIP matched its SHA-256 from the
[GitHub Releases API](https://api.github.com/repos/mnemonic-bit/SmolSandbox/releases/tags/v0.18.2).
Each executable contained exactly one line-ending variant of the T3 Code
template from `241285dc59ea7d56c43b16f990f4f08cd8ddf143`.

| Harness | Release targets | Line endings | SHA-256 |
| --- | --- | --- | --- |
| `t3code` | Linux x86-64, Linux ARM64, macOS ARM64 | LF | `a5d30852dfd0b5a5d77a2876619af889a99a0be717d5bfd260cba9f5121ef69b` |
| `t3code` | Windows x86-64, Windows ARM64 | CRLF | `37c5c99468fd4a7f17be91e4ccfae7cffb2dd2378b631099709a201bb939fb19` |

## Maintaining the history

When changing a shipped template, retain the outgoing digest for each
verified byte sequence, even if another release used the same bytes.
Check published executables for line-ending differences before adding a
digest from a source blob. Add release evidence to the existing row when
the bytes match a recorded digest. Run the template history tests to check
for conflicting harness associations and to confirm that the executable
recognizes the current embedded bytes for each harness.

[release-api]: https://api.github.com/repos/mnemonic-bit/SmolSandbox/releases
[source-zip]: https://api.github.com/repos/mnemonic-bit/SmolSandbox/zipball/v0.11.0
[v0.11.0]: https://github.com/mnemonic-bit/SmolSandbox/releases/tag/v0.11.0
[v0.11.2]: https://github.com/mnemonic-bit/SmolSandbox/releases/tag/v0.11.2
[v0.13.0]: https://github.com/mnemonic-bit/SmolSandbox/releases/tag/v0.13.0
[v0.15.0]: https://github.com/mnemonic-bit/SmolSandbox/releases/tag/v0.15.0
[v0.16.0]: https://github.com/mnemonic-bit/SmolSandbox/releases/tag/v0.16.0
[v0.16.3]: https://github.com/mnemonic-bit/SmolSandbox/releases/tag/v0.16.3
[v0.18.1]: https://github.com/mnemonic-bit/SmolSandbox/releases/tag/v0.18.1
[v0.18.1-api]: https://api.github.com/repos/mnemonic-bit/SmolSandbox/releases/tags/v0.18.1
