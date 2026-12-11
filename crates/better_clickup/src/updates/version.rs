//! The version of a release of the app, as Semantic Versioning orders them: `0.2.0` after
//! `0.1.3`, and a pre-release such as `0.2.0-beta.1` before `0.2.0` itself.

use std::cmp::Ordering;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    /// The identifiers after the `-` of a pre-release, such as `["beta", "1"]`; empty for a
    /// release.
    pre_release: Vec<String>,
}

impl Version {
    /// The version of this build: the version of the workspace in `Cargo.toml`.
    pub fn current() -> Self {
        // The manifest always holds a valid version: Cargo refuses any other.
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self {
            major: 0,
            minor: 0,
            patch: 0,
            pre_release: Vec::new(),
        })
    }

    /// Reads a version such as `0.2.0`, `v0.2.0` (the name of a release tag) or `1.0.0-beta.1`.
    /// Build metadata after a `+` plays no part in the order and is dropped. None for anything
    /// else.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let text = text.split_once('+').map_or(text, |(version, _)| version);
        let (core, pre_release) = match text.split_once('-') {
            Some((core, pre_release)) => (core, Some(pre_release)),
            None => (text, None),
        };
        let mut numbers = core.split('.').map(number);
        let (major, minor, patch) = (numbers.next()??, numbers.next()??, numbers.next()??);
        if numbers.next().is_some() {
            return None;
        }
        let pre_release = match pre_release {
            Some(identifiers) => {
                let identifiers: Vec<String> = identifiers.split('.').map(str::to_owned).collect();
                if identifiers.iter().any(String::is_empty) {
                    return None;
                }
                identifiers
            }
            None => Vec::new(),
        };
        Some(Self {
            major,
            minor,
            patch,
            pre_release,
        })
    }
}

/// A numeric part of a version: digits only, so `+1` or `1a` do not read.
fn number(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| compare_pre_releases(&self.pre_release, &other.pre_release))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A release comes after its pre-releases; pre-releases compare identifier by identifier.
fn compare_pre_releases(left: &[String], right: &[String]) -> Ordering {
    match (left.is_empty(), right.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => left
            .iter()
            .zip(right)
            .map(|(left, right)| compare_identifiers(left, right))
            .find(|ordering| ordering.is_ne())
            .unwrap_or_else(|| left.len().cmp(&right.len())),
    }
}

/// Numeric identifiers compare as numbers and come before the others, which compare as text.
fn compare_identifiers(left: &str, right: &str) -> Ordering {
    match (number(left), number(right)) {
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => left.cmp(right),
    }
}

impl fmt::Display for Version {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre_release.is_empty() {
            write!(formatter, "-{}", self.pre_release.join("."))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).expect("the version reads")
    }

    #[test]
    fn the_current_version_is_the_one_of_the_manifest() {
        assert_eq!(Version::current().to_string(), env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn reads_the_name_of_a_release_tag() {
        assert_eq!(version("v0.2.0"), version("0.2.0"));
    }

    #[test]
    fn reads_a_pre_release() {
        assert_eq!(version("1.0.0-beta.1").to_string(), "1.0.0-beta.1");
    }

    #[test]
    fn drops_build_metadata() {
        assert_eq!(version("1.0.0+abc"), version("1.0.0"));
    }

    #[test]
    fn does_not_read_what_is_not_a_version() {
        let texts = [
            "",
            "1.0",
            "1.0.0.0",
            "a.b.c",
            "1.0.0-",
            "1.0.0-beta..1",
            "1.+0.0",
        ];

        assert!(texts.iter().all(|text| Version::parse(text).is_none()));
    }

    #[test]
    fn orders_numbers_as_numbers() {
        assert!(version("0.10.0") > version("0.9.3"));
    }

    #[test]
    fn a_release_comes_after_its_pre_releases() {
        assert!(version("1.0.0") > version("1.0.0-rc.1"));
    }

    #[test]
    fn orders_pre_releases_as_semantic_versioning_does() {
        let ordered = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
        ]
        .map(version);

        assert!(ordered.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
