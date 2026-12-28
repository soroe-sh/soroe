use std::fmt;

const GITHUB_HOSTS: [&str; 2] = ["github.com", "ssh.github.com"];
const GITLAB_HOST: &str = "gitlab.com";
const GITLAB_PREFIX: &str = "gitlab.";
const SCHEME_SEPARATOR: &str = "://";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forge {
    GitHub,
}

impl Forge {
    pub const ALL: [Self; 1] = [Self::GitHub];

    pub fn name(self) -> &'static str {
        match self {
            Self::GitHub => "github",
        }
    }

    pub fn parse(text: &str) -> Result<Self, UnknownForge> {
        Self::ALL
            .into_iter()
            .find(|forge| forge.name() == text)
            .ok_or_else(|| UnknownForge(text.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownForge(pub String);

impl fmt::Display for UnknownForge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = Forge::ALL.iter().map(|forge| forge.name()).collect();
        write!(
            f,
            "`{}` is not a forge soroe supports yet: write {}",
            self.0,
            names.join(" or ")
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForgeOfOrigin {
    GitHub,
    GitLab,
    Host(String),
    NoHost(String),
}

pub fn forge_of(url: &str) -> ForgeOfOrigin {
    let Some(host) = host_of(url.trim()) else {
        return ForgeOfOrigin::NoHost(url.to_string());
    };
    let host = host.to_ascii_lowercase();
    if GITHUB_HOSTS.contains(&host.as_str()) {
        ForgeOfOrigin::GitHub
    } else if host == GITLAB_HOST || host.starts_with(GITLAB_PREFIX) {
        ForgeOfOrigin::GitLab
    } else {
        ForgeOfOrigin::Host(host)
    }
}

fn host_of(url: &str) -> Option<&str> {
    let authority = match url.split_once(SCHEME_SEPARATOR) {
        Some((scheme, rest)) => {
            if scheme == "file" {
                return None;
            }
            rest.split('/').next()?
        }
        None => {
            let (before, _) = url.split_once(':')?;
            if before.contains('/') {
                return None;
            }
            before
        }
    };
    let without_user = authority.rsplit('@').next()?;
    let host = match without_user.split_once(':') {
        Some((host, _port)) => host,
        None => without_user,
    };
    (!host.is_empty()).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_forge_in_https_and_ssh_urls() {
        for url in [
            "https://github.com/acme/shop.git",
            "https://github.com/acme/shop",
            "https://token@github.com/acme/shop.git",
            "http://GitHub.com/acme/shop",
            "git@github.com:acme/shop.git",
            "ssh://git@github.com/acme/shop.git",
            "ssh://git@github.com:22/acme/shop.git",
            "github.com:acme/shop",
            "ssh://git@ssh.github.com:443/acme/shop.git",
            "git@ssh.github.com:acme/shop.git",
        ] {
            assert_eq!(forge_of(url), ForgeOfOrigin::GitHub, "{url}");
        }
        for url in [
            "https://gitlab.com/acme/shop.git",
            "git@gitlab.com:acme/shop.git",
            "https://gitlab.acme.org/shop.git",
        ] {
            assert_eq!(forge_of(url), ForgeOfOrigin::GitLab, "{url}");
        }
        assert_eq!(
            forge_of("https://codeberg.org/acme/shop.git"),
            ForgeOfOrigin::Host("codeberg.org".to_string())
        );
        for url in [
            "/srv/git/shop.git",
            "../shop",
            "file:///srv/git/shop.git",
            "C:/x",
        ] {
            assert!(
                matches!(
                    forge_of(url),
                    ForgeOfOrigin::NoHost(_) | ForgeOfOrigin::Host(_)
                ),
                "{url}"
            );
        }
        assert_eq!(
            forge_of("/srv/git/shop.git"),
            ForgeOfOrigin::NoHost("/srv/git/shop.git".to_string())
        );
    }

    #[test]
    fn names_the_forges_it_supports() {
        assert_eq!(Forge::parse("github"), Ok(Forge::GitHub));
        assert_eq!(
            Forge::parse("gitlab").unwrap_err().to_string(),
            "`gitlab` is not a forge soroe supports yet: write github"
        );
    }
}
