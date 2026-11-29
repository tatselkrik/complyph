//! Fixed OpenAI endpoints; HTTP is reached only after OS confinement.
use crate::protocol::Request;
use complyph_ai::{auth, credentials, stream::RemoteError};
use std::{
    io::{BufReader, Read},
    net::IpAddr,
    time::Duration,
};
use ureq::{
    http::Uri,
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver as ResolverTrait},
        transport::{DefaultConnector, NextTimeout},
    },
};
pub enum Error {
    Local(String),
    Remote(RemoteError),
}
impl From<String> for Error {
    fn from(v: String) -> Self {
        Self::Local(v)
    }
}
fn local(s: &str) -> Error {
    Error::Local(s.into())
}
pub fn endpoint(url: &str) -> bool {
    [
        complyph_ai::TOKEN,
        complyph_ai::JWKS,
        complyph_ai::MODELS,
        complyph_ai::RESPONSES,
        complyph_ai::REVOKE,
    ]
    .contains(&url)
}
fn public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(a == 0
                || a == 10
                || a == 127
                || a >= 224
                || (a == 100 && (64..=127).contains(&b))
                || (a == 169 && b == 254)
                || (a == 172 && (16..=31).contains(&b))
                || (a == 192 && (b == 168 || b == 0 || b == 2))
                || (a == 198 && ((18..=19).contains(&b) || (b == 51 && c == 100)))
                || (a == 203 && b == 0 && c == 113))
        }
        IpAddr::V6(ip) => {
            let s = ip.segments();
            s[0] & 0xe000 == 0x2000
                && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8))
                && s[0] != 0x2002
        }
    }
}
#[derive(Debug)]
struct Resolver;
impl ResolverTrait for Resolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        if !endpoint(&uri.to_string()) {
            return Err(ureq::Error::HostNotFound);
        }
        let addresses = DefaultResolver::default().resolve(uri, config, timeout)?;
        if addresses
            .iter()
            .any(|a| a.port() != 443 || !public_ip(a.ip()))
        {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(addresses)
    }
}
fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .max_response_header_size(16 * 1024)
        .timeout_global(Some(Duration::from_secs(120)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_resolve(Some(Duration::from_secs(10)))
        .timeout_per_read(Some(Duration::from_secs(45)))
        .user_agent(concat!("ComplyPH-AI/", env!("CARGO_PKG_VERSION")))
        .build();
    ureq::Agent::with_parts(config, DefaultConnector::default(), Resolver)
}
fn bearer(value: &str) -> Result<String, Error> {
    if value.is_empty()
        || value.len() > 32768
        || !value.is_ascii()
        || value.bytes().any(|b| b <= 32 || b == 127)
    {
        return Err(local(
            "The selected account has an invalid access token. Sign in again.",
        ));
    }
    Ok(format!("Bearer {value}"))
}
fn read_body(
    response: &mut ureq::http::Response<ureq::Body>,
    limit: usize,
) -> Result<Vec<u8>, Error> {
    let mut bytes = vec![];
    response
        .body_mut()
        .as_reader()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| local("The OpenAI connection ended before a bounded result was received."))?;
    if bytes.len() > limit {
        return Err(local("OpenAI returned an oversized result."));
    }
    Ok(bytes)
}
fn check(response: &mut ureq::http::Response<ureq::Body>) -> Result<(), Error> {
    let code = response.status().as_u16();
    if (200..300).contains(&code) {
        return Ok(());
    }
    let id = response
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = read_body(response, 64 * 1024)?;
    let value = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    Err(Error::Remote(RemoteError::from_body(
        Some(code),
        id.as_deref(),
        &value,
    )))
}
fn json(response: &mut ureq::http::Response<ureq::Body>) -> Result<serde_json::Value, Error> {
    check(response)?;
    let b = read_body(response, 1024 * 1024)?;
    serde_json::from_slice(&b).map_err(|_| local("OpenAI returned invalid JSON."))
}
fn get(agent: &ureq::Agent, url: &str, token: Option<&str>) -> Result<serde_json::Value, Error> {
    if !endpoint(url) {
        return Err(local("The AI endpoint is not permitted."));
    }
    let mut request = agent.get(url).header("Accept", "application/json");
    if let Some(token) = token {
        request = request.header("Authorization", bearer(token)?);
    }
    let mut response = request.call().map_err(|_| {
        local("OpenAI could not be reached securely. No alternative billing route was used.")
    })?;
    json(&mut response)
}
fn form(
    agent: &ureq::Agent,
    url: &str,
    fields: &[(&str, &str)],
) -> Result<serde_json::Value, Error> {
    if !endpoint(url) {
        return Err(local("The account endpoint is not permitted."));
    }
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields.iter().copied())
        .finish();
    let mut response = agent
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .send(body.as_bytes())
        .map_err(|_| local("The ChatGPT account endpoint could not be reached securely."))?;
    if url == complyph_ai::REVOKE {
        check(&mut response)?;
        return Ok(serde_json::json!({"revoked":true}));
    }
    json(&mut response)
}
pub fn run(request: &Request) -> Result<Vec<u8>, Error> {
    let agent = agent();
    let value = match request {
        Request::Exchange { exchange } => {
            auth::validate_redirect(&exchange.redirect_uri)?;
            if exchange.client_id == "dynamic_agent_client"
                || exchange.code.len() > 32768
                || exchange.verifier.len() < 43
                || exchange.verifier.len() > 128
                || exchange.nonce.len() < 32
            {
                return Err(local("The pending OAuth exchange is invalid."));
            }
            let value = form(
                &agent,
                complyph_ai::TOKEN,
                &[
                    ("grant_type", "authorization_code"),
                    ("client_id", &exchange.client_id),
                    ("code", &exchange.code),
                    ("code_verifier", &exchange.verifier),
                    ("redirect_uri", &exchange.redirect_uri),
                    ("resource", complyph_ai::RESOURCE),
                ],
            )?;
            let response = serde_json::from_value(value)
                .map_err(|_| local("The ChatGPT token response is invalid."))?;
            let jwks = get(&agent, complyph_ai::JWKS, None)?;
            serde_json::to_value(auth::finish_exchange(
                exchange,
                response,
                &jwks,
                complyph_ai::now(),
            )?)
            .map_err(|_| local("The verified connection could not be encoded."))?
        }
        Request::Refresh { credentials } => {
            credentials.validate()?;
            let token = credentials
                .refresh_token
                .as_deref()
                .ok_or_else(|| local("This account needs a new sign-in."))?;
            let value = form(
                &agent,
                complyph_ai::TOKEN,
                &[
                    ("grant_type", "refresh_token"),
                    ("client_id", &credentials.identity.client_id),
                    ("refresh_token", token),
                    ("resource", complyph_ai::RESOURCE),
                ],
            )?;
            let response = serde_json::from_value(value)
                .map_err(|_| local("The refreshed ChatGPT token response is invalid."))?;
            let jwks = get(&agent, complyph_ai::JWKS, None)?;
            serde_json::to_value(auth::finish_refresh(
                credentials,
                response,
                &jwks,
                complyph_ai::now(),
            )?)
            .map_err(|_| local("The refreshed connection could not be encoded."))?
        }
        Request::Models { access_token } => serde_json::to_value(credentials::models(&get(
            &agent,
            complyph_ai::MODELS,
            Some(access_token),
        )?)?)
        .map_err(|_| local("The model catalog could not be encoded."))?,
        Request::Infer {
            access_token,
            request,
            approved_sha256,
        } => {
            let body = request.bytes()?;
            if &complyph_ai::hash(&body) != approved_sha256 {
                return Err(local("The AI payload changed after preview approval."));
            }
            let mut response=agent.post(complyph_ai::RESPONSES).header("Authorization",bearer(access_token)?).header("Content-Type","application/json").header("Accept","text/event-stream")
                .send(&body).map_err(|_|local("The approved AI request could not be completed securely. It was not retried or switched to another billing route."))?;
            check(&mut response)?;
            let content_type = response
                .headers()
                .get("content-type")
                .and_then(|s| s.to_str().ok())
                .unwrap_or("");
            if !content_type
                .split(';')
                .next()
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("text/event-stream"))
            {
                return Err(local("OpenAI did not return the required event stream."));
            }
            let completed =
                complyph_ai::stream::read_sse(BufReader::new(response.body_mut().as_reader()))?;
            serde_json::to_value(completed)
                .map_err(|_| local("The completed AI review could not be encoded."))?
        }
        Request::Revoke {
            client_id,
            refresh_token,
        } => form(
            &agent,
            complyph_ai::REVOKE,
            &[
                ("token", refresh_token),
                ("token_type_hint", "refresh_token"),
                ("client_id", client_id),
            ],
        )?,
        Request::Probe { .. } => return Err(local("Isolation probes do not make HTTP requests.")),
    };
    serde_json::to_vec(&value).map_err(|_| local("The AI transport result could not be encoded."))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policy_rejects_other_origins_queries_redirects_private_and_mapped_addresses() {
        for u in [
            "http://api.openai.com/v1/responses",
            "https://api.openai.com/v1/files",
            "https://chatgpt.com/backend-api/codex/responses",
            "https://api.openai.com.evil.invalid/v1/responses",
            "https://api.openai.com/v1/responses?debug=1",
            "https://user@api.openai.com/v1/responses",
        ] {
            assert!(!endpoint(u), "{u}");
        }
        for ip in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.2",
            "169.254.169.254",
            "::1",
            "::ffff:127.0.0.1",
            "fc00::1",
            "2001:db8::1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()));
        }
        assert!(endpoint(complyph_ai::RESPONSES));
        assert!(endpoint(complyph_ai::TOKEN));
        assert!(public_ip("1.1.1.1".parse().unwrap()));
    }
}
