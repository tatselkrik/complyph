//! Local preview, OAuth preparation/validation and protected credentials.
//! No HTTP client, document parser, original-file reader or AI execution tools.
pub mod auth;
pub mod credentials;
pub mod protocol;
pub mod redaction;
pub mod review;
pub mod stream;
pub mod validation;

use sha2::{Digest, Sha256};
pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub const PROFILE: &str = "complyph-ai-review-1";
pub const AUTHORIZATION: &str = "https://auth.openai.com/api/accounts/authorize";
pub const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
pub const DISCOVERY: &str = "https://auth.openai.com/.well-known/openid-configuration";
pub const JWKS: &str = "https://auth.openai.com/.well-known/jwks.json";
pub const REVOKE: &str = "https://auth.openai.com/api/accounts/oauth/revoke";
pub const RESPONSES: &str = "https://api.openai.com/v1/responses";
pub const MODELS: &str = "https://api.openai.com/v1/models";
pub const USAGE: &str = "https://chatgpt.com/settings/usage";
pub const RESOURCE: &str = "https://api.openai.com/v1";
pub const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
pub const MAX_TEXT: usize = 128 * 1024;
pub const MAX_RESULT: usize = 512 * 1024;

pub fn random_token() -> Result<String, String> {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ring::rand::SecureRandom;
    let mut bytes = [0u8; 32];
    ring::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "Secure random generation is unavailable.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
pub fn host_id() -> Result<String, String> {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 16];
    ring::rand::SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| "Secure host identity generation failed.")?;
    b[6] = (b[6] & 15) | 64;
    b[8] = (b[8] & 63) | 128;
    let h = b.iter().map(|v| format!("{v:02x}")).collect::<String>();
    Ok(format!(
        "urn:uuid:{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    ))
}
