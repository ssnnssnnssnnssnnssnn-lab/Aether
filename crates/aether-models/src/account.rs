//! Account, Safety Hub (Account Standing) and auth-session payloads used by
//! the settings overlay. Shapes mirror the official Discord client
//! (`GET /safety-hub/@me`, `GET /auth/sessions`, `GET/POST /users/@me/harvest`).

use serde::Deserialize;

/// `account_standing.state` values from the web bundle enum `PN`
/// (`100` All Good, `200` Limited, `300` Very Limited, `400` At Risk,
/// `500` Suspended).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AccountStanding {
    pub state: u16,
}

impl AccountStanding {
    pub const ALL_GOOD: u16 = 100;
    pub const LIMITED: u16 = 200;
    pub const VERY_LIMITED: u16 = 300;
    pub const AT_RISK: u16 = 400;
    pub const SUSPENDED: u16 = 500;
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct GuildClassificationMetadata {
    pub name: Option<String>,
    /// `1` = server owner, `2` = member.
    pub member_type: Option<u8>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SafetyClassification {
    pub id: String,
    pub description: String,
    /// ISO timestamp when this violation stops affecting standing.
    pub max_expiration_time: Option<String>,
    pub guild_metadata: Option<GuildClassificationMetadata>,
}

impl SafetyClassification {
    pub fn expires_at(&self) -> Option<chrono_lite::DateTime> {
        self.max_expiration_time
            .as_deref()
            .and_then(chrono_lite::DateTime::parse_iso)
    }
}

/// Response of `GET /safety-hub/@me`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SafetyHub {
    pub classifications: Vec<SafetyClassification>,
    pub guild_classifications: Vec<SafetyClassification>,
    pub account_standing: AccountStanding,
    pub is_dsa_eligible: bool,
    pub username: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SessionClientInfo {
    pub location: Option<String>,
    pub ip: Option<String>,
    pub platform: Option<String>,
    pub os: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct AuthSession {
    pub id_hash: String,
    pub approx_last_used_time: Option<String>,
    pub client_info: Option<SessionClientInfo>,
}

impl AuthSession {
    pub fn last_used(&self) -> Option<chrono_lite::DateTime> {
        self.approx_last_used_time
            .as_deref()
            .and_then(chrono_lite::DateTime::parse_iso)
    }
}

/// Response of `GET /users/@me/harvest`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct HarvestStatus {
    pub created_at: Option<String>,
}

/// Tiny UTC date helper (no extra crate): parses the ISO-8601 timestamps
/// Discord returns (`2026-12-23T10:00:00.000000+00:00`) and formats dates /
/// relative durations for the settings UI.
pub mod chrono_lite {
    use std::time::{SystemTime, UNIX_EPOCH};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct DateTime {
        /// Seconds since the Unix epoch.
        pub unix: i64,
    }

    impl DateTime {
        pub fn now() -> Self {
            Self {
                unix: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0),
            }
        }

        pub fn from_unix(unix: i64) -> Self {
            Self { unix }
        }

        /// Parses `YYYY-MM-DD[T ]HH:MM:SS[.fff][Z|±HH:MM]`.
        pub fn parse_iso(s: &str) -> Option<Self> {
            let s = s.trim();
            let b = s.as_bytes();
            if b.len() < 19 {
                return None;
            }
            let num = |a: usize, z: usize| -> Option<i64> { s.get(a..z)?.parse::<i64>().ok() };
            let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
            let (h, mi, se) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
            // Days from civil (Howard Hinnant's algorithm).
            let yy = if mo <= 2 { y - 1 } else { y };
            let era = if yy >= 0 { yy } else { yy - 399 } / 400;
            let yoe = yy - era * 400;
            let mp = (mo + 9) % 12;
            let doy = (153 * mp + 2) / 5 + d - 1;
            let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
            let days = era * 146097 + doe - 719468;
            let mut total = days * 86400 + h * 3600 + mi * 60 + se;
            let rest = &s[19..];
            if let Some(pos) = rest.find(['+', '-']) {
                let off = &rest[pos..];
                let sign = if off.starts_with('-') { -1 } else { 1 };
                let oh = off.get(1..3).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
                let om = off.get(4..6).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
                total -= sign * (oh * 3600 + om * 60);
            }
            Some(Self { unix: total })
        }

        pub fn from_snowflake(id: &str) -> Option<Self> {
            const DISCORD_EPOCH: i64 = 1_420_070_400_000;
            let n: u64 = id.parse().ok()?;
            let ms = ((n >> 22) as i64) + DISCORD_EPOCH;
            Some(Self { unix: ms / 1000 })
        }

        fn civil(&self) -> (i64, i64, i64, i64, i64, i64) {
            let days = self.unix.div_euclid(86400);
            let rem = self.unix.rem_euclid(86400);
            let z = days + 719468;
            let era = if z >= 0 { z } else { z - 146096 } / 146097;
            let doe = z - era * 146097;
            let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
            let y = yoe + era * 400;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let d = doy - (153 * mp + 2) / 5 + 1;
            let m = if mp < 10 { mp + 3 } else { mp - 9 };
            let y = if m <= 2 { y + 1 } else { y };
            (y, m, d, rem / 3600, (rem % 3600) / 60, rem % 60)
        }

        /// e.g. `Dec 23, 2026`.
        pub fn format_date(&self) -> String {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let (y, m, d, ..) = self.civil();
            format!(
                "{} {}, {}",
                MONTHS.get((m - 1).clamp(0, 11) as usize).unwrap_or(&"Jan"),
                d,
                y
            )
        }

        /// e.g. `less than an hour ago`, `3 hours ago`, `2 days ago`.
        pub fn from_now(&self) -> String {
            let secs = (DateTime::now().unix - self.unix).max(0);
            if secs < 3600 {
                return "less than an hour ago".into();
            }
            let hours = secs / 3600;
            if hours < 24 {
                return format!("{hours} hour{} ago", if hours == 1 { "" } else { "s" });
            }
            let days = hours / 24;
            if days < 30 {
                return format!("{days} day{} ago", if days == 1 { "" } else { "s" });
            }
            let months = days / 30;
            if months < 12 {
                return format!("{months} month{} ago", if months == 1 { "" } else { "s" });
            }
            let years = days / 365;
            format!("{years} year{} ago", if years == 1 { "" } else { "s" })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::chrono_lite::DateTime;

    #[test]
    fn parses_discord_iso_timestamps() {
        let d = DateTime::parse_iso("2026-12-23T10:00:00.000000+00:00").unwrap();
        assert_eq!(d.format_date(), "Dec 23, 2026");
        let d2 = DateTime::parse_iso("2026-12-23T10:00:00+02:00").unwrap();
        assert_eq!(d.unix - d2.unix, 7200);
    }

    #[test]
    fn parses_safety_hub_and_sessions_payloads() {
        let hub: crate::SafetyHub = serde_json::from_str(
            r#"{
                "classifications": [{
                    "id": "1420000000000000000",
                    "description": "Harassment",
                    "max_expiration_time": "2099-01-01T00:00:00.000000+00:00"
                }],
                "guild_classifications": [],
                "account_standing": {"state": 200},
                "is_dsa_eligible": false,
                "username": "jolly"
            }"#,
        )
        .unwrap();
        assert_eq!(hub.account_standing.state, 200);
        assert_eq!(hub.classifications.len(), 1);
        assert_eq!(hub.classifications[0].description, "Harassment");

        let sessions: Vec<crate::AuthSession> = serde_json::from_str(
            r#"[{
                "id_hash": "abc",
                "approx_last_used_time": "2026-12-23T12:09:52.107598+00:00",
                "client_info": {"location": "Mumbai", "os": "Windows", "platform": "Chrome"}
            }]"#,
        )
        .unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(
            sessions[0].client_info.as_ref().unwrap().os.as_deref(),
            Some("Windows")
        );
        assert!(sessions[0].last_used().is_some());
    }

    #[test]
    fn snowflake_timestamp() {
        // 2024-01-01T00:00:00Z = 1704067200.
        let id = ((1_704_067_200_000u64 - 1_420_070_400_000) << 22).to_string();
        let d = DateTime::from_snowflake(&id).unwrap();
        assert_eq!(d.format_date(), "Jan 1, 2024");
    }
}
