//! Resolves everything the profile views need for a user: the richest user
//! record (fetched profile > cached user), bio, pronouns, accent/banner,
//! rich presence activity, account creation date and the block list drawn
//! below the header of both the profile popout and the DM profile panel.

use aether_models::{Activity, User, UserProfile};

use crate::store::Store;
use crate::theme;

use super::profile_blocks::{self, Block};

pub struct ResolvedProfile {
    pub user: User,
    pub bio: Option<String>,
    pub pronouns: Option<String>,
    pub accent_color: u32,
    pub banner_url: Option<String>,
    /// Nitro profile theme `[primary, secondary]` (from `/users/{id}/profile`).
    pub theme_colors: Option<[u32; 2]>,
    pub activity: Option<Activity>,
    pub account_created: Option<String>,
    pub profile: Option<UserProfile>,
}

/// Discord account creation date decoded from the snowflake.
pub fn account_created(user_id: u64) -> Option<String> {
    if user_id == 0 {
        return None;
    }
    let millis = (user_id >> 22) as i64 + 1_420_070_400_000;
    chrono::DateTime::from_timestamp_millis(millis).map(|dt| dt.format("%-d %b %Y").to_string())
}

pub fn format_date(raw: &str) -> Option<String> {
    chrono::DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|dt| dt.format("%-d %b %Y").to_string())
}

pub fn resolve(store: &Store, user_id: u64) -> Option<ResolvedProfile> {
    let profile = store.profiles.get(&user_id).cloned();
    let mut user = store.find_user(user_id)?;
    if user.avatar_decoration_data.is_none() {
        user.avatar_decoration_data = profile
            .as_ref()
            .and_then(|p| p.avatar_decoration_data());
    }
    // `/users/{id}/profile` is the authoritative, freshest source for the
    // Nitro display-name style (font / effect / colors). A cached gateway or
    // READY user object may still carry an older style, so prefer the profile
    // even when the local user already has one.
    if let Some(styles) = profile.as_ref().and_then(|p| p.display_name_styles()) {
        user.display_name_styles = Some(styles);
    }
    let theme_colors = profile.as_ref().and_then(|p| p.theme_colors());
    let bio = profile
        .as_ref()
        .and_then(|p| p.bio())
        .or_else(|| {
            user.bio
                .as_deref()
                .map(str::trim)
                .filter(|b| !b.is_empty())
                .map(str::to_string)
        });
    let pronouns = profile
        .as_ref()
        .and_then(|p| p.pronouns())
        .or_else(|| {
            user.pronouns
                .as_deref()
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
        });
    let accent_color = profile
        .as_ref()
        .and_then(|p| p.accent_color())
        .or(user.accent_color)
        .unwrap_or_else(|| aether_models::user::default_accent(user.id));
    let banner_url = profile
        .as_ref()
        .and_then(|p| p.banner_url(user_id))
        .or_else(|| {
            user.banner.as_ref().map(|hash| {
                format!("https://cdn.discordapp.com/banners/{user_id}/{hash}.png?size=600")
            })
        });
    let activity = store.primary_activity(user_id).cloned();
    let account_created = account_created(user_id);
    Some(ResolvedProfile {
        user,
        bio,
        pronouns,
        accent_color,
        banner_url,
        theme_colors,
        activity,
        account_created,
        profile,
    })
}

