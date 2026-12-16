//! Integration tests against a real PostgreSQL server. They run only when
//! `NEODB_TEST_POSTGRES_URL` is set, e.g.
//! `postgres://postgres:secret@localhost:5432/postgres` (CI provides one). The server
//! must require passwords for TCP connections (e.g. start the official image with
//! `POSTGRES_INITDB_ARGS=--auth-host=scram-sha-256`).

use neodb_db::config::{PasswordSource, PostgresConfig, SslMode};
use neodb_db::driver::{Column, ConnectTarget, Relation, RelationKind, Session, test_connection};
use std::str::FromStr;

fn target() -> Option<(PostgresConfig, Option<String>)> {
    let url = std::env::var("NEODB_TEST_POSTGRES_URL").ok()?;
    let pg = tokio_postgres::Config::from_str(&url).expect("valid NEODB_TEST_POSTGRES_URL");
    let host = match pg.get_hosts().first() {
        Some(tokio_postgres::config::Host::Tcp(host)) => host.clone(),
        _ => "localhost".into(),
    };
    let password = pg
        .get_password()
        .map(|p| String::from_utf8_lossy(p).into_owned());
    let config = PostgresConfig {
        host,
        port: pg.get_ports().first().copied().unwrap_or(5432),
        database: pg.get_dbname().unwrap_or("postgres").to_owned(),
        user: pg.get_user().unwrap_or("postgres").to_owned(),
        ssl_mode: SslMode::Prefer,
        password: PasswordSource::Keyring,
    };
    Some((config, password))
}

macro_rules! require_postgres {
    () => {
        match target() {
            Some(t) => t,
            None => {
                eprintln!("skipped: NEODB_TEST_POSTGRES_URL is not set");
                return;
            }
        }
    };
}

#[tokio::test]
async fn reads_metadata() {
    let (config, password) = require_postgres!();
    let target = ConnectTarget::Postgres { config, password };
    let schema = format!("neodb_test_{}", std::process::id());
    let session = Session::connect(&target).await.unwrap();
    // Set up through a second, raw connection-less path: the driver has no
    // execute API yet (Epic 04), so use tokio-postgres directly.
    let ConnectTarget::Postgres { config, password } = &target else {
        unreachable!()
    };
    let mut raw = tokio_postgres::Config::new();
    raw.host(&config.host)
        .port(config.port)
        .dbname(&config.database)
        .user(&config.user);
    if let Some(p) = password {
        raw.password(p);
    }
    let (client, conn) = raw.connect(tokio_postgres::NoTls).await.unwrap();
    tokio::spawn(conn);
    client
        .batch_execute(&format!(
            "drop schema if exists {schema} cascade;
             create schema {schema};
             create table {schema}.users (id bigint primary key, name text not null, note varchar(20));
             create view {schema}.active as select id from {schema}.users;"
        ))
        .await
        .unwrap();

    assert!(
        session
            .server_version()
            .await
            .unwrap()
            .starts_with("PostgreSQL ")
    );
    let schemas = session.schemas().await.unwrap();
    assert!(schemas.contains(&schema), "{schemas:?}");
    assert!(
        !schemas
            .iter()
            .any(|s| s.starts_with("pg_") || s == "information_schema")
    );
    assert_eq!(
        session.relations(&schema).await.unwrap(),
        vec![
            Relation {
                name: "active".into(),
                kind: RelationKind::View
            },
            Relation {
                name: "users".into(),
                kind: RelationKind::Table
            },
        ]
    );
    assert_eq!(
        session.columns(&schema, "users").await.unwrap(),
        vec![
            Column {
                name: "id".into(),
                data_type: "bigint".into(),
                nullable: false,
                primary_key: true
            },
            Column {
                name: "name".into(),
                data_type: "text".into(),
                nullable: false,
                primary_key: false
            },
            Column {
                name: "note".into(),
                data_type: "character varying(20)".into(),
                nullable: true,
                primary_key: false
            },
        ]
    );
    session.close().await;
    client
        .batch_execute(&format!("drop schema {schema} cascade"))
        .await
        .unwrap();
}

#[tokio::test]
async fn wrong_password_is_explained() {
    let (config, _) = require_postgres!();
    let target = ConnectTarget::Postgres {
        config,
        password: Some("definitely-wrong".into()),
    };
    let err = test_connection(&target).await.unwrap_err();
    assert!(err.0.contains("password authentication failed"), "{err}");
}

#[tokio::test]
async fn test_connection_reports_version() {
    let (config, password) = require_postgres!();
    let version = test_connection(&ConnectTarget::Postgres { config, password })
        .await
        .unwrap();
    assert!(version.starts_with("PostgreSQL "), "{version}");
}
