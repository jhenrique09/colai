//! `config.toml`: schema, defaults, migrations, validation and rule matching.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use colai_core::{Format, HtmlOptions, Sensitivity, WhatsappOptions};
use colai_platform::{Accelerator, ForegroundInfo};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Deserializer, Serialize};

/// Version of the file format. Bump it together with a step in [`MIGRATIONS`].
pub const CURRENT_SCHEMA: u32 = 1;

/// Default config written on first run (with comments explaining every option).
pub const DEFAULT_CONFIG_TOML: &str = include_str!("default_config.toml");

/// `migrate_vN(table)` turns a schema-N table into a schema-(N+1) one. Index 0 migrates
/// from 1 to 2, and so on.
type Migration = fn(toml::Table) -> Result<toml::Table, String>;
const MIGRATIONS: &[Migration] = &[];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema: u32,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub sensitivity: Sensitivity,
    #[serde(default)]
    pub notify: NotifyPolicy,
    #[serde(default = "yes")]
    pub launch_at_login: bool,
    #[serde(default)]
    pub shortcuts: Shortcuts,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub profiles: BTreeMap<String, Profile>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotifyPolicy {
    #[default]
    Every,
    FirstPerApp,
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shortcuts {
    /// Empty string = disabled.
    pub paste_raw: String,
    pub undo_last: String,
    pub toggle_pause: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Shortcuts {
            paste_raw: "CmdOrCtrl+Alt+Shift+V".into(),
            undo_last: "CmdOrCtrl+Alt+Z".into(),
            toggle_pause: "CmdOrCtrl+Alt+P".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(rename = "match")]
    pub matcher: Match,
    pub profile: String,
    #[serde(default)]
    pub always_convert: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Match {
    /// Accepts a string or a list in the file.
    #[serde(
        deserialize_with = "one_or_many",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub mac_bundle: Vec<String>,
    #[serde(
        deserialize_with = "one_or_many",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub process: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_contains: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_regex: Option<String>,
}

fn one_or_many<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::One(s) => vec![s],
        OneOrMany::Many(v) => v,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatKind {
    Html,
    Whatsapp,
    Plain,
    Passthrough,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub format: FormatKind,
    #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
    pub options: toml::Table,
    #[serde(default = "yes")]
    pub restore_clipboard: bool,
}

impl Profile {
    pub fn to_format(&self) -> Result<Format, String> {
        let opts = toml::Value::Table(self.options.clone());
        match self.format {
            FormatKind::Html => opts
                .try_into::<HtmlOptions>()
                .map(Format::Html)
                .map_err(|e| e.to_string()),
            FormatKind::Whatsapp => opts
                .try_into::<WhatsappOptions>()
                .map(Format::Whatsapp)
                .map_err(|e| e.to_string()),
            FormatKind::Plain | FormatKind::Passthrough if !self.options.is_empty() => {
                Err(format!("format {:?} takes no options", self.format))
            }
            FormatKind::Plain => Ok(Format::Plain),
            FormatKind::Passthrough => Ok(Format::Passthrough),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    Io(String),
    Parse(String),
    /// The file was written by a newer Colaí.
    NewerSchema(u32),
    Migration {
        from: u32,
        error: String,
    },
    Invalid(Vec<String>),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "could not read/write the config: {e}"),
            ConfigError::Parse(e) => write!(f, "invalid config: {e}"),
            ConfigError::NewerSchema(v) => {
                write!(
                    f,
                    "config schema {v} is newer than this Colaí supports ({CURRENT_SCHEMA})"
                )
            }
            ConfigError::Migration { from, error } => {
                write!(f, "could not migrate config from schema {from}: {error}")
            }
            ConfigError::Invalid(issues) => write!(f, "invalid config: {}", issues.join("; ")),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Default for Config {
    fn default() -> Self {
        Config::parse(DEFAULT_CONFIG_TOML).expect("the bundled default config is valid")
    }
}

impl Config {
    /// `~/Library/Application Support/Colai/config.toml`.
    pub fn default_path() -> Option<PathBuf> {
        #[allow(deprecated)]
        let home = std::env::home_dir()?;
        Some(home.join("Library/Application Support/Colai/config.toml"))
    }

    /// Parses, migrates and validates a config file's contents.
    pub fn parse(text: &str) -> Result<Config, ConfigError> {
        let table: toml::Table =
            toml::from_str(text).map_err(|e| ConfigError::Parse(e.to_string()))?;
        let table = migrate(table)?;
        let config: Config = toml::Value::Table(table)
            .try_into()
            .map_err(|e: toml::de::Error| ConfigError::Parse(e.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    /// Loads `path`, writing the default config there first if it doesn't exist. When a
    /// migration happens, the old file is kept as `config.toml.schema-N.bak`.
    pub fn load_or_create(path: &Path) -> Result<Config, ConfigError> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| ConfigError::Io(e.to_string()))?;
                }
                std::fs::write(path, DEFAULT_CONFIG_TOML)
                    .map_err(|e| ConfigError::Io(e.to_string()))?;
                DEFAULT_CONFIG_TOML.to_owned()
            }
            Err(e) => return Err(ConfigError::Io(e.to_string())),
        };
        let schema = schema_of(&text);
        let config = Config::parse(&text)?;
        if schema.is_some_and(|s| s < CURRENT_SCHEMA) {
            let backup = path.with_extension(format!("toml.schema-{}.bak", schema.unwrap_or(0)));
            std::fs::write(&backup, &text).map_err(|e| ConfigError::Io(e.to_string()))?;
            config.save(path)?;
        }
        Ok(config)
    }

    /// Writes the config (comments are not preserved).
    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        let text = toml::to_string_pretty(self).map_err(|e| ConfigError::Io(e.to_string()))?;
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, text).map_err(|e| ConfigError::Io(e.to_string()))?;
        std::fs::rename(&tmp, path).map_err(|e| ConfigError::Io(e.to_string()))
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        let mut issues = Vec::new();
        for (name, profile) in &self.profiles {
            if let Err(e) = profile.to_format() {
                issues.push(format!("profile \"{name}\": {e}"));
            }
        }
        for rule in &self.rules {
            let r = &rule.name;
            if !self.profiles.contains_key(&rule.profile) {
                issues.push(format!(
                    "rule \"{r}\": profile \"{}\" does not exist",
                    rule.profile
                ));
            }
            if rule.matcher.mac_bundle.is_empty() && rule.matcher.process.is_empty() {
                issues.push(format!("rule \"{r}\": match needs mac_bundle or process"));
            }
            if let Some(re) = &rule.matcher.title_regex
                && let Err(e) = RegexBuilder::new(re).size_limit(1 << 20).build()
            {
                issues.push(format!("rule \"{r}\": invalid title_regex: {e}"));
            }
        }
        for (name, value) in self.shortcut_list() {
            if !value.is_empty()
                && let Err(e) = value.parse::<Accelerator>()
            {
                issues.push(format!("shortcut {name}: {e}"));
            }
        }
        if issues.is_empty() {
            Ok(())
        } else {
            Err(ConfigError::Invalid(issues))
        }
    }

    pub(crate) fn shortcut_list(&self) -> [(&'static str, &str); 3] {
        [
            ("paste_raw", self.shortcuts.paste_raw.as_str()),
            ("undo_last", self.shortcuts.undo_last.as_str()),
            ("toggle_pause", self.shortcuts.toggle_pause.as_str()),
        ]
    }
}

fn schema_of(text: &str) -> Option<u32> {
    let table: toml::Table = toml::from_str(text).ok()?;
    table
        .get("schema")?
        .as_integer()
        .and_then(|v| u32::try_from(v).ok())
}

fn migrate(mut table: toml::Table) -> Result<toml::Table, ConfigError> {
    let mut schema = match table.get("schema") {
        None => 1,
        Some(v) => v
            .as_integer()
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v >= 1)
            .ok_or_else(|| ConfigError::Parse("schema must be a positive integer".into()))?,
    };
    if schema > CURRENT_SCHEMA {
        return Err(ConfigError::NewerSchema(schema));
    }
    while schema < CURRENT_SCHEMA {
        let step = MIGRATIONS[(schema - 1) as usize];
        table = step(table).map_err(|error| ConfigError::Migration {
            from: schema,
            error,
        })?;
        schema += 1;
    }
    table.insert(
        "schema".into(),
        toml::Value::Integer(i64::from(CURRENT_SCHEMA)),
    );
    Ok(table)
}

