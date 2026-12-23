//! Composer `@mention` / `#channel` autocomplete and mention conversion.
//!
//! Typing `@` (or `@prefix`) opens a member picker; `#` opens a channel
//! picker — like Discord's autocomplete. The picked name is inserted as
//! readable text (`@Display Name`, `#general`) in the composer, then
//! [`convert_mentions`] turns those tokens into real Discord mention syntax
//! (`<@id>`, `<#id>`) when the message is sent so mentions ping and render as
//! mention pills.

use aether_models::PresenceStatus;

use crate::store::Store;

/// Users who can be @mentioned in `channel_id` — strictly the participants of
/// that conversation:
/// - DM / group DM: only its recipients
/// - server channel / thread: only members of that server
///
/// People from other servers and friends who aren't in the conversation are
/// never included. Excludes the current user; carries the guild nickname when
/// there is one.
pub fn mentionable_users(
    store: &Store,
    channel_id: u64,
) -> Vec<(aether_models::User, Option<String>)> {
    let Some(channel) = store.channels.get(&channel_id) else {
        return Vec::new();
    };
    let me_id = store.me.as_ref().map(|m| m.id);
    let mut out: Vec<(aether_models::User, Option<String>)> = Vec::new();
    if channel.is_dm() {
        for u in &channel.recipients {
            if u.id == 0 || Some(u.id) == me_id || out.iter().any(|(x, _)| x.id == u.id) {
                continue;
            }
            out.push((u.clone(), None));
        }
        return out;
    }
    let gid = channel.guild_id.or(store.selected_guild);
    if let Some(gid) = gid {
        if let Some(members) = store.members.get(&gid) {
            for m in members {
                if let Some(u) = &m.user {
                    if u.id == 0 || Some(u.id) == me_id || out.iter().any(|(x, _)| x.id == u.id) {
                        continue;
                    }
                    out.push((u.clone(), m.nick.clone()));
                }
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcKind {
    User,
    Channel,
}

#[derive(Clone, Debug)]
pub struct AcCandidate {
    pub id: u64,
    /// Name inserted after the sigil (`@` + label / `#` + label).
    pub label: String,
    /// Secondary line shown in the popup (username / channel type).
    pub sub: Option<String>,
    pub online: bool,
}

pub struct AcState {
    pub kind: AcKind,
    /// Byte index of the `@` / `#` sigil in the draft.
    pub start: usize,
    pub query: String,
    /// Identity of this query, used to reset the selection / dismissal.
    pub key: String,
    pub candidates: Vec<AcCandidate>,
}

impl AcState {
    /// Text that replaces the in-progress `@query` / `#query` token.
    pub fn insertion(&self, index: usize) -> Option<String> {
        let c = self.candidates.get(index)?;
        Some(match self.kind {
            AcKind::User => format!("@{} ", c.label),
            AcKind::Channel => format!("#{} ", c.label),
        })
    }
}

/// Look at the token at the very end of the draft (where the caret sits while
/// typing) and build the autocomplete state when it is an `@…` or `#…` query.
pub fn detect(store: &Store, channel_id: u64, draft: &str) -> Option<AcState> {
    let mut trigger: Option<(usize, char)> = None;
    for (i, ch) in draft.char_indices().rev() {
        if ch.is_whitespace() {
            break;
        }
        if ch == '@' || ch == '#' {
            // The sigil must start a token (not e.g. `foo@bar` or `C#`).
            let ok = draft[..i]
                .chars()
                .next_back()
                .map_or(true, |p| !p.is_alphanumeric() && p != '@' && p != '#' && p != '/' && p != '&');
            if ok {
                trigger = Some((i, ch));
            }
            break;
        }
    }
    let (start, sigil) = trigger?;
    let query = draft[start + sigil.len_utf8()..].to_string();
    if query.chars().count() > 32 {
        return None;
    }
    let channel = store.channels.get(&channel_id)?;
    let q = query.to_lowercase();

    match sigil {
        '@' => {
            // Only people in this server / conversation: guild members for a
            // server channel, the DM's recipients for a DM or group DM.
            let users: Vec<AcCandidate> = mentionable_users(store, channel_id)
                .into_iter()
                .map(|(u, nick)| {
                    let label = nick
                        .filter(|n| !n.trim().is_empty())
                        .unwrap_or_else(|| u.display_name().to_string());
                    AcCandidate {
                        id: u.id,
                        label,
                        sub: Some(format!("@{}", u.username)),
                        online: store.status_of(u.id) != PresenceStatus::Offline,
                    }
                })
                .collect();
            let mut filtered: Vec<AcCandidate> = users
                .into_iter()
                .filter(|c| {
                    q.is_empty()
                        || c.label.to_lowercase().contains(&q)
                        || c.sub.as_deref().map_or(false, |s| s.to_lowercase().contains(&q))
                })
                .collect();
            filtered.sort_by(|a, b| {
                let ap = !q.is_empty() && a.label.to_lowercase().starts_with(&q);
                let bp = !q.is_empty() && b.label.to_lowercase().starts_with(&q);
                bp.cmp(&ap)
                    .then(b.online.cmp(&a.online))
                    .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
            });
            filtered.truncate(8);
            if filtered.is_empty() {
                return None;
            }
            Some(AcState {
                kind: AcKind::User,
                start,
                key: format!("u:{start}:{query}"),
                query,
                candidates: filtered,
            })
        }
        '#' => {
            if channel.is_dm() {
                return None;
            }
            let gid = channel.guild_id.or(store.selected_guild)?;
            let mut out: Vec<AcCandidate> = store
                .sidebar_groups(gid)
                .into_iter()
                .flat_map(|g| g.channels)
                .filter(|c| c.is_text() && !c.is_obfuscated())
                .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q))
                .map(|c| AcCandidate {
                    id: c.id,
                    label: c.name.clone(),
                    sub: Some("Text Channel".into()),
                    online: true,
                })
                .collect();
            out.sort_by(|a, b| {
                let ap = !q.is_empty() && a.label.to_lowercase().starts_with(&q);
                let bp = !q.is_empty() && b.label.to_lowercase().starts_with(&q);
                bp.cmp(&ap).then_with(|| a.label.cmp(&b.label))
            });
            out.truncate(8);
            if out.is_empty() {
                return None;
            }
            Some(AcState {
                kind: AcKind::Channel,
                start,
                key: format!("c:{start}:{query}"),
                query,
                candidates: out,
            })
        }
        _ => None,
    }
}

/// Replace `@DisplayName` and `#channel-name` tokens with Discord's mention
/// syntax (`<@id>` / `<#id>`). Only whole tokens at word boundaries are
/// converted; `@everyone` / `@here` are left untouched (Discord parses them
/// as-is). Longest names win so `@Jolly Two` beats `@Jolly`.
pub fn convert_mentions(store: &crate::store::Store, channel_id: u64, text: &str) -> String {
    let Some(channel) = store.channels.get(&channel_id) else {
        return text.to_string();
    };

    // Same audience as the autocomplete: only people in this server (guild
    // members) or in this conversation (DM recipients) — mention tokens for
    // friends from other servers are NOT rewritten into pings here.
    let mut users: Vec<(String, u64)> = mentionable_users(store, channel_id)
        .into_iter()
        .filter_map(|(u, nick)| {
            let name = nick
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| u.display_name().to_string());
            let lower = name.to_lowercase();
            if name.chars().count() < 2 || lower == "everyone" || lower == "here" {
                None
            } else {
                Some((name, u.id))
            }
        })
        .collect();
    users.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
    users.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));

    let mut chans: Vec<(String, u64)> = Vec::new();
    if !channel.is_dm() {
        if let Some(gid) = channel.guild_id.or(store.selected_guild) {
            for c in store.channels.values() {
                if c.guild_id == Some(gid) && c.is_text() && !c.is_obfuscated() && c.name.len() >= 2 {
                    chans.push((c.name.clone(), c.id));
                }
            }
        }
    }
    chans.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));

    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        let prev = text[..i].chars().next_back();
        let boundary_before = prev.map_or(true, |p| {
            !(p.is_alphanumeric() || matches!(p, '_' | '<' | '@' | '#' | '/' | ':' | '`'))
        });
        if boundary_before && (ch == '@' || ch == '#') {
            let list = if ch == '@' { &users } else { &chans };
            let rest = &text[i + 1..];
            let mut replaced: Option<(String, usize)> = None;
            for (name, id) in list.iter() {
                let n = name.len();
                if rest
                    .get(..n)
                    .map_or(false, |s| s.eq_ignore_ascii_case(name))
                {
                    let after = rest[n..].chars().next();
                    let boundary_after = after.map_or(true, |a| {
                        !(a.is_alphanumeric() || matches!(a, '_' | '-'))
                    });
                    if boundary_after {
                        replaced = Some((format!("<{}{}>", ch, id), 1 + n));
                        break;
                    }
                }
            }
            if let Some((rep, advance)) = replaced {
                out.push_str(&rep);
                i += advance;
                continue;
            }
        }
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use aether_models::relationship::{Relationship, REL_FRIEND};
    use aether_models::{Channel, Member, User};

    fn demo_store() -> Store {
        let mut s = Store::default();
        s.selected_guild = Some(1);
        s.me = Some(User {
            id: 1,
            username: "me".into(),
            ..Default::default()
        });
        let alice = User {
            id: 2,
            username: "alice".into(),
            global_name: Some("Alice".into()),
            ..Default::default()
        };
        let jolly = User {
            id: 3,
            username: "jolly".into(),
            ..Default::default()
        };
        // A friend who shares NO server with us, and a member of another
        // server: neither may be mentionable inside guild 1 / the DM below.
        let friend = User {
            id: 9,
            username: "friend".into(),
            global_name: Some("Bestie".into()),
            ..Default::default()
        };
        let other = User {
            id: 8,
            username: "otherserver".into(),
            ..Default::default()
        };
        s.channels.insert(
            10,
            Channel {
                id: 10,
                guild_id: Some(1),
                kind: 0,
                name: "general".into(),
                position: 0,
                ..Default::default()
            },
        );
        s.channels.insert(
            11,
            Channel {
                id: 11,
                guild_id: Some(1),
                kind: 0,
                name: "dev-talk".into(),
                position: 1,
                ..Default::default()
            },
        );
        // DM with jolly only.
        s.channels.insert(
            30,
            Channel {
                id: 30,
                kind: 1,
                recipients: vec![jolly.clone()],
                ..Default::default()
            },
        );
        s.guild_channels.insert(1, vec![10, 11]);
        s.members.insert(
            1,
            vec![
                Member {
                    user: Some(alice),
                    nick: Some("Ali".into()),
                    ..Default::default()
                },
                Member {
                    user: Some(jolly),
                    ..Default::default()
                },
            ],
        );
        s.members.insert(
            2,
            vec![Member {
                user: Some(other),
                ..Default::default()
            }],
        );
        s.relationships.insert(
            9,
            Relationship {
                id: 9,
                kind: REL_FRIEND,
                user: Some(friend),
                ..Default::default()
            },
        );
        s
    }

    #[test]
    fn detect_mention_and_channel_queries() {
        let s = demo_store();
        // "@al" -> Alice (nick "Ali" does not match "al" on label, but her
        // username "alice" matches through the sub line).
        let ac = detect(&s, 10, "hello @al").expect("mention autocomplete");
        assert_eq!(ac.kind, AcKind::User);
        assert_eq!(ac.start, 6);
        assert_eq!(ac.candidates[0].label, "Ali");
        assert_eq!(ac.insertion(0).as_deref(), Some("@Ali "));
        // "#de" -> #dev-talk.
        let ac = detect(&s, 10, "see #de").expect("channel autocomplete");
        assert_eq!(ac.kind, AcKind::Channel);
        assert_eq!(ac.candidates[0].label, "dev-talk");
        assert_eq!(ac.insertion(0).as_deref(), Some("#dev-talk "));
        // E-mail like tokens don't trigger.
        assert!(detect(&s, 10, "mail me@alice.com").is_none());
        // Unknown query yields no candidates.
        assert!(detect(&s, 10, "@zzz").is_none());
    }

    #[test]
    fn mentions_are_scoped_to_the_server_or_conversation() {
        let s = demo_store();
        // Server channel: only members of guild 1 (Alice/Ali, Jolly). The
        // friend "Bestie" and the member of guild 2 never appear.
        let all = detect(&s, 10, "@").expect("mention list");
        let labels: Vec<&str> = all.candidates.iter().map(|c| c.label.as_str()).collect();
        assert!(labels.contains(&"Ali"));
        assert!(labels.contains(&"jolly"));
        assert!(!labels.iter().any(|l| l.eq_ignore_ascii_case("Bestie")));
        assert!(!labels.iter().any(|l| l.eq_ignore_ascii_case("otherserver")));
        assert!(detect(&s, 10, "@bes").is_none());
        assert!(detect(&s, 10, "@other").is_none());
        // DM: only the recipient (Jolly) — not Alice, not the friends list.
        let dm = detect(&s, 30, "@").expect("dm mention list");
        let dm_labels: Vec<&str> = dm.candidates.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(dm_labels, vec!["jolly"]);
        assert!(detect(&s, 30, "@al").is_none());
        assert!(detect(&s, 30, "@bes").is_none());
        // DM has no #channel suggestions either.
        assert!(detect(&s, 30, "#").is_none());
    }

    #[test]
    fn convert_mentions_rewrites_tokens_at_boundaries() {
        let s = demo_store();
        assert_eq!(
            convert_mentions(&s, 10, "hi @Ali and @jolly, see #dev-talk and #general!"),
            "hi <@2> and <@3>, see <#11> and <#10>!"
        );
        // Friends outside this server are not turned into pings inside it.
        assert_eq!(
            convert_mentions(&s, 10, "hey @Bestie"),
            "hey @Bestie"
        );
        // @everyone / unknown names stay untouched.
        assert_eq!(
            convert_mentions(&s, 10, "@everyone @nobody mail@alice"),
            "@everyone @nobody mail@alice"
        );
        // In the DM only its participant is mentionable.
        assert_eq!(
            convert_mentions(&s, 30, "yo @jolly and @Ali and #general"),
            "yo <@3> and @Ali and #general"
        );
    }
}
