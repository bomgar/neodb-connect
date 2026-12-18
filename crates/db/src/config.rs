//! The `connection.toml` schema: parsing, validation and writing.
//!
//! Parsing goes through a permissive serde layer ([`RawConfig`]) and is then
//! validated into [`ConnectionConfig`], so errors can be specific (e.g. a literal
//! password gets a hint instead of a generic type error). Writing updates an
//! existing document with `toml_edit`, keeping the user's comments.

use serde::{Deserialize, Serialize};
use std::fmt;
use toml_edit::{DocumentMut, InlineTable, Item, value};

/// Default PostgreSQL port.
pub const DEFAULT_PORT: u16 = 5432;

/// A validated connection id: the connection's directory name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ConnectionId(String);

impl ConnectionId {
    /// Validates `raw`: letters, digits, `-`, `_`, `.`; not empty, not starting
    /// with `.`, at most 64 characters.
    ///
    /// # Errors
    ///
    /// Describes why `raw` is not a valid id.
    pub fn new(raw: &str) -> Result<Self, String> {
        if raw.is_empty() {
            return Err("the connection id must not be empty".into());
        }
        if raw.len() > 64 {
            return Err("the connection id must be at most 64 characters".into());
        }
        if raw.starts_with('.') {
            return Err("the connection id must not start with '.'".into());
        }
        if let Some(bad) = raw
            .chars()
            .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
        {
            return Err(format!(
                "the connection id may only contain letters, digits, '-', '_' and '.', not {bad:?}"
            ));
        }
        Ok(Self(raw.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ConnectionId {
    type Error = String;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(&value)
    }
}

impl From<ConnectionId> for String {
    fn from(id: ConnectionId) -> Self {
        id.0
    }
}

/// TLS usage for PostgreSQL, with libpq's meaning (no certificate verification).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SslMode {
    Disable,
    #[default]
    Prefer,
    Require,
}

impl SslMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Disable => "disable",
            Self::Prefer => "prefer",
            Self::Require => "require",
        }
    }
}

/// Where a connection's password comes from. Never the TOML itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "var")]
pub enum PasswordSource {
    /// The OS keychain / secret service.
    #[default]
    Keyring,
    /// No password (e.g. trust or peer authentication).
    None,
    /// An environment variable of the app process.
    Env(String),
    /// Asked for in the app when needed and kept in memory until it quits.
    Prompt,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PostgresConfig {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub ssl_mode: SslMode,
    pub password: PasswordSource,
    /// Schema searched first for unqualified names (`search_path`), set from the
    /// tree. Not managed by the connection dialog: saving the dialog keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_schema: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SqliteConfig {
    /// Database file: absolute, `~/…`, or relative to the connection directory.
    pub path: String,
}

/// Engine-specific settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "engine")]
pub enum Engine {
    Postgres(PostgresConfig),
    Sqlite(SqliteConfig),
}

impl Engine {
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Postgres(_) => "postgres",
            Self::Sqlite(_) => "sqlite",
        }
    }
}

/// A validated `connection.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionConfig {
    /// Display name; the id is shown when absent.
    pub name: Option<String>,
    pub engine: Engine,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RawPassword {
    Keyword(String),
    Env { env: String },
}

