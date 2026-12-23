//! OS keyring storage for the session token (Windows Credential Manager).

use keyring::Entry;

const SERVICE: &str = "Aether";
const USER: &str = "session-token";

pub fn save_token(token: &str) -> Result<(), String> {
    Entry::new(SERVICE, USER)
        .and_then(|e| e.set_password(token))
        .map_err(|e| e.to_string())
}

pub fn load_token() -> Option<String> {
    let entry = Entry::new(SERVICE, USER).ok()?;
    entry.get_password().ok()
}

pub fn delete_token() {
    if let Ok(entry) = Entry::new(SERVICE, USER) {
        let _ = entry.delete_credential();
    }
}