/// A rule ready for matching.
#[derive(Debug, Clone)]
pub struct CompiledRule {
    pub name: String,
    pub profile: String,
    pub format: Format,
    pub restore_clipboard: bool,
    pub always_convert: bool,
    bundles: Vec<String>,
    processes: Vec<String>,
    title_contains: Option<String>,
    title_regex: Option<Regex>,
}

impl CompiledRule {
    pub fn matches(&self, fg: &ForegroundInfo) -> bool {
        let app = fg
            .bundle_id
            .as_deref()
            .is_some_and(|b| self.bundles.iter().any(|x| x == b))
            || fg
                .name
                .as_deref()
                .is_some_and(|n| self.processes.iter().any(|p| *p == n.to_lowercase()));
        if !app {
            return false;
        }
        if self.title_contains.is_none() && self.title_regex.is_none() {
            return true;
        }
        let Some(title) = fg.title.as_deref() else {
            return false;
        };
        self.title_contains
            .as_ref()
            .is_none_or(|t| title.to_lowercase().contains(t.as_str()))
            && self
                .title_regex
                .as_ref()
                .is_none_or(|re| re.is_match(title))
    }
}

/// Enabled rules, in order, ready to match. Assumes a validated config.
pub fn compile_rules(config: &Config) -> Vec<CompiledRule> {
    config
        .rules
        .iter()
        .filter(|r| r.enabled)
        .filter_map(|r| {
            let profile = config.profiles.get(&r.profile)?;
            Some(CompiledRule {
                name: r.name.clone(),
                profile: r.profile.clone(),
                format: profile.to_format().ok()?,
                restore_clipboard: profile.restore_clipboard,
                always_convert: r.always_convert,
                bundles: r.matcher.mac_bundle.clone(),
                processes: r.matcher.process.iter().map(|p| p.to_lowercase()).collect(),
                title_contains: r.matcher.title_contains.as_ref().map(|t| t.to_lowercase()),
                title_regex: r
                    .matcher
                    .title_regex
                    .as_ref()
                    .and_then(|re| RegexBuilder::new(re).size_limit(1 << 20).build().ok()),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use colai_core::HeadingStyle;

    fn fg(bundle: &str, name: &str, title: Option<&str>) -> ForegroundInfo {
        ForegroundInfo {
            bundle_id: Some(bundle.into()),
            name: Some(name.into()),
            pid: 1,
            title: title.map(Into::into),
        }
    }

    fn rule_for(config: &Config, f: &ForegroundInfo) -> Option<String> {
        compile_rules(config)
            .into_iter()
            .find(|r| r.matches(f))
            .map(|r| r.name)
    }

    #[test]
    fn default_config_is_valid_and_has_presets() {
        let c = Config::default();
        assert_eq!(c.schema, CURRENT_SCHEMA);
        assert_eq!(c.sensitivity, Sensitivity::Medium);
        let names: Vec<_> = c.rules.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Teams",
                "WhatsApp",
                "WhatsApp Web",
                "Teams Web",
                "Outlook",
                "Slack"
            ]
        );
        let Format::Html(teams) = c.profiles["teams"].to_format().unwrap() else {
            panic!()
        };
        assert_eq!(teams.headings, HeadingStyle::Bold);
    }

    #[test]
    fn default_rules_match_validated_apps() {
        let c = Config::default();
        assert_eq!(
            rule_for(&c, &fg("com.microsoft.teams2", "Microsoft Teams", None)).as_deref(),
            Some("Teams")
        );
        assert_eq!(
            rule_for(&c, &fg("net.whatsapp.WhatsApp", "WhatsApp", None)).as_deref(),
            Some("WhatsApp")
        );
        let chrome = |t: &str| fg("com.google.Chrome", "Google Chrome", Some(t));
        assert_eq!(
            rule_for(&c, &chrome("(3) WhatsApp - Google Chrome")).as_deref(),
            Some("WhatsApp Web")
        );
        assert_eq!(
            rule_for(&c, &chrome("Chat | Microsoft Teams - Google Chrome")).as_deref(),
            Some("Teams Web")
        );
        assert_eq!(
            rule_for(&c, &chrome("Asaas - Criar Cobrança - Google Chrome")),
            None
        );
        assert_eq!(
            rule_for(&c, &fg("com.google.Chrome", "Google Chrome", None)),
            None
        );
        // Disabled until validated.
        assert_eq!(
            rule_for(&c, &fg("com.microsoft.Outlook", "Microsoft Outlook", None)),
            None
        );
    }

    #[test]
    fn process_name_and_regex_matching() {
        let c = Config::parse(
            r#"
            schema = 1
            [[rules]]
            name = "Notes"
            match = { process = "notes", title_regex = "^Proj(eto)? \\d+$" }
            profile = "p"
            [profiles.p]
            format = "plain"
            "#,
        )
        .unwrap();
        assert_eq!(
            rule_for(&c, &fg("com.apple.Notes", "Notes", Some("Projeto 42"))).as_deref(),
            Some("Notes")
        );
        assert_eq!(
            rule_for(&c, &fg("com.apple.Notes", "Notes", Some("Outro"))),
            None
        );
    }

    #[test]
    fn validation_collects_every_issue() {
        let err = Config::parse(
            r#"
            schema = 1
            [shortcuts]
            paste_raw = "V"
            [[rules]]
            name = "A"
            match = { title_regex = "(" }
            profile = "missing"
            [profiles.p]
            format = "html"
            options = { headings = "huge" }
            "#,
        )
        .unwrap_err();
        let ConfigError::Invalid(issues) = err else {
            panic!("{err:?}")
        };
        assert_eq!(issues.len(), 5, "{issues:#?}");
    }

    #[test]
    fn unknown_keys_are_rejected() {
        assert!(matches!(
            Config::parse("schema = 1\nsensitivty = \"low\""),
            Err(ConfigError::Parse(_))
        ));
        let err = Config::parse(
            "schema = 1\n[profiles.p]\nformat = \"html\"\noptions = { heading = \"bold\" }",
        )
        .unwrap_err();
        assert!(matches!(err, ConfigError::Invalid(_)), "{err:?}");
    }

    #[test]
    fn schema_handling() {
        assert_eq!(Config::parse("").unwrap().schema, CURRENT_SCHEMA);
        assert_eq!(
            Config::parse("schema = 99"),
            Err(ConfigError::NewerSchema(99))
        );
        assert!(matches!(
            Config::parse("schema = 0"),
            Err(ConfigError::Parse(_))
        ));
    }

    #[test]
    fn save_and_reload_round_trip() {
        let dir = std::env::temp_dir().join(format!("colai-test-{}", std::process::id()));
        let path = dir.join("config.toml");
        let _ = std::fs::remove_dir_all(&dir);
        let created = Config::load_or_create(&path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG_TOML);
        created.save(&path).unwrap();
        assert_eq!(Config::load_or_create(&path).unwrap(), created);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
