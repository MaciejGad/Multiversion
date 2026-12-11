//! Guests without an account (`[auth].offline_guests`): what the Mojang API said about names,
//! remembered for a while so a guest reconnecting does not ask again.

use std::collections::HashMap;

/// How long an answer about a name is reused.
pub const ANSWER_TTL_MS: u64 = 60 * 60 * 1000;
/// Names remembered at most; the oldest half is forgotten when this is reached.
pub const MAX_NAMES: usize = 4096;

/// What the Mojang API answered about a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameAnswer {
    /// A Minecraft account has this name.
    Premium,
    /// No account has it.
    Free,
}

#[derive(Default)]
pub struct NameCache {
    answers: HashMap<String, (NameAnswer, u64)>,
}

impl NameCache {
    pub fn get(&self, name: &str, now_ms: u64) -> Option<NameAnswer> {
        self.answers
            .get(&name.to_ascii_lowercase())
            .filter(|(_, at)| now_ms.saturating_sub(*at) < ANSWER_TTL_MS)
            .map(|(answer, _)| *answer)
    }

    pub fn put(&mut self, name: &str, answer: NameAnswer, now_ms: u64) {
        if self.answers.len() >= MAX_NAMES {
            self.answers.retain(|_, (_, at)| now_ms.saturating_sub(*at) < ANSWER_TTL_MS);
            if self.answers.len() >= MAX_NAMES {
                let mut ages: Vec<u64> = self.answers.values().map(|(_, at)| *at).collect();
                ages.sort_unstable();
                let cutoff = ages[ages.len() / 2];
                self.answers.retain(|_, (_, at)| *at > cutoff);
            }
        }
        self.answers.insert(name.to_ascii_lowercase(), (answer, now_ms));
    }

    pub fn len(&self) -> usize {
        self.answers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.answers.is_empty()
    }
}

/// `server` with `path_and_query` after its own path, e.g. `https://host/base` + `a?b` ->
/// (`https`, `host`, `/base/a?b`).
pub fn split_url<'a>(server: &'a str, path_and_query: &str) -> Result<(&'a str, &'a str, String), String> {
    let (scheme, rest) = server.split_once("://").ok_or_else(|| format!("server address has no scheme: {server}"))?;
    let (authority, base_path) = rest.split_once('/').map_or((rest, ""), |(a, p)| (a, p));
    if authority.is_empty() {
        return Err(format!("server address has no host: {server}"));
    }
    let base = base_path.trim_end_matches('/');
    let path = if base.is_empty() { format!("/{path_and_query}") } else { format!("/{base}/{path_and_query}") };
    Ok((scheme, authority, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_keep_the_servers_own_path() {
        assert_eq!(
            split_url("https://sessionserver.mojang.com", "session/minecraft/hasJoined?username=a").unwrap(),
            ("https", "sessionserver.mojang.com", "/session/minecraft/hasJoined?username=a".to_string())
        );
        assert_eq!(
            split_url("http://auth.local/base/", "users/profiles/minecraft/x").unwrap(),
            ("http", "auth.local", "/base/users/profiles/minecraft/x".to_string())
        );
        assert!(split_url("api.mojang.com", "x").is_err());
        assert!(split_url("https:///x", "y").is_err());
    }

    #[test]
    fn answers_are_shared_by_every_letter_case() {
        let mut cache = NameCache::default();
        cache.put("Notch", NameAnswer::Premium, 1000);
        assert_eq!(cache.get("notch", 1000), Some(NameAnswer::Premium));
        assert_eq!(cache.get("NOTCH", 2000), Some(NameAnswer::Premium));
        assert_eq!(cache.get("Notch2", 1000), None);
    }

    #[test]
    fn answers_expire() {
        let mut cache = NameCache::default();
        cache.put("guest", NameAnswer::Free, 0);
        assert_eq!(cache.get("guest", ANSWER_TTL_MS - 1), Some(NameAnswer::Free));
        assert_eq!(cache.get("guest", ANSWER_TTL_MS), None);
    }

    #[test]
    fn the_cache_stays_bounded() {
        let mut cache = NameCache::default();
        for i in 0..(MAX_NAMES as u64 * 2) {
            cache.put(&format!("n{i}"), NameAnswer::Free, i);
        }
        assert!(cache.len() <= MAX_NAMES);
        let last = format!("n{}", MAX_NAMES as u64 * 2 - 1);
        assert_eq!(cache.get(&last, MAX_NAMES as u64 * 2), Some(NameAnswer::Free));
    }
}