// One struct per engine, deserialized directly from the text (not through an
// internally tagged enum) so errors keep their position in the file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPostgres {
    #[allow(dead_code)] // Checked before; present so the key is allowed.
    engine: String,
    name: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    database: Option<String>,
    user: Option<String>,
    ssl_mode: Option<SslMode>,
    password: Option<RawPassword>,
    default_schema: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSqlite {
    #[allow(dead_code)] // Checked before; present so the key is allowed.
    engine: String,
    name: Option<String>,
    path: Option<String>,
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

fn password(raw: Option<RawPassword>) -> Result<PasswordSource, String> {
    match raw {
        None => Ok(PasswordSource::Keyring),
        Some(RawPassword::Keyword(k)) if k == "keyring" => Ok(PasswordSource::Keyring),
        Some(RawPassword::Keyword(k)) if k == "none" => Ok(PasswordSource::None),
        Some(RawPassword::Keyword(k)) if k == "prompt" => Ok(PasswordSource::Prompt),
        Some(RawPassword::Keyword(_)) => Err(
            "`password` must be \"keyring\", \"prompt\", \"none\" or { env = \"VAR\" }; \
             passwords are never stored in connection.toml (use the keychain, an environment \
             variable, or let the app ask)"
                .into(),
        ),
        Some(RawPassword::Env { env }) => non_empty(Some(env))
            .map(PasswordSource::Env)
            .ok_or_else(|| "`password = { env = ... }` needs a variable name".into()),
    }
}

/// One-line description of a TOML error, with the line it refers to.
fn describe_toml_error(text: &str, err: &toml::de::Error) -> String {
    let message = err.message().trim();
    let Some(span) = err.span() else {
        return message.to_owned();
    };
    let start = span.start.min(text.len());
    let line_no = text[..start].matches('\n').count() + 1;
    let line = text.lines().nth(line_no - 1).unwrap_or_default().trim();
    if line.is_empty() {
        format!("line {line_no}: {message}")
    } else {
        format!("line {line_no} (`{line}`): {message}")
    }
}

/// Parses and validates `connection.toml` contents.
///
/// # Errors
///
/// A readable description of the first problem found.
pub fn parse(text: &str) -> Result<ConnectionConfig, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| describe_toml_error(text, &e))?;
    let engine = match table.get("engine") {
        None => return Err("`engine` is required (\"postgres\" or \"sqlite\")".into()),
        Some(toml::Value::String(engine)) => engine.as_str(),
        Some(_) => return Err("`engine` must be a string (\"postgres\" or \"sqlite\")".into()),
    };
    match engine {
        "postgres" => {
            let raw: RawPostgres =
                toml::from_str(text).map_err(|e| describe_toml_error(text, &e))?;
            let user = non_empty(raw.user).ok_or("`user` is required for postgres")?;
            Ok(ConnectionConfig {
                name: non_empty(raw.name),
                engine: Engine::Postgres(PostgresConfig {
                    host: non_empty(raw.host).unwrap_or_else(|| "localhost".into()),
                    port: raw.port.unwrap_or(DEFAULT_PORT),
                    database: non_empty(raw.database).unwrap_or_else(|| user.clone()),
                    user,
                    ssl_mode: raw.ssl_mode.unwrap_or_default(),
                    password: password(raw.password)?,
                    default_schema: non_empty(raw.default_schema),
                }),
            })
        }
        "sqlite" => {
            let raw: RawSqlite = toml::from_str(text).map_err(|e| describe_toml_error(text, &e))?;
            Ok(ConnectionConfig {
                name: non_empty(raw.name),
                engine: Engine::Sqlite(SqliteConfig {
                    path: non_empty(raw.path).ok_or("`path` is required for sqlite")?,
                }),
            })
        }
        other => Err(format!(
            "unknown engine {other:?}; supported are \"postgres\" and \"sqlite\""
        )),
    }
}

const POSTGRES_KEYS: [&str; 6] = ["host", "port", "database", "user", "ssl_mode", "password"];
const SQLITE_KEYS: [&str; 1] = ["path"];

fn password_item(source: &PasswordSource) -> Item {
    match source {
        PasswordSource::Keyring => value("keyring"),
        PasswordSource::None => value("none"),
        PasswordSource::Prompt => value("prompt"),
        PasswordSource::Env(var) => {
            let mut table = InlineTable::new();
            table.insert("env", var.as_str().into());
            value(table)
        }
    }
}

/// Writes `config` into `doc`, keeping comments and unrelated formatting.
pub fn update_document(doc: &mut DocumentMut, config: &ConnectionConfig) {
    match &config.name {
        Some(name) => doc["name"] = value(name.as_str()),
        None => {
            doc.remove("name");
        }
    }
    doc["engine"] = value(config.engine.name());
    match &config.engine {
        Engine::Postgres(pg) => {
            for key in SQLITE_KEYS {
                doc.remove(key);
            }
            doc["host"] = value(pg.host.as_str());
            doc["port"] = value(i64::from(pg.port));
            doc["database"] = value(pg.database.as_str());
            doc["user"] = value(pg.user.as_str());
            doc["ssl_mode"] = value(pg.ssl_mode.as_str());
            doc["password"] = password_item(&pg.password);
        }
        Engine::Sqlite(sqlite) => {
            for key in POSTGRES_KEYS {
                doc.remove(key);
            }
            doc["path"] = value(sqlite.path.as_str());
        }
    }
}

/// Sets or removes `default_schema` in existing file contents, keeping comments.
///
/// # Errors
///
/// `existing` is not valid TOML.
pub fn set_default_schema(existing: &str, schema: Option<&str>) -> Result<String, String> {
    let mut doc = existing.parse::<DocumentMut>().map_err(|e| e.to_string())?;
    match schema {
        Some(schema) => doc["default_schema"] = value(schema),
        None => {
            doc.remove("default_schema");
        }
    }
    Ok(doc.to_string())
}

