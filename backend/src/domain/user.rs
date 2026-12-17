use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::serde_helpers::iso_millis;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Realm {
    Pam,
    Pve,
    Oidc,
}

/// Ordered by privilege: `Viewer < Operator < Administrator`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Role {
    Viewer,
    Operator,
    Administrator,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserAccount {
    pub id: String,
    /// Display name.
    pub name: String,
    pub email: String,
    pub realm: Realm,
    pub role: Role,
    pub enabled: bool,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "iso_millis::option"
    )]
    pub last_login: Option<DateTime<Utc>>,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Viewer => "Viewer",
            Role::Operator => "Operator",
            Role::Administrator => "Administrator",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Role::Viewer, Role::Operator, Role::Administrator]
            .into_iter()
            .find(|r| r.as_str().eq_ignore_ascii_case(s))
    }
}

impl Realm {
    pub fn as_str(self) -> &'static str {
        match self {
            Realm::Pam => "pam",
            Realm::Pve => "pve",
            Realm::Oidc => "oidc",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Realm::Pam, Realm::Pve, Realm::Oidc]
            .into_iter()
            .find(|r| r.as_str() == s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_are_capitalized_and_ordered() {
        assert_eq!(
            serde_json::to_string(&Role::Administrator).unwrap(),
            r#""Administrator""#
        );
        assert!(Role::Viewer < Role::Operator && Role::Operator < Role::Administrator);
    }
}
