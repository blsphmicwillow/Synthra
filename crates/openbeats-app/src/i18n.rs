//! Translations, exported from `src/i18n/locales` (kept equal by
//! `src/lib/gpuiParity.test.ts`). Keys are the English strings, so a missing
//! translation falls back to English, as `translate()` does in the web app.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Debug, Deserialize)]
pub struct Language {
    pub code: String,
    pub name: String,
}

const SOURCES: &[(&str, &str)] = &[
    ("de", include_str!("../assets/i18n/de.json")),
    ("es", include_str!("../assets/i18n/es.json")),
    ("fr", include_str!("../assets/i18n/fr.json")),
    ("it", include_str!("../assets/i18n/it.json")),
    ("ja", include_str!("../assets/i18n/ja.json")),
    ("ko", include_str!("../assets/i18n/ko.json")),
    ("nl", include_str!("../assets/i18n/nl.json")),
    ("pl", include_str!("../assets/i18n/pl.json")),
    ("pt-BR", include_str!("../assets/i18n/pt-BR.json")),
    ("pt-PT", include_str!("../assets/i18n/pt-PT.json")),
    ("ru", include_str!("../assets/i18n/ru.json")),
    ("tr", include_str!("../assets/i18n/tr.json")),
    ("zh-CN", include_str!("../assets/i18n/zh-CN.json")),
];

/// Strings only the GPUI app uses, translated by hand (the rest come from
/// the web app's dictionaries).
const GPUI_SOURCES: &[(&str, &str)] = &[
    ("de", include_str!("../assets/i18n-gpui/de.json")),
    ("es", include_str!("../assets/i18n-gpui/es.json")),
    ("fr", include_str!("../assets/i18n-gpui/fr.json")),
    ("it", include_str!("../assets/i18n-gpui/it.json")),
    ("ja", include_str!("../assets/i18n-gpui/ja.json")),
    ("ko", include_str!("../assets/i18n-gpui/ko.json")),
    ("nl", include_str!("../assets/i18n-gpui/nl.json")),
    ("pl", include_str!("../assets/i18n-gpui/pl.json")),
    ("pt-BR", include_str!("../assets/i18n-gpui/pt-BR.json")),
    ("pt-PT", include_str!("../assets/i18n-gpui/pt-PT.json")),
    ("ru", include_str!("../assets/i18n-gpui/ru.json")),
    ("tr", include_str!("../assets/i18n-gpui/tr.json")),
    ("zh-CN", include_str!("../assets/i18n-gpui/zh-CN.json")),
];

/// One language's strings, parsed the first time that language is used:
/// English needs none, and a session in one language never parses the others.
fn dictionary(language: &str) -> Option<&'static HashMap<String, String>> {
    static DICTS: [OnceLock<HashMap<String, String>>; SOURCES.len()] =
        [const { OnceLock::new() }; SOURCES.len()];
    let index = SOURCES.iter().position(|(code, _)| *code == language)?;
    Some(DICTS[index].get_or_init(|| {
        let mut dict: HashMap<String, String> =
            serde_json::from_str(SOURCES[index].1).expect("locale parses");
        if let Some((_, json)) = GPUI_SOURCES.iter().find(|(code, _)| *code == language) {
            let extra: HashMap<String, String> =
                serde_json::from_str(json).expect("gpui locale parses");
            dict.extend(extra);
        }
        dict.shrink_to_fit();
        dict
    }))
}

/// True when every language has a translation for `key`.
pub fn translated_everywhere(key: &str) -> bool {
    SOURCES
        .iter()
        .all(|(code, _)| dictionary(code).is_some_and(|d| d.contains_key(key)))
}

pub fn languages() -> &'static [Language] {
    static LANGS: OnceLock<Vec<Language>> = OnceLock::new();
    LANGS.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/i18n/languages.json"))
            .expect("languages parse")
    })
}

/// The text for `key` in `language`, or `key` itself.
pub fn t<'a>(language: &str, key: &'a str) -> std::borrow::Cow<'a, str> {
    // Dictionaries live for the whole run, so a translation is borrowed,
    // not copied, on every lookup.
    match dictionary(language).and_then(|d| d.get(key)) {
        Some(text) => std::borrow::Cow::Borrowed(text.as_str()),
        None => std::borrow::Cow::Borrowed(key),
    }
}

/// `t` for a key that lives for the whole run: no copy at all, which is
/// what the interface calls on every frame.
pub fn t_static(language: &str, key: &'static str) -> &'static str {
    dictionary(language)
        .and_then(|d| d.get(key))
        .map_or(key, String::as_str)
}

/// `t` with `{name}` placeholders filled from `vars`; unknown names stay.
pub fn tf(language: &str, key: &str, vars: &[(&str, String)]) -> String {
    let text = t(language, key);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_ref();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close)
                if after[..close]
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_') =>
            {
                let name = &after[..close];
                match vars.iter().find(|(n, _)| *n == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_english_and_fills_placeholders() {
        assert_eq!(t("en", "Play"), "Play");
        assert_eq!(t("de", "no such key"), "no such key");
        assert_eq!(languages().len(), SOURCES.len() + 1);
        assert_eq!(
            tf(
                "en",
                "{a} and {b} {c}",
                &[("a", "1".into()), ("b", "2".into())]
            ),
            "1 and 2 {c}"
        );
        for (code, _) in SOURCES {
            assert!(!dictionary(code).unwrap().is_empty(), "{code} is empty");
        }
    }
}
