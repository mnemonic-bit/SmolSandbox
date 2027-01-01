use crate::{config::Profile, domain::hash_bytes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TemplateMatch {
    Current(Profile),
    Historical(Profile),
    Unknown,
}

const PROFILES: [Profile; 5] = [
    Profile::Claude,
    Profile::Codex,
    Profile::Hermes,
    Profile::OpenCode,
    Profile::T3Code,
];

// See FEATURES/feature-0023-template-history.md for each digest's release evidence.
const HISTORY: &[(Profile, &str)] = &[
    (
        Profile::Claude,
        "4feaf28a5c58dcb94885ee8855bac4ae54d6542110a06818c745e7e732bad06f",
    ),
    (
        Profile::Claude,
        "7daddf2b7c4e6a3607e0b93327f6ab301f901cd6fd2f44480722df7ec089d51a",
    ),
    (
        Profile::Codex,
        "555c0968909e87c15810a1aaed1a6a5ca0a23a66d4f37715758b3f006da5d1cb",
    ),
    (
        Profile::Codex,
        "db5dc8e2e414c776899e134839f8446795894dba41ef855cc01bb7273a2bfd61",
    ),
    (
        Profile::Codex,
        "47361b95176cb9dc55483958cc3be875fab83713e87cec338150fbfc39649e70",
    ),
    (
        Profile::Codex,
        "b945a7ba57ff8de1e2ac2f04c467b91658d1f11bdce2dffa08a1be0c323c25ad",
    ),
    (
        Profile::Codex,
        "b0fbeb983bae1dd624e6070ed99a130c28a0b26070c363713b46a6689dea6cfd",
    ),
    (
        Profile::Codex,
        "2600ab40285bcb69f4883efddec71fbbfc367fd1ca46cc8ebe0a4986bc1fa8c1",
    ),
    (
        Profile::Hermes,
        "9395ffdfeb732ee88f5264988a403211b6b70bcdf91057a9cf932c2e8f9657db",
    ),
    (
        Profile::Hermes,
        "2db58fc808c36f9a9ac0f7ea8bd1eb1d70dc532fa7f33ea6f183296e838860bd",
    ),
    (
        Profile::OpenCode,
        "093c954746cc07e86873e3503d244e9de84931908c08fd491af84e80b60b5afe",
    ),
    (
        Profile::OpenCode,
        "bc3e7ece94d2f02d096473cdc637b78fd6582d3f1621af129ab076e2887c149c",
    ),
    (
        Profile::T3Code,
        "b9e290ab998d171bd033909ea8721ebf76290eea354587a070e49a25afc72074",
    ),
    (
        Profile::T3Code,
        "b51004cb7efe11a728a2393a5c100ff6ab0c3546d607547e5a8b60c93600f157",
    ),
    (
        Profile::T3Code,
        "a5d30852dfd0b5a5d77a2876619af889a99a0be717d5bfd260cba9f5121ef69b",
    ),
    (
        Profile::T3Code,
        "37c5c99468fd4a7f17be91e4ccfae7cffb2dd2378b631099709a201bb939fb19",
    ),
];

pub(crate) fn classify(bytes: &[u8]) -> TemplateMatch {
    let digest = hash_bytes(bytes);
    if let Some(profile) = PROFILES
        .into_iter()
        .find(|profile| hash_bytes(profile.template().as_bytes()) == digest)
    {
        return TemplateMatch::Current(profile);
    }
    HISTORY
        .iter()
        .find(|(_, historical)| *historical == digest)
        .map_or(TemplateMatch::Unknown, |(profile, _)| {
            TemplateMatch::Historical(*profile)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn exact_embedded_templates_take_precedence_over_shipped_history() {
        for profile in PROFILES {
            let template = profile.template();
            assert_eq!(
                classify(template.as_bytes()),
                TemplateMatch::Current(profile)
            );

            let comment_edit = format!("# Additional comment\n{template}");
            assert_eq!(classify(comment_edit.as_bytes()), TemplateMatch::Unknown);

            let changed_ending = if template.contains("\r\n") {
                template.replacen("\r\n", "\n", 1)
            } else {
                template.replacen('\n', "\r\n", 1)
            };
            assert_eq!(classify(changed_ending.as_bytes()), TemplateMatch::Unknown);
        }
    }

    #[test]
    fn recognizes_verified_linux_and_windows_codex_releases() {
        // v0.13.0 and v0.15.0 shipped the same bytes in each line-ending format.
        for source in [
            include_str!("../tests/data/template-history/codex-v0.11.2.smlbx"),
            include_str!("../tests/data/template-history/codex-v0.13.0.smlbx"),
        ] {
            assert_eq!(
                classify(source.as_bytes()),
                TemplateMatch::Historical(Profile::Codex)
            );
            let windows = source.replace('\n', "\r\n");
            assert_eq!(
                classify(windows.as_bytes()),
                TemplateMatch::Historical(Profile::Codex)
            );
        }
    }

    #[test]
    fn every_digest_identifies_one_harness_and_history_has_no_duplicates() {
        let mut digests = BTreeMap::new();
        for (profile, digest) in HISTORY {
            assert_eq!(digest.len(), 64);
            assert!(digest.bytes().all(|byte| byte.is_ascii_hexdigit()));
            assert!(digests.insert(*digest, *profile).is_none());
        }
        let mut current = BTreeMap::new();
        for profile in PROFILES {
            let digest = hash_bytes(profile.template().as_bytes());
            assert!(current.insert(digest.clone(), profile).is_none());
            if let Some(previous) = digests.get(digest.as_str()) {
                assert_eq!(*previous, profile);
            }
        }
    }
}
