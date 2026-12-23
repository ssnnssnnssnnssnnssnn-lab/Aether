use serde::Deserialize;

use crate::snowflake::de_snowflake_vec;
use crate::user::User;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Member {
    pub user: Option<User>,
    pub nick: Option<String>,
    #[serde(deserialize_with = "de_snowflake_vec")]
    pub roles: Vec<u64>,
    pub joined_at: Option<String>,
    pub avatar: Option<String>,
}

impl Member {
    pub fn display_name(&self) -> String {
        self.nick
            .clone()
            .or_else(|| self.user.as_ref().map(|u| u.display_name().to_string()))
            .unwrap_or_else(|| "Unknown User".to_string())
    }

    pub fn user_id(&self) -> u64 {
        self.user.as_ref().map(|u| u.id).unwrap_or(0)
    }

    pub fn avatar_url(&self, size: u32) -> Option<String> {
        self.user.as_ref().and_then(|u| u.avatar_url(size))
    }
}
