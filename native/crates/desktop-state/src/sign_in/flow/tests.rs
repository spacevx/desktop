use super::*;

fn application() -> OAuthApplication {
    OAuthApplication::current()
}

fn state(text: &str) -> OAuthState {
    OAuthState::from(text.to_owned())
}

fn authorized(code: &str, oauth_state: &str) -> OAuthCallback {
    OAuthCallback::Authorized {
        code: code.to_owned(),
        state: state(oauth_state),
    }
}

fn step(flow: &SignInFlow) -> AuthenticationStep {
    match flow.state() {
        Some(SignInState::Authentication(step)) => step.clone(),
        other => panic!("expected the authentication step, got {other:?}"),
    }
}

fn account(login: &str) -> Account {
    let mut account = Account::anonymous();
    login.clone_into(&mut account.login);
    account
}

#[test]
fn starts_with_no_state() {
    assert_eq!(SignInFlow::default().state(), None);
}

#[test]
fn transitions_to_authentication_for_github_com() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    let step = step(&flow);
    assert_eq!(step.endpoint, DOT_COM_API_ENDPOINT);
    assert_eq!(step.error, None);
    assert!(!step.is_loading);
}

#[test]
fn transitions_to_endpoint_entry_for_enterprise() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    flow.begin_enterprise();
    assert_eq!(
        flow.state(),
        Some(&SignInState::EndpointEntry { error: None })
    );
}

#[test]
fn transitions_to_authentication_for_a_valid_enterprise_url() {
    let mut flow = SignInFlow::default();
    flow.begin_enterprise();
    flow.set_endpoint("https://ghe.example.com");
    assert_eq!(step(&flow).endpoint, "https://ghe.example.com/api/v3");
}

#[test]
fn redirects_github_com_addresses_to_the_dot_com_flow() {
    for address in ["https://github.com", "api.github.com"] {
        let mut flow = SignInFlow::default();
        flow.begin_enterprise();
        flow.set_endpoint(address);
        assert_eq!(step(&flow).endpoint, DOT_COM_API_ENDPOINT);
    }
}

#[test]
fn reports_non_https_urls() {
    let mut flow = SignInFlow::default();
    flow.begin_enterprise();
    flow.set_endpoint("http://ghe.example.com");
    assert_eq!(
        flow.state(),
        Some(&SignInState::EndpointEntry {
            error: Some(
                "Unsupported protocol. Only https is supported when authenticating with GitHub Enterprise instances."
                    .to_owned()
            )
        })
    );
}

#[test]
fn ignores_endpoints_outside_the_endpoint_step() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    flow.set_endpoint("https://ghe.example.com");
    assert_eq!(step(&flow).endpoint, DOT_COM_API_ENDPOINT);
}

#[test]
fn opens_oauth_with_the_required_login_and_signup_disabled() {
    let mut flow = SignInFlow::default();
    flow.begin_for_endpoint(
        "https://ghe.example.com/api/v3".to_owned(),
        Some("mona".to_owned()),
    );
    let url = flow
        .start_browser_authentication(&application(), state("csrf"))
        .unwrap();
    assert!(url.starts_with("https://ghe.example.com/login/oauth/authorize?"));
    assert!(url.contains("login=mona"));
    assert!(url.contains("allow_signup=false"));
    assert!(step(&flow).is_loading);
}

#[test]
fn does_not_resolve_oauth_callbacks_before_browser_authentication() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    assert_eq!(
        flow.callback(&authorized("code", "csrf")),
        CallbackOutcome::Ignored
    );
}

#[test]
fn ignores_an_oauth_callback_with_an_invalid_state() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    flow.start_browser_authentication(&application(), state("csrf"));
    assert_eq!(
        flow.callback(&authorized("code", "other")),
        CallbackOutcome::Ignored
    );
    assert!(step(&flow).is_loading);
}

#[test]
fn surfaces_oauth_error_callbacks_and_stops_loading() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    flow.start_browser_authentication(&application(), state("csrf"));
    let callback = OAuthCallback::Failed {
        error: "access_denied".to_owned(),
        description: Some("The user has denied your application access.".to_owned()),
        state: state("csrf"),
    };
    assert_eq!(flow.callback(&callback), CallbackOutcome::Failed);
    let step = step(&flow);
    assert_eq!(
        step.error.as_deref(),
        Some("The user has denied your application access.")
    );
    assert!(!step.is_loading);
}

#[test]
fn exchanges_the_code_once_per_session() {
    let mut flow = SignInFlow::default();
    flow.begin_for_endpoint(DOT_COM_API_ENDPOINT.to_owned(), Some("mona".to_owned()));
    flow.start_browser_authentication(&application(), state("csrf"));
    let CallbackOutcome::Exchange(exchange) = flow.callback(&authorized("code", "csrf")) else {
        panic!("expected a code exchange");
    };
    assert_eq!(exchange.code, "code");
    assert_eq!(exchange.expected_login.as_deref(), Some("mona"));
    assert_eq!(
        flow.callback(&authorized("code", "csrf")),
        CallbackOutcome::Ignored
    );
    assert_eq!(
        flow.finish(&state("csrf"), Ok(account("mona"))),
        Some(account("mona"))
    );
    assert_eq!(flow.state(), Some(&SignInState::Success));
}

#[test]
fn keeps_the_session_open_after_a_failed_exchange() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    flow.start_browser_authentication(&application(), state("csrf"));
    flow.callback(&authorized("code", "csrf"));
    assert_eq!(flow.finish(&state("csrf"), Err("failed".to_owned())), None);
    let step = step(&flow);
    assert_eq!(step.error.as_deref(), Some("failed"));
    assert!(!step.is_loading);
}

#[test]
fn does_not_authenticate_an_account_resolved_after_the_session_changes() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    flow.start_browser_authentication(&application(), state("csrf"));
    flow.callback(&authorized("code", "csrf"));
    flow.begin_enterprise();
    assert_eq!(flow.finish(&state("csrf"), Ok(account("mona"))), None);
    assert_eq!(
        flow.state(),
        Some(&SignInState::EndpointEntry { error: None })
    );
}

#[test]
fn clears_the_state_back_to_none() {
    let mut flow = SignInFlow::default();
    flow.begin_dot_com();
    flow.reset();
    assert_eq!(flow.state(), None);
}
