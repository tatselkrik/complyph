//! Public-client OAuth with PKCE, fresh state/nonce and verified OpenID identity.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub issuer: String,
    pub subject: String,
    pub email: String,
    pub client_id: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    pub identity: Identity,
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub id_token: String,
    pub scopes: Vec<String>,
    pub expires_at: i64,
    pub nonce: String,
}
impl Credentials {
    pub fn plan_enabled(&self) -> bool {
        ["resource.invoke", "chatgpt.tokens.use.direct"]
            .into_iter()
            .all(|s| self.scopes.iter().any(|v| v == s))
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.identity.issuer != "https://auth.openai.com"
            || self.identity.subject.is_empty()
            || !client_id_valid(&self.identity.client_id)
            || !token_valid(&self.access_token)
            || !token_valid(&self.id_token)
            || self.refresh_token.as_ref().is_some_and(|s| !token_valid(s))
            || self.identity.email.len() > 320
            || self.identity.subject.len() > 1000
            || self.scopes.len() > 32
            || self.scopes.iter().any(|s| s.len() > 160)
        {
            return Err("The saved ChatGPT connection is invalid. Sign in again.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exchange {
    pub client_id: String,
    pub code: String,
    pub verifier: String,
    pub redirect_uri: String,
    pub nonce: String,
    pub expected_subject: Option<String>,
}
pub struct Pending {
    pub state: String,
    pub nonce: String,
    pub verifier: String,
    pub redirect_uri: String,
    pub host_id: String,
    pub client_id: Option<String>,
    pub expected_subject: Option<String>,
    pub id_token_hint: Option<String>,
    pub request_plan_consent: bool,
}
pub const DECLINED: &str = "ChatGPT sign-in was declined or did not finish. No document was sent.";
fn token_valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32768
        && s.is_ascii()
        && !s.chars().any(char::is_control)
        && !s.contains(' ')
}
fn client_id_valid(s: &str) -> bool {
    s != "dynamic_agent_client"
        && !s.is_empty()
        && s.len() <= 512
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c))
}
pub fn validate_redirect(uri: &str) -> Result<url::Url, String> {
    let u = url::Url::parse(uri).map_err(|_| "Invalid local sign-in callback.")?;
    if u.scheme() != "http"
        || u.host_str() != Some("127.0.0.1")
        || u.port().is_none()
        || u.path() != "/auth/callback"
        || u.query().is_some()
        || u.fragment().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return Err(
            "Sign-in requires a numbered 127.0.0.1 loopback callback at /auth/callback.".into(),
        );
    }
    Ok(u)
}
impl Pending {
    pub fn new(
        host_id: String,
        redirect_uri: String,
        previous: Option<&Credentials>,
        registration: Option<&Identity>,
        request_plan_consent: bool,
    ) -> Result<Self, String> {
        validate_redirect(&redirect_uri)?;
        if !host_id.starts_with("urn:uuid:") || host_id.len() != 45 {
            return Err("This installation has no valid stable host identity.".into());
        }
        let identity = previous.map(|c| &c.identity).or(registration);
        if identity.is_some_and(|i| {
            !client_id_valid(&i.client_id) || i.issuer != "https://auth.openai.com"
        }) {
            return Err("The selected account registration is invalid.".into());
        }
        Ok(Self {
            state: crate::random_token()?,
            nonce: crate::random_token()?,
            verifier: crate::random_token()?,
            redirect_uri,
            host_id,
            client_id: identity.map(|i| i.client_id.clone()),
            expected_subject: identity.map(|i| i.subject.clone()),
            id_token_hint: previous.map(|c| c.id_token.clone()),
            request_plan_consent,
        })
    }
    pub fn authorization_url(&self) -> Result<String, String> {
        let mut url = url::Url::parse(crate::AUTHORIZATION).expect("fixed authorization URL");
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()));
        let mut query = url.query_pairs_mut();
        query
            .append_pair(
                "client_id",
                self.client_id.as_deref().unwrap_or("dynamic_agent_client"),
            )
            .append_pair("ext_agent_host_id", &self.host_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("scope", crate::SCOPES)
            .append_pair("resource", crate::RESOURCE)
            .append_pair("state", &self.state)
            .append_pair("nonce", &self.nonce)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge);
        if self.client_id.is_none() {
            query.append_pair("agent_name_hint", "ComplyPH");
        }
        if let Some(hint) = &self.id_token_hint {
            query.append_pair("id_token_hint", hint);
        }
        if self.request_plan_consent {
            query.append_pair("prompt", "consent");
        }
        drop(query);
        Ok(url.into())
    }
    pub fn callback(&self, target: &str) -> Result<Exchange, String> {
        if target.len() > 16384 || !target.starts_with("/auth/callback?") {
            return Err("The sign-in callback path is invalid.".into());
        }
        let url = url::Url::parse(&format!("http://127.0.0.1{target}"))
            .map_err(|_| "Invalid sign-in callback.")?;
        let mut values = std::collections::HashMap::new();
        for (k, v) in url.query_pairs() {
            if values.insert(k.to_string(), v.to_string()).is_some() {
                return Err("The sign-in callback contains repeated parameters.".into());
            }
        }
        if values.get("state") != Some(&self.state) {
            return Err(
                "The sign-in state did not match this attempt. No credentials were changed.".into(),
            );
        }
        if values.contains_key("error") {
            return Err(DECLINED.into());
        }
        let id = match (&self.client_id, values.get("client_id")) {
            (Some(saved), Some(returned)) if saved != returned => {
                return Err(
                    "The callback changed the selected account's client registration.".into(),
                );
            }
            (Some(saved), _) => saved.clone(),
            (None, Some(issued)) if client_id_valid(issued) => issued.clone(),
            _ => return Err("Registration did not return an issued client ID.".into()),
        };
        let code = values
            .get("code")
            .filter(|c| token_valid(c))
            .ok_or("The callback did not contain a valid authorization code.")?;
        Ok(Exchange {
            client_id: id,
            code: code.clone(),
            verifier: self.verifier.clone(),
            redirect_uri: self.redirect_uri.clone(),
            nonce: self.nonce.clone(),
            expected_subject: self.expected_subject.clone(),
        })
    }
}

