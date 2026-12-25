//! Snowflake deserialization helpers (Discord sends ids as JSON strings).

use serde::{Deserialize, Deserializer};

pub fn de_snowflake<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Num(u64),
        Str(String),
    }
    match Raw::deserialize(deserializer)? {
        Raw::Num(n) => Ok(n),
        Raw::Str(s) => s.parse::<u64>().map_err(serde::de::Error::custom),
    }
}

pub fn de_opt_snowflake<'de, D>(deserializer: D) -> Result<Option<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Num(u64),
        Str(String),
        Null,
    }
    Ok(match Raw::deserialize(deserializer)? {
        Raw::Num(n) => Some(n),
        Raw::Str(s) if s.trim().is_empty() => None,
        Raw::Str(s) => Some(s.parse::<u64>().map_err(serde::de::Error::custom)?),
        Raw::Null => None,
    })
}

/// Discord sends permission bitfields as decimal strings (role permissions,
/// channel overwrite allow/deny); older payloads use numbers. Missing/null
/// values mean "no bits".
pub fn de_bitfield<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Num(u64),
        Str(String),
        Null,
    }
    Ok(match Raw::deserialize(deserializer)? {
        Raw::Num(n) => n,
        Raw::Str(s) => s.trim().parse::<u64>().unwrap_or(0),
        Raw::Null => 0,
    })
}

/// Some Discord fields (notably a group DM's `name`) may be JSON `null`
/// instead of a string; treat both null and missing as an empty string.
pub fn de_string_or_null<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

pub fn de_snowflake_vec<'de, D>(deserializer: D) -> Result<Vec<u64>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        Num(u64),
        Str(String),
    }
    let list = Vec::<Raw>::deserialize(deserializer)?;
    let mut out = Vec::with_capacity(list.len());
    for raw in list {
        out.push(match raw {
            Raw::Num(n) => n,
            Raw::Str(s) => s.parse::<u64>().map_err(serde::de::Error::custom)?,
        });
    }
    Ok(out)
}
