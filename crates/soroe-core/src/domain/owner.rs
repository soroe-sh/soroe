use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

const TEAM_SEPARATOR: char = '/';
const AT_SIGN: char = '@';

#[derive(Debug, Clone)]
pub struct Owner(String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAnOwner(pub String);

impl Owner {
    pub fn parse(text: &str) -> Result<Self, NotAnOwner> {
        let is_a_login = !text.is_empty() && text.split(TEAM_SEPARATOR).all(is_a_name);
        if is_a_login {
            Ok(Self(text.to_string()))
        } else {
            Err(NotAnOwner(text.to_string()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn folded(&self) -> String {
        self.0.to_ascii_lowercase()
    }
}

impl PartialEq for Owner {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(&other.0)
    }
}

impl Eq for Owner {}

impl PartialOrd for Owner {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Owner {
    fn cmp(&self, other: &Self) -> Ordering {
        self.folded().cmp(&other.folded())
    }
}

fn is_a_name(segment: &str) -> bool {
    let mut characters = segment.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric() || first == '_')
        && characters.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

impl FromStr for Owner {
    type Err = NotAnOwner;

    fn from_str(text: &str) -> Result<Self, NotAnOwner> {
        Self::parse(text)
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for NotAnOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let NotAnOwner(text) = self;
        match text.strip_prefix(AT_SIGN) {
            Some(login) if Owner::parse(login).is_ok() => write!(
                f,
                "`{text}` is not an owner: write the login without `@`, as `{login}`"
            ),
            _ => write!(
                f,
                "`{text}` is not an owner: write a forge login, such as `ana`, or a team, such as `acme/core`, with ASCII letters, digits, `-`, `_` and `.`, each name starting with a letter, a digit or `_`"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_a_login_or_a_team() {
        for text in [
            "ana",
            "Ana-Lima",
            "ana_l",
            "_ana",
            "acme/_core",
            "a.lima",
            "acme/core",
            "acme/core/web",
            "007",
        ] {
            assert_eq!(
                Owner::parse(text).map(|owner| owner.to_string()),
                Ok(text.to_string())
            );
        }
    }

    #[test]
    fn refuses_what_is_not_a_login() {
        for text in [
            "",
            "@ana",
            "-ana",
            ".ana",
            "ana@example.com",
            "@acme/core",
            "ana lima",
            "ana,bo",
            "team: core",
            "/ana",
            "ana/",
            "a//b",
            "é",
            "\"ana\"",
            "ana\n",
        ] {
            assert_eq!(
                Owner::parse(text),
                Err(NotAnOwner(text.to_string())),
                "{text:?}"
            );
        }
    }

    #[test]
    fn owners_are_the_same_whatever_the_case_of_their_letters() {
        let ana = Owner::parse("ana").unwrap();
        let capital = Owner::parse("Ana").unwrap();
        assert_eq!(ana, capital);
        assert_eq!(ana.cmp(&capital), Ordering::Equal);
        assert_eq!(capital.to_string(), "Ana");
        assert_ne!(ana, Owner::parse("bo").unwrap());
        assert!(Owner::parse("Acme/Core").unwrap() < Owner::parse("bo").unwrap());
    }

    #[test]
    fn says_how_to_write_an_owner() {
        assert_eq!(
            NotAnOwner("@ana".to_string()).to_string(),
            "`@ana` is not an owner: write the login without `@`, as `ana`"
        );
        assert_eq!(
            NotAnOwner("@acme/core".to_string()).to_string(),
            "`@acme/core` is not an owner: write the login without `@`, as `acme/core`"
        );
        assert!(
            NotAnOwner("ana@example.com".to_string())
                .to_string()
                .contains("write a forge login")
        );
        assert!(
            NotAnOwner("ana lima".to_string())
                .to_string()
                .contains("write a forge login, such as `ana`")
        );
    }
}