/// Serializes `config` into a new `connection.toml`.
#[must_use]
pub fn to_toml(config: &ConnectionConfig) -> String {
    let mut doc = DocumentMut::new();
    update_document(&mut doc, config);
    doc.to_string()
}

/// Applies `config` to existing file contents, keeping the user's comments. Falls
/// back to a fresh document if `existing` is not valid TOML.
#[must_use]
pub fn update_toml(existing: &str, config: &ConnectionConfig) -> String {
    let mut doc = existing
        .parse::<DocumentMut>()
        .unwrap_or_else(|_| DocumentMut::new());
    update_document(&mut doc, config);
    doc.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_schema_is_read_set_and_kept_by_dialog_saves() {
        let text = "# my db\nengine = \"postgres\"\nuser = \"me\"\ndefault_schema = \" shop \"\n";
        let Engine::Postgres(pg) = parse(text).unwrap().engine else {
            panic!("postgres expected");
        };
        assert_eq!(pg.default_schema.as_deref(), Some("shop"));
        // Saving from the dialog (which does not know the key) keeps it.
        let mut from_dialog = parse(text).unwrap();
        if let Engine::Postgres(pg) = &mut from_dialog.engine {
            pg.default_schema = None;
            pg.host = "db".into();
        }
        let saved = update_toml(text, &from_dialog);
        assert!(saved.contains("default_schema = \" shop \""), "{saved}");
        assert!(saved.contains("host = \"db\""), "{saved}");
        // Setting and clearing it keeps comments.
        let set = set_default_schema(text, Some("sales")).unwrap();
        assert!(set.starts_with("# my db\n"), "{set}");
        assert!(set.contains("default_schema = \"sales\""), "{set}");
        let cleared = set_default_schema(&set, None).unwrap();
        assert!(!cleared.contains("default_schema"), "{cleared}");
        assert!(set_default_schema("engine = [", Some("x")).is_err());
        // Empty means unset.
        let Engine::Postgres(pg) =
            parse("engine = \"postgres\"\nuser = \"me\"\ndefault_schema = \"\"")
                .unwrap()
                .engine
        else {
            panic!()
        };
        assert_eq!(pg.default_schema, None);
    }

    fn pg(text: &str) -> PostgresConfig {
        match parse(text).unwrap().engine {
            Engine::Postgres(pg) => pg,
            Engine::Sqlite(_) => panic!("expected postgres"),
        }
    }

    #[test]
    fn ids_are_validated() {
        for ok in ["local", "prod-db", "a.b_c", "X1"] {
            assert_eq!(ConnectionId::new(ok).unwrap().as_str(), ok);
        }
        for (bad, why) in [
            ("", "empty"),
            (".hidden", "start"),
            ("a/b", "'/'"),
            ("a b", "' '"),
            ("ü", "'ü'"),
        ] {
            let err = ConnectionId::new(bad).unwrap_err();
            assert!(err.contains(why), "{bad:?}: {err}");
        }
        assert!(
            ConnectionId::new(&"x".repeat(65))
                .unwrap_err()
                .contains("64")
        );
        assert_eq!(ConnectionId::new("db").unwrap().to_string(), "db");
    }

    #[test]
    fn postgres_with_all_fields() {
        let config = parse(
            r#"
            name = "Local"
            engine = "postgres"
            host = "db.example.com"
            port = 6543
            database = "app"
            user = "me"
            ssl_mode = "require"
            password = { env = "PGPASS" }
            "#,
        )
        .unwrap();
        assert_eq!(config.name.as_deref(), Some("Local"));
        assert_eq!(
            config.engine,
            Engine::Postgres(PostgresConfig {
                host: "db.example.com".into(),
                port: 6543,
                database: "app".into(),
                user: "me".into(),
                ssl_mode: SslMode::Require,
                password: PasswordSource::Env("PGPASS".into()),
                default_schema: None,
            })
        );
    }

    #[test]
    fn postgres_defaults() {
        let pg = pg("engine = \"postgres\"\nuser = \"me\"");
        assert_eq!(pg.host, "localhost");
        assert_eq!(pg.port, DEFAULT_PORT);
        assert_eq!(pg.database, "me");
        assert_eq!(pg.ssl_mode, SslMode::Prefer);
        assert_eq!(pg.password, PasswordSource::Keyring);
    }

    #[test]
    fn password_sources() {
        let with = |p: &str| {
            pg(&format!(
                "engine = \"postgres\"\nuser = \"u\"\npassword = {p}"
            ))
        };
        assert_eq!(with("\"keyring\"").password, PasswordSource::Keyring);
        assert_eq!(with("\"none\"").password, PasswordSource::None);
        assert_eq!(with("\"prompt\"").password, PasswordSource::Prompt);
        let literal = parse("engine = \"postgres\"\nuser = \"u\"\npassword = \"hunter2\"");
        assert!(literal.unwrap_err().contains("never stored"));
        let empty_env = parse("engine = \"postgres\"\nuser = \"u\"\npassword = { env = \" \" }");
        assert!(empty_env.unwrap_err().contains("variable name"));
    }

    #[test]
    fn sqlite() {
        let config = parse("engine = \"sqlite\"\npath = \"app.db\"").unwrap();
        assert_eq!(config.name, None);
        assert_eq!(
            config.engine,
            Engine::Sqlite(SqliteConfig {
                path: "app.db".into()
            })
        );
    }

    #[test]
    fn readable_errors() {
        let cases = [
            ("engine = \"postgres\"", "`user` is required"),
            ("engine = \"sqlite\"", "`path` is required"),
            ("engine = \"oracle\"", "unknown engine \"oracle\""),
            ("user = \"me\"", "`engine` is required"),
            ("engine = 1", "`engine` must be a string"),
            ("engine = \"sqlite\"\npath = \"a\"\nhots = \"x\"", "hots"),
            ("engine = \"postgres\"\nuser = \"u\"\nport = 99999", "port"),
            (
                "engine = \"postgres\"\nuser = \"u\"\nssl_mode = \"maybe\"",
                "maybe",
            ),
            ("engine = [", ""),
        ];
        for (text, expected) in cases {
            let err = parse(text).unwrap_err();
            assert!(err.contains(expected), "{text:?}: {err}");
        }
    }

    #[test]
    fn errors_point_at_the_line() {
        let err = parse("engine = \"postgres\"\nuser = \"u\"\nport = 99999").unwrap_err();
        assert!(err.starts_with("line 3 (`port = 99999`): "), "{err}");
    }

    #[test]
    fn round_trips_through_toml() {
        let configs = [
            parse("engine = \"postgres\"\nuser = \"u\"\npassword = { env = \"P\" }").unwrap(),
            parse("name = \"N\"\nengine = \"postgres\"\nuser = \"u\"\npassword = \"none\"")
                .unwrap(),
            parse("engine = \"sqlite\"\npath = \"~/x.db\"").unwrap(),
            parse("engine = \"postgres\"\nuser = \"u\"\npassword = \"prompt\"").unwrap(),
        ];
        for config in configs {
            let text = to_toml(&config);
            assert_eq!(parse(&text).unwrap(), config, "{text}");
        }
    }

    #[test]
    fn update_keeps_comments_and_drops_other_engine_keys() {
        let existing =
            "# my prod database\nname = \"Old\" # trailing\nengine = \"sqlite\"\npath = \"a.db\"\n";
        let config = ConnectionConfig {
            name: Some("New".into()),
            engine: Engine::Postgres(PostgresConfig {
                host: "h".into(),
                port: 5432,
                database: "d".into(),
                user: "u".into(),
                ssl_mode: SslMode::Disable,
                password: PasswordSource::Keyring,
                default_schema: None,
            }),
        };
        let updated = update_toml(existing, &config);
        assert!(updated.contains("# my prod database"), "{updated}");
        assert!(updated.contains("name = \"New\""), "{updated}");
        assert!(!updated.contains("path"), "{updated}");
        assert_eq!(parse(&updated).unwrap(), config);

        let unnamed = ConnectionConfig {
            name: None,
            ..config
        };
        let updated = update_toml(&updated, &unnamed);
        assert!(!updated.contains("name ="), "{updated}");
        // Invalid existing TOML is replaced.
        assert_eq!(
            parse(&update_toml("engine = [", &unnamed)).unwrap(),
            unnamed
        );
    }

    #[test]
    fn serializes_for_frontend() {
        let config =
            parse("engine = \"postgres\"\nuser = \"u\"\npassword = { env = \"P\" }").unwrap();
        let json = serde_json::to_value(&config).unwrap();
        assert_eq!(json["engine"]["engine"], "postgres");
        assert_eq!(json["engine"]["sslMode"], "prefer");
        assert_eq!(
            json["engine"]["password"],
            serde_json::json!({"kind": "env", "var": "P"})
        );
        let back: ConnectionConfig = serde_json::from_value(json).unwrap();
        assert_eq!(back, config);
        let id: ConnectionId = serde_json::from_str("\"abc\"").unwrap();
        assert_eq!(String::from(id), "abc");
        assert!(serde_json::from_str::<ConnectionId>("\"a/b\"").is_err());
    }
}
