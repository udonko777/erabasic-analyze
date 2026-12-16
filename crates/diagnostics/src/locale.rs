//! The languages diagnostic messages can be shown in.

/// A language of diagnostic messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Locale {
    /// English, the fallback for any other language.
    #[default]
    En,
    /// Japanese.
    Ja,
    /// Simplified Chinese.
    ///
    /// Nobody checks the quality of these messages: they may read unnaturally
    /// or be wrong.
    ZhCn,
}

impl Locale {
    pub const ALL: [Self; 3] = [Self::En, Self::Ja, Self::ZhCn];

    /// The tag of this locale, as VS Code spells it.
    pub fn tag(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ja => "ja",
            Self::ZhCn => "zh-cn",
        }
    }

    /// The locale for a language tag such as `ja`, `ja-JP` (BCP 47, as LSP
    /// clients send it) or `ja_JP.UTF-8` (POSIX, as in `LANG`), ignoring case.
    ///
    /// `None` for a language without messages of its own. Traditional Chinese
    /// (`zh-TW`, `zh-HK`, `zh-Hant`) is one of them: it is not shown in
    /// Simplified Chinese.
    pub fn from_tag(tag: &str) -> Option<Self> {
        // Drop a POSIX `.codeset` or `@modifier`.
        let tag = tag.split(['.', '@']).next().unwrap_or_default();
        let lower = tag.to_ascii_lowercase();
        let mut subtags = lower.split(['-', '_']);
        match subtags.next()? {
            "en" => Some(Self::En),
            "ja" => Some(Self::Ja),
            "zh" => match subtags.next() {
                None | Some("cn" | "sg" | "hans") => Some(Self::ZhCn),
                Some(_) => None,
            },
            _ => None,
        }
    }

    /// The locale of the environment, from the first of `LC_ALL`,
    /// `LC_MESSAGES` and `LANG` that is set and not empty, as POSIX picks it.
    /// English if that language has no messages of its own or none is set.
    pub fn from_env() -> Self {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|var| std::env::var(var).ok())
            .find(|value| !value.is_empty())
            .and_then(|tag| Self::from_tag(&tag))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_tag() {
        for (tag, locale) in [
            ("en", Some(Locale::En)),
            ("en-US", Some(Locale::En)),
            ("ja", Some(Locale::Ja)),
            ("ja-JP", Some(Locale::Ja)),
            ("ja_JP.UTF-8", Some(Locale::Ja)),
            ("zh-cn", Some(Locale::ZhCn)),
            ("zh_CN.UTF-8", Some(Locale::ZhCn)),
            ("zh-Hans-CN", Some(Locale::ZhCn)),
            ("zh", Some(Locale::ZhCn)),
            ("zh-tw", None),
            ("zh-Hant", None),
            ("ko", None),
            ("C", None),
            ("", None),
        ] {
            assert_eq!(Locale::from_tag(tag), locale, "{tag}");
        }
    }

    #[test]
    fn tag_round_trips() {
        for locale in Locale::ALL {
            assert_eq!(Locale::from_tag(locale.tag()), Some(locale));
        }
    }
}
