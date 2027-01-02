//! Fluent localization catalogs for the `fiches` TUI only.
//!
//! `fiches-core`, `fiches-cli`, `fiches-mcp`, and `bibsource` must not depend
//! on this crate.

use i18n_embed::LanguageLoader;
use i18n_embed::{fluent::FluentLanguageLoader, unic_langid::LanguageIdentifier};
#[doc(hidden)]
pub use i18n_embed_fl::fl as __fl;
use rust_embed::RustEmbed;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Catalogs;

/// Runtime language preference for the TUI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum LanguageChoice {
    Auto = 0,
    English = 1,
    French = 2,
}

impl LanguageChoice {
    pub const ALL: [Self; 3] = [Self::Auto, Self::English, Self::French];

    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::English,
            2 => Self::French,
            _ => Self::Auto,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::English,
            Self::English => Self::French,
            Self::French => Self::Auto,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Auto => Self::French,
            Self::English => Self::Auto,
            Self::French => Self::English,
        }
    }
}

/// Build a loader configured for terminal rendering.
///
/// Disabling bidi isolate marks prevents invisible `\u{2068}` / `\u{2069}`
/// characters from breaking Ratatui column widths, cursor alignment, or
/// copy-pasted `citekey`s and file paths.
pub fn loader_for(requested: &[LanguageIdentifier]) -> FluentLanguageLoader {
    let loader = i18n_embed::fluent::fluent_language_loader!();
    i18n_embed::select(&loader, &Catalogs, requested).expect("embedded Fluent catalogs are valid");
    loader.set_use_isolating(false);
    loader
}

static ACTIVE_CHOICE: AtomicU8 = AtomicU8::new(LanguageChoice::Auto as u8);
static LOADER_AUTO: OnceLock<FluentLanguageLoader> = OnceLock::new();
static LOADER_EN: OnceLock<FluentLanguageLoader> = OnceLock::new();
static LOADER_FR: OnceLock<FluentLanguageLoader> = OnceLock::new();

/// Initialize the shared process-wide `Auto` loader once. Subsequent calls
/// return the loader selected by the first call.
pub fn initialize(requested: &[LanguageIdentifier]) -> &'static FluentLanguageLoader {
    LOADER_AUTO.get_or_init(|| loader_for(requested))
}

/// Switch the active TUI language immediately without restarting.
pub fn set_language(choice: LanguageChoice) {
    ACTIVE_CHOICE.store(choice as u8, Ordering::Relaxed);
}

pub fn language_choice() -> LanguageChoice {
    LanguageChoice::from_u8(ACTIVE_CHOICE.load(Ordering::Relaxed))
}

pub fn loader() -> &'static FluentLanguageLoader {
    match language_choice() {
        LanguageChoice::English => {
            LOADER_EN.get_or_init(|| loader_for(&["en".parse().expect("valid en locale")]))
        }
        LanguageChoice::French => {
            LOADER_FR.get_or_init(|| loader_for(&["fr".parse().expect("valid fr locale")]))
        }
        LanguageChoice::Auto => LOADER_AUTO.get_or_init(|| {
            #[cfg(any(test, feature = "test-support"))]
            let requested = vec!["en".parse().expect("valid test locale")];
            #[cfg(not(any(test, feature = "test-support")))]
            let requested = i18n_embed::DesktopLanguageRequester::requested_languages();
            loader_for(&requested)
        }),
    }
}

pub fn language() -> String {
    loader().current_language().to_string()
}

