//! `calm-backend user …`: account administration from the server's shell. There is no
//! sign-up page; the first Administrator is created here.
//!
//! ```text
//! calm-backend user add <name@pve> [--role Administrator|Operator|Viewer] [--name "Display name"] [--email a@b]
//! calm-backend user passwd <name@pve>
//! calm-backend user disable <name@pve> | enable <name@pve>
//! calm-backend user list
//! ```
//! Passwords are prompted twice on a terminal (not echoed), or read as one line from stdin
//! when piped. They are never accepted as command-line arguments (those end up in shell
//! history and `ps`).

use std::io::{BufRead, IsTerminal};

use sqlx::PgPool;

use crate::{
    domain::{Realm, Role},
    security::password,
    store::{pg::PgUsers, repos::NewUser, repos::UserRepo},
};

pub const USAGE: &str = "usage:
  calm-backend user add <name@pve> [--role Administrator|Operator|Viewer] [--name \"Display name\"] [--email address]
  calm-backend user passwd <name@pve>
  calm-backend user disable <name@pve>
  calm-backend user enable <name@pve>
  calm-backend user list";

/// `name` → `name@pve`; checks the `name@realm` shape the database enforces.
pub fn normalize_username(raw: &str) -> Result<(String, Realm), String> {
    let raw = raw.trim().to_lowercase();
    let full = if raw.contains('@') {
        raw
    } else {
        format!("{raw}@pve")
    };
    let (name, realm) = full
        .split_once('@')
        .ok_or("username must look like name@pve")?;
    let realm = match Realm::parse(realm) {
        Some(r @ (Realm::Pve | Realm::Pam)) => r,
        _ => return Err("local accounts use the realm @pve (or @pam)".into()),
    };
    if name.is_empty()
        || name.len() > 64
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    {
        return Err("the name part may use letters, digits, '.', '_' and '-'".into());
    }
    Ok((full, realm))
}

fn read_password() -> Result<String, String> {
    if std::io::stdin().is_terminal() {
        let a = rpassword::prompt_password("New password: ").map_err(|e| e.to_string())?;
        password::check_strength(&a)?;
        let b = rpassword::prompt_password("Repeat password: ").map_err(|e| e.to_string())?;
        if a != b {
            return Err("the passwords do not match".into());
        }
        Ok(a)
    } else {
        let mut line = String::new();
        std::io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        let p = line.trim_end_matches(['\r', '\n']).to_owned();
        password::check_strength(&p)?;
        Ok(p)
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

pub async fn run(args: &[String], pool: PgPool) -> Result<(), String> {
    let users = PgUsers(pool);
    let db = |e: crate::error::AppError| format!("database error: {e}");
    match args {
        [cmd, rest @ ..] if cmd == "list" && rest.is_empty() => {
            let list = users.list().await.map_err(db)?;
            if list.is_empty() {
                println!(
                    "No users yet. Create one with: calm-backend user add admin@pve --role Administrator"
                );
            }
            for u in list {
                println!(
                    "{:<24} {:<14} {:<9} {}",
                    u.id,
                    u.role.as_str(),
                    if u.enabled { "enabled" } else { "disabled" },
                    u.last_login.map_or_else(
                        || "never signed in".into(),
                        |t| format!("last sign-in {}", t.format("%Y-%m-%d %H:%M UTC"))
                    )
                );
            }
            Ok(())
        }
        [cmd, name, rest @ ..] if cmd == "add" => {
            let (username, realm) = normalize_username(name)?;
            let role = match flag(rest, "--role") {
                Some(r) => {
                    Role::parse(&r).ok_or("role must be Administrator, Operator or Viewer")?
                }
                None => Role::Viewer,
            };
            let display_name = flag(rest, "--name")
                .unwrap_or_else(|| username.split('@').next().unwrap_or(&username).to_owned());
            let email = flag(rest, "--email").unwrap_or_default();
            let pw = read_password()?;
            let hash = tokio::task::spawn_blocking(move || password::hash(&pw))
                .await
                .map_err(|e| e.to_string())??;
            let created = users
                .upsert(&NewUser {
                    username: username.clone(),
                    display_name,
                    email,
                    realm,
                    role,
                    password_hash: hash,
                })
                .await
                .map_err(db)?;
            println!(
                "{} {username} ({})",
                if created { "Created" } else { "Updated" },
                role.as_str()
            );
            Ok(())
        }
        [cmd, name] if cmd == "passwd" => {
            let (username, _) = normalize_username(name)?;
            let pw = read_password()?;
            let hash = tokio::task::spawn_blocking(move || password::hash(&pw))
                .await
                .map_err(|e| e.to_string())??;
            if users.set_password(&username, &hash).await.map_err(db)? {
                println!("Password changed for {username}; their sessions were ended.");
                Ok(())
            } else {
                Err(format!("no user {username}"))
            }
        }
        [cmd, name] if cmd == "disable" || cmd == "enable" => {
            let (username, _) = normalize_username(name)?;
            let enable = cmd == "enable";
            if users.set_enabled(&username, enable).await.map_err(db)? {
                println!(
                    "{username} {}",
                    if enable {
                        "enabled"
                    } else {
                        "disabled (signed out everywhere)"
                    }
                );
                Ok(())
            } else {
                Err(format!("no user {username}"))
            }
        }
        _ => Err(USAGE.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_normalized_and_checked() {
        assert_eq!(
            normalize_username("Wira").unwrap(),
            ("wira@pve".into(), Realm::Pve)
        );
        assert_eq!(normalize_username("root@pam").unwrap().1, Realm::Pam);
        assert!(normalize_username("x@oidc").is_err());
        assert!(normalize_username("a b@pve").is_err());
        assert!(normalize_username("@pve").is_err());
    }
}
