//! The schema catalog of a connection: everything completion and hover need, loaded
//! in one go.

use super::RelationKind;
use serde::Serialize;

/// All schemas, relations, columns and functions of a connection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub schemas: Vec<SchemaCatalog>,
    pub functions: Vec<FunctionInfo>,
    /// Schemas searched for unqualified names, in order.
    pub search_path: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaCatalog {
    pub name: String,
    pub relations: Vec<RelationInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationInfo {
    pub name: String,
    pub kind: RelationKind,
    pub comment: Option<String>,
    pub columns: Vec<ColumnInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub primary_key: bool,
    pub default: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FunctionInfo {
    /// Empty for built-in functions without a schema (SQLite).
    pub schema: String,
    pub name: String,
    /// Argument list, e.g. `text, integer`.
    pub arguments: String,
    /// Result type, empty if unknown.
    pub result: String,
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

impl Catalog {
    /// A schema by name (case-insensitive).
    #[must_use]
    pub fn schema(&self, name: &str) -> Option<&SchemaCatalog> {
        self.schemas.iter().find(|s| same(&s.name, name))
    }

    /// A relation by optional schema and name: with a schema exactly there, without
    /// in the search path first, then anywhere.
    #[must_use]
    pub fn relation(&self, schema: Option<&str>, name: &str) -> Option<(&str, &RelationInfo)> {
        fn find<'a>(s: &'a SchemaCatalog, name: &str) -> Option<(&'a str, &'a RelationInfo)> {
            s.relations
                .iter()
                .find(|r| same(&r.name, name))
                .map(|r| (s.name.as_str(), r))
        }
        if let Some(schema) = schema {
            return self.schema(schema).and_then(|s| find(s, name));
        }
        self.search_path
            .iter()
            .filter_map(|p| self.schema(p))
            .chain(self.schemas.iter())
            .find_map(|s| find(s, name))
    }

    /// Relations visible without a schema (those in the search path).
    pub fn visible_relations(&self) -> impl Iterator<Item = (&str, &RelationInfo)> {
        self.search_path
            .iter()
            .filter_map(|p| self.schema(p))
            .flat_map(|s| s.relations.iter().map(move |r| (s.name.as_str(), r)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relation(name: &str) -> RelationInfo {
        RelationInfo {
            name: name.into(),
            kind: RelationKind::Table,
            comment: None,
            columns: Vec::new(),
        }
    }

    #[test]
    fn finds_relations_via_the_search_path() {
        let catalog = Catalog {
            schemas: vec![
                SchemaCatalog {
                    name: "public".into(),
                    relations: vec![relation("users")],
                },
                SchemaCatalog {
                    name: "shop".into(),
                    relations: vec![relation("orders"), relation("users")],
                },
            ],
            functions: Vec::new(),
            search_path: vec!["public".into()],
        };
        assert_eq!(catalog.relation(None, "USERS").map(|r| r.0), Some("public"));
        assert_eq!(
            catalog.relation(Some("shop"), "users").map(|r| r.0),
            Some("shop")
        );
        // Not in the search path, but unique elsewhere.
        assert_eq!(catalog.relation(None, "orders").map(|r| r.0), Some("shop"));
        assert!(catalog.relation(Some("nope"), "users").is_none());
        let visible: Vec<&str> = catalog
            .visible_relations()
            .map(|r| r.1.name.as_str())
            .collect();
        assert_eq!(visible, ["users"]);
        assert!(catalog.schema("SHOP").is_some());
    }
}
