//! Public, synthetic signing fixture. This key must never be used for authentication.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use complyph_ai::auth::*;
use serde_json::{Value, json};
fn jwks() -> Value {
    serde_json::from_str(include_str!("fixtures/jwks.json")).unwrap()
}
fn claims() -> Value {
    json!({"iss":"https://auth.openai.com","sub":"synthetic-subject","aud":"oaiapp_fixture","nonce":"synthetic-nonce","exp":2000,"iat":900,"email":"fictional@example.invalid"})
}
fn signed(claims: &Value) -> String {
    let pair =
        ring::signature::RsaKeyPair::from_pkcs8(include_bytes!("fixtures/SYNTHETIC-TEST-ONLY.pk8"))
            .unwrap();
    let input = format!(
        "{}.{}",
        B64.encode(br#"{"alg":"RS256","kid":"SYNTHETIC-TEST-ONLY"}"#),
        B64.encode(serde_json::to_vec(claims).unwrap())
    );
    let mut signature = vec![0; pair.public().modulus_len()];
    pair.sign(
        &ring::signature::RSA_PKCS1_SHA256,
        &ring::rand::SystemRandom::new(),
        input.as_bytes(),
        &mut signature,
    )
    .unwrap();
    format!("{input}.{}", B64.encode(signature))
}
fn response(token: Option<String>, scope: Option<&str>) -> TokenResponse {
    TokenResponse {
        access_token: "synthetic_access".into(),
        token_type: "Bearer".into(),
        expires_in: 3600,
        refresh_token: Some("synthetic_rotated_refresh".into()),
        id_token: token,
        scope: scope.map(str::to_owned),
    }
}
#[test]
fn signed_identity_binds_issuer_account_audience_nonce_lifetime_and_signature() {
    let token = signed(&claims());
    assert!(
        verify_id_token(
            &token,
            &jwks(),
            "oaiapp_fixture",
            Some("synthetic-nonce"),
            Some("synthetic-subject"),
            1000
        )
        .is_ok()
    );
    for (key, value) in [
        ("iss", json!("https://evil.invalid")),
        ("aud", json!("oaiapp_other")),
        ("azp", json!("oaiapp_other")),
        ("nonce", json!("wrong")),
        ("sub", json!("another-subject")),
        ("exp", json!(999)),
        ("iat", json!(3000)),
    ] {
        let mut c = claims();
        c[key] = value;
        assert!(
            verify_id_token(
                &signed(&c),
                &jwks(),
                "oaiapp_fixture",
                Some("synthetic-nonce"),
                Some("synthetic-subject"),
                1000
            )
            .is_err(),
            "{key}"
        );
    }
    let mut token = token.into_bytes();
    let last = token.len() - 8;
    token[last] = if token[last] == b'a' { b'b' } else { b'a' };
    assert!(
        verify_id_token(
            std::str::from_utf8(&token).unwrap(),
            &jwks(),
            "oaiapp_fixture",
            Some("synthetic-nonce"),
            None,
            1000
        )
        .is_err()
    );
    let mut multiple = claims();
    multiple["aud"] = json!(["oaiapp_fixture", "other"]);
    assert!(
        verify_id_token(
            &signed(&multiple),
            &jwks(),
            "oaiapp_fixture",
            Some("synthetic-nonce"),
            None,
            1000
        )
        .is_err()
    );
    multiple["azp"] = json!("oaiapp_fixture");
    assert!(
        verify_id_token(
            &signed(&multiple),
            &jwks(),
            "oaiapp_fixture",
            Some("synthetic-nonce"),
            None,
            1000
        )
        .is_ok()
    );
}
#[test]
fn identity_without_plan_scope_cannot_enable_inference_and_refresh_keeps_registration() {
    let exchange = Exchange {
        client_id: "oaiapp_fixture".into(),
        code: "synthetic-code".into(),
        verifier: "synthetic-verifier".into(),
        redirect_uri: "http://127.0.0.1:12345/auth/callback".into(),
        nonce: "synthetic-nonce".into(),
        expected_subject: None,
    };
    let identity_only = finish_exchange(
        &exchange,
        response(Some(signed(&claims())), Some("openid profile email")),
        &jwks(),
        1000,
    )
    .unwrap();
    assert!(!identity_only.plan_enabled());
    let prior = finish_exchange(
        &exchange,
        response(Some(signed(&claims())), Some(complyph_ai::SCOPES)),
        &jwks(),
        1000,
    )
    .unwrap();
    assert!(prior.plan_enabled());
    let next = finish_refresh(&prior, response(None, None), &jwks(), 1100).unwrap();
    assert_eq!(prior.identity, next.identity);
    assert_eq!(
        next.refresh_token.as_deref(),
        Some("synthetic_rotated_refresh")
    );
    assert_eq!(prior.id_token, next.id_token);
    assert_eq!(prior.scopes, next.scopes);
    let mut changed = claims();
    changed["sub"] = json!("wrong-account");
    assert!(
        finish_refresh(
            &prior,
            response(Some(signed(&changed)), None),
            &jwks(),
            1100
        )
        .is_err()
    );
    let mut no_nonce = claims();
    no_nonce.as_object_mut().unwrap().remove("nonce");
    assert!(
        finish_refresh(
            &prior,
            response(Some(signed(&no_nonce)), None),
            &jwks(),
            1100
        )
        .is_ok()
    );
    let mut wrong_nonce = claims();
    wrong_nonce["nonce"] = json!("wrong");
    assert!(
        finish_refresh(
            &prior,
            response(Some(signed(&wrong_nonce)), None),
            &jwks(),
            1100
        )
        .is_err()
    );
}