/// Blocks shown below the status line of a profile card.
#[allow(clippy::too_many_arguments)]
pub fn extras_blocks(
    ctx: &egui::Context,
    store: &Store,
    resolved: &ResolvedProfile,
    width: f32,
    server_join: Option<String>,
    roles: Vec<(String, Option<u32>)>,
    include_member_since: bool,
    include_mutuals: bool,
    include_connections: bool,
) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();

    // Rich presence activity card (Playing / Listening to Spotify / Watching…)
    if let Some(activity) = &resolved.activity {
        blocks.push(Block::Label(activity.section_heading().to_string()));
        blocks.push(Block::Activity(activity.clone()));
        blocks.push(Block::Gap(4.0));
    }

    // About Me (real bio from the profile endpoint)
    if let Some(bio) = &resolved.bio {
        blocks.push(Block::Label("ABOUT ME".into()));
        blocks.push(profile_blocks::wrapped(
            ctx,
            bio,
            13.5,
            theme::TEXT_NORMAL(),
            width - 4.0,
        ));
        blocks.push(Block::Gap(2.0));
    }

    // Mutual friends / servers (from the profile endpoint)
    if include_mutuals {
        if let Some(p) = &resolved.profile {
            let mf = p.mutual_friends_count();
            let mg = p.mutual_guilds.len();
            if mf > 0 || mg > 0 {
                let mut parts: Vec<String> = Vec::new();
                if mf > 0 {
                    parts.push(format!(
                        "{mf} Mutual Friend{}",
                        if mf == 1 { "" } else { "s" }
                    ));
                }
                if mg > 0 {
                    parts.push(format!(
                        "{mg} Mutual Server{}",
                        if mg == 1 { "" } else { "s" }
                    ));
                }
                blocks.push(Block::Line {
                    text: parts.join("  •  "),
                    size: 12.0,
                    color: theme::TEXT_MUTED(),
                });
                if mg > 0 {
                    let names: Vec<String> = p
                        .mutual_guilds
                        .iter()
                        .filter_map(|g| store.guilds.get(&g.id).map(|guild| guild.name.clone()))
                        .collect();
                    if !names.is_empty() {
                        blocks.push(Block::Label("MUTUAL SERVERS".into()));
                        blocks.push(profile_blocks::wrapped(
                            ctx,
                            &names.join(", "),
                            12.5,
                            theme::TEXT_NORMAL(),
                            width - 4.0,
                        ));
                    }
                }
            }
        }
    }

    // Connected accounts (Steam, Spotify, GitHub, …)
    if include_connections {
        if let Some(p) = &resolved.profile {
            if !p.connected_accounts.is_empty() {
                blocks.push(Block::Label("CONNECTIONS".into()));
                blocks.push(Block::Connections(p.connected_accounts.clone()));
            }
        }
    }

    // Member since: server join date inside guild popouts, otherwise the
    // Discord account creation date (what official shows in DM profiles).
    if include_member_since {
        let since = server_join.or_else(|| resolved.account_created.clone());
        if let Some(since) = since {
            blocks.push(Block::Label("MEMBER SINCE".into()));
            blocks.push(Block::Line {
                text: since,
                size: 13.0,
                color: theme::TEXT_NORMAL(),
            });
        }
    }

    // Nitro since (if the profile has an active subscription)
    if let Some(p) = &resolved.profile {
        if p.is_nitro() {
            if let Some(since) = p.premium_since.as_deref().and_then(format_date) {
                blocks.push(Block::Label("NITRO SINCE".into()));
                blocks.push(Block::Line {
                    text: since,
                    size: 13.0,
                    color: theme::TEXT_NORMAL(),
                });
            }
        }
    }

    // Server roles (guild popouts only — callers pass an empty list in DMs)
    if !roles.is_empty() {
        blocks.push(Block::Label("ROLES".into()));
        blocks.push(Block::Roles(roles));
    }

    blocks
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_models::{DisplayNameStyles, UserProfile};

    #[test]
    fn resolve_prefers_fresh_profile_display_name_style_over_cached_user() {
        let mut store = Store::default();
        let stale = DisplayNameStyles {
            font_id: Some(8),
            effect_id: Some(8),
            colors: vec![0, 0x4b0080, 0x9500ff, 0x4b0080],
        };
        let fresh = DisplayNameStyles {
            font_id: Some(8),
            effect_id: Some(7),
            colors: vec![0x666666, 0x9502fd, 0x666666, 0x9502fd, 0x666666],
        };
        let user = User {
            id: 7,
            username: "steep".into(),
            global_name: Some("steepmas".into()),
            display_name_styles: Some(stale),
            ..Default::default()
        };
        store.channels.insert(
            70,
            aether_models::Channel {
                id: 70,
                kind: 1,
                recipients: vec![user.clone()],
                ..Default::default()
            },
        );
        store.profiles.insert(
            7,
            UserProfile {
                user: Some(user),
                display_name_styles: Some(fresh.clone()),
                ..Default::default()
            },
        );
        let resolved = resolve(&store, 7).expect("resolved");
        assert_eq!(resolved.user.display_name_styles, Some(fresh));
    }
}