/// Compile-time checked message lookup against the English fallback catalog.
#[macro_export]
macro_rules! tr {
    ($id:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::__fl!($crate::loader(), $id $(, $name = ($value))*)
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_syntax::{ast, parser};
    use std::collections::{BTreeMap, BTreeSet, HashMap};

    fn requested(languages: &[&str]) -> FluentLanguageLoader {
        loader_for(
            &languages
                .iter()
                .map(|s| s.parse().unwrap())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn negotiates_system_preferences_and_falls_back_to_english() {
        for (languages, expected, label) in [
            (vec!["en-US"], "en", "Library"),
            (vec!["fr-CA"], "fr", "Bibliothèque"),
            (vec!["de-DE", "en-GB", "fr"], "en", "Library"),
            (vec!["de-DE"], "en", "Library"),
            (vec![], "en", "Library"),
        ] {
            let loader = requested(&languages);
            assert_eq!(loader.current_language().to_string(), expected);
            assert_eq!(loader.get("tab-library"), label);
        }
    }

    #[test]
    fn isolating_marks_are_disabled_for_terminal_output() {
        for language in ["en", "fr"] {
            let loader = requested(&[language]);
            let rendered = loader.get_args(
                "status-healthy",
                HashMap::from([("entries", 3), ("projects", 1)]),
            );
            assert!(
                !rendered.contains('\u{2068}') && !rendered.contains('\u{2069}'),
                "unexpected bidi isolate in {language}: {rendered:?}"
            );
            assert!(rendered.contains('3'));
            assert!(rendered.contains('1'));
        }
    }

    #[test]
    fn missing_french_message_falls_back_to_english_without_changing_language() {
        use i18n_embed::I18nAssets;
        use std::borrow::Cow;

        struct PartialCatalogs;
        impl I18nAssets for PartialCatalogs {
            fn get_files(&self, path: &str) -> Vec<Cow<'_, [u8]>> {
                if path == "fr/fiches.ftl" {
                    vec![Cow::Borrowed(b"tab-library = Biblioth\xc3\xa8que")]
                } else {
                    Catalogs.get_files(path)
                }
            }
            fn filenames_iter(&self) -> Box<dyn Iterator<Item = String> + '_> {
                Catalogs.filenames_iter()
            }
        }

        let loader = i18n_embed::fluent::fluent_language_loader!();
        i18n_embed::select(&loader, &PartialCatalogs, &["fr".parse().unwrap()]).unwrap();
        loader.set_use_isolating(false);
        assert_eq!(loader.get("tab-library"), "Bibliothèque");
        assert_eq!(loader.get("tab-projects"), "Projects");
        assert_eq!(loader.current_language().to_string(), "fr");
    }

    #[test]
    fn plural_rules_and_unicode_parameters_work() {
        let fr = requested(&["fr"]);
        assert_eq!(
            fr.get_args("label-mappings", HashMap::from([("count", 0)])),
            "Aucune correspondance"
        );
        assert_eq!(
            fr.get_args("label-mappings", HashMap::from([("count", 1)])),
            "1 correspondance"
        );
        assert_eq!(
            fr.get_args("label-mappings", HashMap::from([("count", 2)])),
            "2 correspondances"
        );

        let en = requested(&["en"]);
        assert_eq!(
            en.get_args("label-mappings", HashMap::from([("count", 1)])),
            "1 mapping"
        );
        assert_eq!(
            en.get_args("label-mappings", HashMap::from([("count", 3)])),
            "3 mappings"
        );
    }

    #[test]
    fn catalogs_have_identical_keys_and_parameters() {
        let french = include_str!("../i18n/fr/fiches.ftl");
        let english = include_str!("../i18n/en/fiches.ftl");
        assert_eq!(catalog_contract(french), catalog_contract(english));
    }

    fn variables<'a>(pattern: &ast::Pattern<&'a str>, found: &mut BTreeSet<&'a str>) {
        for element in &pattern.elements {
            if let ast::PatternElement::Placeable { expression } = element {
                expression_variables(expression, found);
            }
        }
    }

    fn expression_variables<'a>(
        expression: &ast::Expression<&'a str>,
        found: &mut BTreeSet<&'a str>,
    ) {
        match expression {
            ast::Expression::Inline(inline) => inline_variables(inline, found),
            ast::Expression::Select { selector, variants } => {
                inline_variables(selector, found);
                for variant in variants {
                    variables(&variant.value, found);
                }
            }
        }
    }

    fn inline_variables<'a>(
        inline: &ast::InlineExpression<&'a str>,
        found: &mut BTreeSet<&'a str>,
    ) {
        match inline {
            ast::InlineExpression::VariableReference { id } => {
                found.insert(id.name);
            }
            ast::InlineExpression::Placeable { expression } => {
                expression_variables(expression, found);
            }
            ast::InlineExpression::FunctionReference { arguments, .. }
            | ast::InlineExpression::TermReference {
                arguments: Some(arguments),
                ..
            } => {
                for argument in &arguments.positional {
                    inline_variables(argument, found);
                }
                for argument in &arguments.named {
                    inline_variables(&argument.value, found);
                }
            }
            _ => {}
        }
    }

    fn catalog_contract(source: &str) -> BTreeMap<String, BTreeSet<&str>> {
        let resource = parser::parse(source).expect("valid Fluent syntax");
        let mut contract = BTreeMap::new();
        for entry in resource.body {
            let (id, value, attributes) = match entry {
                ast::Entry::Message(message) => (
                    message.id.name.to_owned(),
                    message.value,
                    message.attributes,
                ),
                ast::Entry::Term(term) => (
                    format!("-{}", term.id.name),
                    Some(term.value),
                    term.attributes,
                ),
                _ => continue,
            };
            if let Some(value) = value {
                let mut found = BTreeSet::new();
                variables(&value, &mut found);
                assert!(
                    contract.insert(id.clone(), found).is_none(),
                    "duplicate key: {id}"
                );
            }
            for attribute in attributes {
                let key = format!("{id}.{}", attribute.id.name);
                let mut found = BTreeSet::new();
                variables(&attribute.value, &mut found);
                assert!(
                    contract.insert(key.clone(), found).is_none(),
                    "duplicate attribute: {key}"
                );
            }
        }
        contract
    }
}
