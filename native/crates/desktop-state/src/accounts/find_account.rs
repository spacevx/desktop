use desktop_git::{parse_remote, parse_repository_identifier};
use desktop_github::{Account, html_hostname};

pub fn account_for_endpoint<'a>(accounts: &'a [Account], endpoint: &str) -> Option<&'a Account> {
    accounts
        .iter()
        .find(|account| account.endpoint.eq_ignore_ascii_case(endpoint))
}

fn lookup_rank(account: &Account) -> u8 {
    match (account.is_dot_com(), account.has_token()) {
        (true, true) => 0,
        (false, _) => 1,
        (true, false) => 2,
    }
}

pub fn find_account_for_remote_url(
    url: &str,
    accounts: &[Account],
    can_access_repository: &mut dyn FnMut(&Account, &str, &str) -> bool,
) -> Option<Account> {
    let mut candidates = accounts.to_vec();
    candidates.push(Account::anonymous());
    if let Some(remote) = parse_remote(url) {
        let by_host = candidates.iter().find(|account| {
            html_hostname(&account.endpoint).as_deref() == Some(remote.hostname.as_str())
        });
        if let Some(account) = by_host {
            return Some(account.clone());
        }
    }
    let identifier = parse_repository_identifier(url)?;
    candidates.sort_by_key(lookup_rank);
    candidates.into_iter().find(|account| {
        let is_on_host = identifier.hostname.as_ref().is_none_or(|hostname| {
            html_hostname(&account.endpoint).as_deref() == Some(hostname.as_str())
        });
        is_on_host && can_access_repository(account, &identifier.owner, &identifier.name)
    })
}

#[cfg(test)]
mod tests {
    use desktop_github::{DOT_COM_API_ENDPOINT, enterprise_api_url};

    use super::*;

    fn can_access(account: &Account, owner: &str, name: &str) -> bool {
        let is_dot_com = account.endpoint == DOT_COM_API_ENDPOINT;
        let is_private_fixture =
            is_dot_com && account.login == "joan" && owner == "desktop" && name == "repo-fixture";
        let is_public = is_dot_com && owner == "inkscape" && name == "inkscape";
        is_private_fixture || is_public
    }

    fn account(login: &str, endpoint: &str, id: i64, name: &str) -> Account {
        Account {
            login: login.to_owned(),
            endpoint: endpoint.to_owned(),
            token: "deadbeef".to_owned(),
            emails: Vec::new(),
            avatar_url: String::new(),
            id,
            name: name.to_owned(),
            plan: Some("free".to_owned()),
        }
    }

    fn accounts() -> Vec<Account> {
        vec![
            account("joan", DOT_COM_API_ENDPOINT, 1, "GitHub"),
            account(
                "joel",
                &enterprise_api_url("https://github.mycompany.com").unwrap(),
                2,
                "My Company",
            ),
        ]
    }

    fn find(url: &str, accounts: &[Account]) -> Option<Account> {
        find_account_for_remote_url(url, accounts, &mut can_access)
    }

    #[test]
    fn gives_no_account_for_non_github_endpoint() {
        assert_eq!(
            find("https://gitlab.com/inkscape/inkscape.git", &accounts()),
            None
        );
    }

    #[test]
    fn gives_no_account_for_non_existent_github_owner_name_repository() {
        assert_eq!(find("desktop/nonexistent-repo-fixture", &accounts()), None);
    }

    #[test]
    fn finds_the_anonymous_account_for_public_github_owner_name_repository() {
        assert_eq!(find("inkscape/inkscape", &[]), Some(Account::anonymous()));
    }

    #[test]
    fn finds_the_anonymous_account_for_public_repository_on_github_endpoint() {
        assert_eq!(
            find("https://github.com/inkscape/inkscape", &[]),
            Some(Account::anonymous())
        );
    }

    #[test]
    fn finds_the_account_for_github_owner_name_repository() {
        let found = find("inkscape/inkscape", &accounts()).unwrap();
        assert_eq!(found.login, "joan");
    }

    #[test]
    fn finds_the_account_for_github_endpoint() {
        let found = find("https://github.com/inkscape/inkscape.git", &accounts()).unwrap();
        assert_eq!(found.login, "joan");
    }

    #[test]
    fn finds_the_account_for_github_enterprise_endpoint() {
        let found = find(
            "https://github.mycompany.com/inkscape/inkscape.git",
            &accounts(),
        )
        .unwrap();
        assert_eq!(found.login, "joel");
    }

    #[test]
    fn finds_the_account_for_private_github_owner_name_repository() {
        let found = find("desktop/repo-fixture", &accounts()).unwrap();
        assert_eq!(found.login, "joan");
    }

    #[test]
    fn cannot_see_the_private_github_owner_name_repository() {
        assert_eq!(find("desktop/repo-fixture", &[]), None);
    }

    #[test]
    fn finds_the_account_of_an_endpoint() {
        let accounts = accounts();
        assert_eq!(
            account_for_endpoint(&accounts, "https://API.github.com").map(|a| a.login.as_str()),
            Some("joan")
        );
        assert_eq!(
            account_for_endpoint(&accounts, "https://ghe.example.com/api/v3"),
            None
        );
    }
}
