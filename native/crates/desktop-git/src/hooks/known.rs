const KNOWN_HOOKS: [&str; 28] = [
    "applypatch-msg",
    "pre-applypatch",
    "post-applypatch",
    "pre-commit",
    "pre-merge-commit",
    "prepare-commit-msg",
    "commit-msg",
    "post-commit",
    "pre-rebase",
    "post-checkout",
    "post-merge",
    "pre-push",
    "pre-receive",
    "update",
    "proc-receive",
    "post-receive",
    "post-update",
    "reference-transaction",
    "push-to-checkout",
    "pre-auto-gc",
    "post-rewrite",
    "sendemail-validate",
    "fsmonitor-watchman",
    "p4-changelist",
    "p4-prepare-changelist",
    "p4-post-changelist",
    "p4-pre-submit",
    "post-index-change",
];

const IGNORED_ON_FAILURE_HOOKS: [&str; 6] = [
    "post-applypatch",
    "post-commit",
    "post-checkout",
    "post-merge",
    "pre-auto-gc",
    "post-rewrite",
];

const EXCLUDED_VARIABLES: [&str; 7] = [
    "GIT_SYSTEM_CONFIG",
    "GIT_EXEC_PATH",
    "GIT_TEMPLATE_DIR",
    "GIT_CONFIG_PARAMETERS",
    "GIT_ASKPASS",
    "GIT_SSH_COMMAND",
    "GIT_USER_AGENT",
];

const SAFE_PREFIXES: [&str; 2] = ["GIT_", "GITHEAD_"];

pub(crate) const AUTO_GC_HOOK: &str = "pre-auto-gc";

pub(crate) fn is_known_hook(name: &str) -> bool {
    KNOWN_HOOKS.contains(&name)
}

pub(crate) fn is_failure_ignored(name: &str) -> bool {
    IGNORED_ON_FAILURE_HOOKS.contains(&name)
}

pub(crate) fn safe_variables(variables: &[(String, String)]) -> Vec<(String, String)> {
    variables
        .iter()
        .filter(|(key, _)| {
            SAFE_PREFIXES.iter().any(|prefix| key.starts_with(prefix))
                && !EXCLUDED_VARIABLES.contains(&key.as_str())
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{is_failure_ignored, is_known_hook, safe_variables};

    fn pair(key: &str, value: &str) -> (String, String) {
        (key.to_owned(), value.to_owned())
    }

    #[test]
    fn keeps_only_git_variables_that_are_not_excluded() {
        let variables = [
            pair("GIT_INDEX_FILE", "index.lock"),
            pair("GITHEAD_1234", "feature"),
            pair("GIT_EXEC_PATH", "/libexec"),
            pair("GIT_CONFIG_PARAMETERS", "'core.hooksPath=x'"),
            pair("GIT_ASKPASS", "trampoline"),
            pair("DESKTOP_PORT", "1234"),
            pair("PROCESS_PROXY_TOKEN", "secret"),
            pair("PATH", "C:\\Windows"),
            pair("git_lowercase", "kept out"),
        ];
        assert_eq!(
            safe_variables(&variables),
            [
                pair("GIT_INDEX_FILE", "index.lock"),
                pair("GITHEAD_1234", "feature")
            ]
        );
    }

    #[test]
    fn knows_the_hooks_git_runs_and_those_whose_failure_is_ignored() {
        assert!(is_known_hook("pre-commit"));
        assert!(is_known_hook("post-index-change"));
        assert!(!is_known_hook("pre-commit.sample"));
        assert!(is_failure_ignored("post-commit"));
        assert!(!is_failure_ignored("pre-commit"));
    }
}