#[derive(Deserialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub refresh_token: Option<String>,
    pub id_token: Option<String>,
    pub scope: Option<String>,
}
#[derive(Deserialize)]
struct Header {
    alg: String,
    kid: String,
}
#[derive(Deserialize)]
struct Claims {
    iss: String,
    sub: String,
    aud: serde_json::Value,
    exp: i64,
    #[serde(default)]
    iat: Option<i64>,
    #[serde(default)]
    nbf: Option<i64>,
    #[serde(default)]
    nonce: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    azp: Option<String>,
}

pub fn verify_id_token(
    token: &str,
    jwks: &serde_json::Value,
    client_id: &str,
    nonce: Option<&str>,
    expected_subject: Option<&str>,
    now: i64,
) -> Result<Identity, String> {
    if !token_valid(token) || !client_id_valid(client_id) {
        return Err("The OpenID token or client is invalid.".into());
    }
    let parts: Vec<_> = token.split('.').collect();
    if parts.len() != 3 {
        return Err("The OpenID token is not a signed JWT.".into());
    }
    let decode = |s: &str| {
        URL_SAFE_NO_PAD
            .decode(s)
            .map_err(|_| "The OpenID token encoding is invalid.".to_string())
    };
    let header: Header = serde_json::from_slice(&decode(parts[0])?)
        .map_err(|_| "The OpenID signing header is invalid.")?;
    if header.alg != "RS256" || header.kid.is_empty() || header.kid.len() > 200 {
        return Err("The OpenID signing algorithm or key is unsupported.".into());
    }
    let keys = jwks["keys"]
        .as_array()
        .filter(|k| k.len() <= 50)
        .ok_or("The OpenAI key set is invalid.")?;
    let matches: Vec<_> = keys
        .iter()
        .filter(|k| k["kid"].as_str() == Some(&header.kid))
        .collect();
    let [key] = matches.as_slice() else {
        return Err("The OpenID signing key was missing or ambiguous.".into());
    };
    if key["kty"] != "RSA"
        || key.get("alg").is_some_and(|a| a != "RS256")
        || key.get("use").is_some_and(|u| u != "sig")
    {
        return Err("The OpenID key is not an RS256 signing key.".into());
    }
    let modulus = decode(key["n"].as_str().ok_or("Missing OpenID RSA modulus.")?)?;
    let exponent = decode(key["e"].as_str().ok_or("Missing OpenID RSA exponent.")?)?;
    let signature = decode(parts[2])?;
    ring::signature::RsaPublicKeyComponents {
        n: &modulus,
        e: &exponent,
    }
    .verify(
        &ring::signature::RSA_PKCS1_2048_8192_SHA256,
        format!("{}.{}", parts[0], parts[1]).as_bytes(),
        &signature,
    )
    .map_err(|_| "The OpenID signature could not be verified.")?;
    let claims: Claims =
        serde_json::from_slice(&decode(parts[1])?).map_err(|_| "The OpenID claims are invalid.")?;
    let audience_ok = if let Some(a) = claims.aud.as_str() {
        a == client_id
    } else if let Some(a) = claims.aud.as_array() {
        a.iter().any(|v| v.as_str() == Some(client_id))
            && (a.len() == 1 || claims.azp.as_deref() == Some(client_id))
    } else {
        false
    };
    if claims.iss != "https://auth.openai.com"
        || !audience_ok
        || claims
            .azp
            .as_deref()
            .is_some_and(|party| party != client_id)
        || claims.exp <= now
        || claims.iat.is_some_and(|t| t > now + 60)
        || claims.nbf.is_some_and(|t| t > now + 30)
        || claims.sub.is_empty()
        || claims.sub.len() > 1000
        || nonce.is_some_and(|n| claims.nonce.as_deref() != Some(n))
        || expected_subject.is_some_and(|s| claims.sub != s)
    {
        return Err(
            "The OpenID issuer, audience, lifetime, nonce or account did not match this sign-in."
                .into(),
        );
    }
    let email = claims.email.unwrap_or_default();
    if email.len() > 320 {
        return Err("The OpenID account label is oversized.".into());
    }
    Ok(Identity {
        issuer: claims.iss,
        subject: claims.sub,
        email,
        client_id: client_id.into(),
    })
}
pub fn finish_exchange(
    exchange: &Exchange,
    response: TokenResponse,
    jwks: &serde_json::Value,
    now: i64,
) -> Result<Credentials, String> {
    validate_redirect(&exchange.redirect_uri)?;
    let id_token = response
        .id_token
        .as_ref()
        .ok_or("ChatGPT did not return an OpenID identity token.")?;
    let identity = verify_id_token(
        id_token,
        jwks,
        &exchange.client_id,
        Some(&exchange.nonce),
        exchange.expected_subject.as_deref(),
        now,
    )?;
    from_response(identity, response, None, exchange.nonce.clone(), now)
}
pub fn finish_refresh(
    previous: &Credentials,
    response: TokenResponse,
    jwks: &serde_json::Value,
    now: i64,
) -> Result<Credentials, String> {
    let identity = if let Some(id) = &response.id_token {
        let has_nonce = id
            .split('.')
            .nth(1)
            .and_then(|part| URL_SAFE_NO_PAD.decode(part).ok())
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .is_some_and(|claims| claims.get("nonce").is_some());
        verify_id_token(
            id,
            jwks,
            &previous.identity.client_id,
            has_nonce.then_some(previous.nonce.as_str()),
            Some(&previous.identity.subject),
            now,
        )?
    } else {
        previous.identity.clone()
    };
    from_response(
        identity,
        response,
        Some(previous),
        previous.nonce.clone(),
        now,
    )
}
fn from_response(
    identity: Identity,
    response: TokenResponse,
    old: Option<&Credentials>,
    nonce: String,
    now: i64,
) -> Result<Credentials, String> {
    if !response.token_type.eq_ignore_ascii_case("Bearer")
        || response.expires_in <= 0
        || response.expires_in > 86400
    {
        return Err("ChatGPT returned unsupported token type or expiry data.".into());
    }
    let scopes = response
        .scope
        .map(|s| s.split_whitespace().map(str::to_owned).collect())
        .or_else(|| old.map(|c| c.scopes.clone()))
        .ok_or("ChatGPT did not return its granted permissions.")?;
    let next = Credentials {
        identity,
        access_token: response.access_token,
        refresh_token: response
            .refresh_token
            .or_else(|| old.and_then(|c| c.refresh_token.clone())),
        id_token: response
            .id_token
            .or_else(|| old.map(|c| c.id_token.clone()))
            .ok_or("Missing validated identity token.")?,
        scopes,
        expires_at: now + response.expires_in,
        nonce,
    };
    next.validate()?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pkce_callbacks_bind_state_redirect_registration_and_account() {
        let p = Pending::new(
            crate::host_id().unwrap(),
            "http://127.0.0.1:45678/auth/callback".into(),
            None,
            None,
            false,
        )
        .unwrap();
        let u = url::Url::parse(&p.authorization_url().unwrap()).unwrap();
        let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(q["client_id"], "dynamic_agent_client");
        assert_eq!(q["agent_name_hint"], "ComplyPH");
        assert_eq!(
            q["code_challenge"],
            URL_SAFE_NO_PAD.encode(Sha256::digest(p.verifier.as_bytes()))
        );
        assert!(
            p.callback("/auth/callback?code=code&client_id=oaiapp_test&state=wrong")
                .is_err()
        );
        let exchange = p
            .callback(&format!(
                "/auth/callback?code=synthetic_code&state={}&client_id=oaiapp_fixture",
                p.state
            ))
            .unwrap();
        assert_eq!(exchange.client_id, "oaiapp_fixture");
        assert!(
            p.callback(&format!(
                "/auth/callback?code=fixture&state={}&state={}&client_id=oaiapp_fixture",
                p.state, p.state
            ))
            .is_err()
        );
        assert!(validate_redirect("http://localhost:1234/auth/callback").is_err());
        assert!(validate_redirect("http://127.0.0.1:1234/callback").is_err());
        let identity = Identity {
            issuer: "https://auth.openai.com".into(),
            subject: "synthetic_subject".into(),
            email: "fictional@example.invalid".into(),
            client_id: "oaiapp_existing".into(),
        };
        let p = Pending::new(
            crate::host_id().unwrap(),
            "http://127.0.0.1:45678/auth/callback".into(),
            None,
            Some(&identity),
            true,
        )
        .unwrap();
        assert!(
            p.callback(&format!(
                "/auth/callback?code=fixture&state={}&client_id=oaiapp_other",
                p.state
            ))
            .is_err()
        );
        let u = p.authorization_url().unwrap();
        assert!(!u.contains("agent_name_hint"));
        assert!(u.contains("prompt=consent"));
    }
    #[test]
    fn unsigned_and_symmetric_tokens_cannot_be_used_as_openai_identity() {
        for token in [
            "eyJhbGciOiJub25lIiwia2lkIjoieCJ9.e30.",
            "eyJhbGciOiJIUzI1NiIsImtpZCI6IngifQ.e30.eA",
        ] {
            assert!(
                verify_id_token(
                    token,
                    &serde_json::json!({"keys":[]}),
                    "oaiapp_fixture",
                    Some("nonce"),
                    None,
                    0
                )
                .is_err()
            );
        }
    }
}
