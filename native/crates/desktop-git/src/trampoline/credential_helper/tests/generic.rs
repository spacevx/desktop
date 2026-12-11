use super::{Harness, account, foreground};
use crate::trampoline::tokens::TokenContext;

const HOST_REQUEST: &str = "protocol=https\nhost=git.example.com\n\n";
const ENDPOINT: &str = "https://git.example.com/";

fn background() -> TokenContext {
    TokenContext {
        is_background_task: true,
        ..foreground()
    }
}

fn get(harness: &Harness, context: TokenContext, stdin: &str) -> Option<String> {
    let token = harness.token(context);
    harness.run(&token, "get", stdin)
}

#[test]
fn finds_the_stored_credential_of_a_generic_host() {
    let harness = Harness::new(&[], &[]);
    harness.credentials.insert(ENDPOINT, "mona", "hunter2");
    assert_eq!(
        get(&harness, foreground(), HOST_REQUEST).unwrap(),
        "protocol=https\nhost=git.example.com\nusername=mona\npassword=hunter2\n"
    );
    assert!(harness.prompter.generic_prompts.lock().unwrap().is_empty());
}

#[test]
fn looks_up_the_password_of_the_requested_username() {
    let harness = Harness::new(&[], &[]);
    harness.credentials.insert(ENDPOINT, "mona", "hunter2");
    harness.credentials.passwords.lock().unwrap().insert(
        (ENDPOINT.to_owned(), "lisa".to_owned()),
        "s3cret".to_owned(),
    );
    let stdin = "protocol=https\nhost=git.example.com\nusername=lisa\n\n";
    let output = get(&harness, foreground(), stdin).unwrap();
    assert!(output.ends_with("username=lisa\npassword=s3cret\n"));
}

#[test]
fn prompts_when_no_credential_is_stored() {
    let harness = Harness::new(&[], &[]);
    *harness.prompter.generic_account.lock().unwrap() = Some(account("mona", ENDPOINT));
    let stdin = "protocol=https\nhost=git.example.com\nusername=mona\n\n";
    let output = get(&harness, foreground(), stdin).unwrap();
    assert!(output.ends_with("username=mona\npassword=mona-token\n"));
    assert_eq!(
        harness.prompter.generic_prompts.lock().unwrap().as_slice(),
        [(
            "https://mona@git.example.com/".to_owned(),
            Some("mona".to_owned())
        )]
    );
}

#[test]
fn returns_nothing_when_the_prompt_is_cancelled() {
    let harness = Harness::new(&[], &[]);
    let token = harness.token(foreground());
    assert_eq!(harness.run(&token, "get", HOST_REQUEST), None);
    assert_eq!(harness.prompter.generic_prompts.lock().unwrap().len(), 1);
    assert!(harness.tokens.has_rejected_credentials(token.as_str()));
}

#[test]
fn never_prompts_during_background_work() {
    let harness = Harness::new(&[], &[]);
    *harness.prompter.generic_account.lock().unwrap() = Some(account("mona", ENDPOINT));
    assert_eq!(get(&harness, background(), HOST_REQUEST), None);
    assert!(harness.prompter.generic_prompts.lock().unwrap().is_empty());
}

#[test]
fn stores_and_erases_the_credential_of_a_generic_host() {
    let harness = Harness::new(&[], &[]);
    let token = harness.token(foreground());
    let stdin = "protocol=https\nhost=git.example.com\nusername=mona\npassword=hunter2\n\n";
    assert_eq!(harness.run(&token, "store", stdin), None);
    assert_eq!(
        get(&harness, background(), HOST_REQUEST).unwrap(),
        "protocol=https\nhost=git.example.com\nusername=mona\npassword=hunter2\n"
    );
    assert_eq!(harness.run(&token, "erase", stdin), None);
    assert_eq!(get(&harness, background(), HOST_REQUEST), None);
    assert!(harness.credentials.usernames.lock().unwrap().is_empty());
    assert!(harness.outcomes.lock().unwrap().is_empty());
}

#[test]
fn does_not_store_an_incomplete_credential() {
    let harness = Harness::new(&[], &[]);
    let token = harness.token(foreground());
    let stdin = "protocol=https\nhost=git.example.com\nusername=mona\n\n";
    assert_eq!(harness.run(&token, "store", stdin), None);
    assert!(harness.credentials.passwords.lock().unwrap().is_empty());
}

#[test]
fn never_stores_the_token_of_a_github_account() {
    let harness = Harness::new(&[], &[]);
    let token = harness.token(foreground());
    for host in ["github.com", "octo.ghe.com"] {
        let stdin = format!("protocol=https\nhost={host}\nusername=mona\npassword=token\n\n");
        assert_eq!(harness.run(&token, "store", &stdin), None);
    }
    assert!(harness.credentials.passwords.lock().unwrap().is_empty());
}

#[test]
fn treats_gists_as_a_generic_host() {
    let harness = Harness::new(&[account("mona", "https://api.github.com")], &[]);
    harness
        .credentials
        .insert("https://gist.github.com/", "mona", "gist-token");
    let output = get(
        &harness,
        background(),
        "protocol=https\nhost=gist.github.com\n\n",
    );
    assert!(output.unwrap().ends_with("password=gist-token\n"));
}

#[test]
fn recognizes_an_enterprise_host_from_its_authenticate_header() {
    let harness = Harness::new(&[], &[]);
    harness.credentials.insert(ENDPOINT, "mona", "hunter2");
    let stdin = "protocol=https\nhost=git.example.com\nwwwauth[]=Basic realm=\"GitHub\"\n\n";
    assert_eq!(get(&harness, foreground(), stdin), None);
    assert!(harness.prompter.generic_prompts.lock().unwrap().is_empty());
}

#[test]
fn recognizes_an_enterprise_host_from_a_signed_in_account_or_a_probe() {
    let signed_in = Harness::new(&[account("mona", "https://git.example.com/api/v3")], &[]);
    signed_in.credentials.insert(ENDPOINT, "mona", "hunter2");
    assert_eq!(get(&signed_in, foreground(), HOST_REQUEST), None);

    let probed = Harness::new(&[], &[]);
    probed.credentials.insert(ENDPOINT, "mona", "hunter2");
    *probed.accounts.github_hosts.lock().unwrap() = vec!["git.example.com".to_owned()];
    assert_eq!(get(&probed, foreground(), HOST_REQUEST), None);
}

#[test]
fn treats_plain_http_hosts_as_generic_without_probing_them() {
    let harness = Harness::new(&[], &[]);
    *harness.accounts.github_hosts.lock().unwrap() = vec!["git.example.com".to_owned()];
    harness
        .credentials
        .insert("http://git.example.com/", "mona", "hunter2");
    let output = get(
        &harness,
        background(),
        "protocol=http\nhost=git.example.com\n\n",
    );
    assert!(output.unwrap().ends_with("password=hunter2\n"));
}
