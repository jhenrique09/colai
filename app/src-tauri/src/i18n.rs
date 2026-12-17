//! Strings for the Rust side (menu bar, notifications), from `locales/<lang>/*.ftl`.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;

use colai_engine::config::Language;
use fluent_templates::fluent_bundle::FluentValue;
use fluent_templates::{LanguageIdentifier, Loader};

fluent_templates::static_loader! {
    static LOCALES = {
        locales: "../../locales",
        fallback_language: "en",
        // No bidi isolation marks around arguments: menu items and notifications are
        // plain text and the marks would show up as stray characters in some places.
        customise: |bundle| bundle.set_use_isolating(false),
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    PtBr,
    En,
}

impl Lang {
    /// Resolves `auto` from the system locale.
    pub fn resolve(setting: Language) -> Lang {
        match setting {
            Language::PtBr => Lang::PtBr,
            Language::En => Lang::En,
            Language::Auto => match sys_locale::get_locale() {
                Some(l) if l.to_ascii_lowercase().starts_with("pt") => Lang::PtBr,
                _ => Lang::En,
            },
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Lang::PtBr => "pt-BR",
            Lang::En => "en",
        }
    }

    fn id(self) -> LanguageIdentifier {
        self.tag().parse().expect("valid language tag")
    }
}

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(Lang::En) };
}

pub fn set_lang(lang: Lang) {
    CURRENT.with(|c| c.set(lang));
}

pub fn lang() -> Lang {
    CURRENT.with(|c| c.get())
}

pub fn t(key: &str) -> String {
    LOCALES.lookup(&lang().id(), key)
}

pub fn t_args(key: &str, args: &[(&'static str, String)]) -> String {
    let args: HashMap<Cow<'static, str>, FluentValue> = args
        .iter()
        .map(|(k, v)| (Cow::Borrowed(*k), FluentValue::from(v.clone())))
        .collect();
    LOCALES.lookup_with_args(&lang().id(), key, &args)
}
