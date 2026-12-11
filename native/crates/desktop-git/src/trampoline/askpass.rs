use std::sync::LazyLock;

use regex::Regex;

const HOST_AUTHENTICITY_PREFIX: &str = "The authenticity of host ";
const KEY_PASSPHRASE_PREFIX: &str = "Enter passphrase for key ";
const USER_PASSWORD_SUFFIX: &str = "'s password: ";

static HOST_AUTHENTICITY: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"^The authenticity of host '([^ ]+) \(([^\)]+)\)' can't be established[^.]*\.\n([^ ]+) key fingerprint is:? ([^\s.]+)\.?\r?\n",
    )
    .ok()
});
static KEY_PASSPHRASE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^Enter passphrase for key '(.+)': $").ok());
static USER_PASSWORD: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^(.+@.+)'s password: $").ok());
static UNIX_DRIVE_PATH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"^/([0-9A-Za-z_])(/.*)$").ok());

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SshHostPrompt {
    pub host: String,
    pub ip: String,
    pub key_type: String,
    pub fingerprint: String,
}

impl SshHostPrompt {
    pub fn parse(prompt: &str) -> Option<Self> {
        let captures = HOST_AUTHENTICITY.as_ref()?.captures(prompt)?;
        let group = |index| captures.get(index).map(|group| group.as_str().to_owned());
        Some(Self {
            host: group(1)?,
            ip: group(2)?,
            key_type: group(3)?,
            fingerprint: group(4)?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AskpassPrompt {
    SshHostAuthenticity(SshHostPrompt),
    SshKeyPassphrase { key_path: String },
    SshUserPassword { username: String },
    Unsupported,
}

fn first_group(pattern: &LazyLock<Option<Regex>>, prompt: &str) -> Option<String> {
    let captures = pattern.as_ref()?.captures(prompt)?;
    Some(captures.get(1)?.as_str().to_owned())
}

fn windows_key_path(key_path: String) -> String {
    let converted = UNIX_DRIVE_PATH
        .as_ref()
        .and_then(|pattern| pattern.captures(&key_path))
        .and_then(|captures| {
            Some(format!(
                "{}:{}",
                captures.get(1)?.as_str(),
                captures.get(2)?.as_str()
            ))
        });
    converted.unwrap_or(key_path)
}

impl AskpassPrompt {
    pub fn classify(prompt: &str) -> Self {
        if prompt.starts_with(HOST_AUTHENTICITY_PREFIX) {
            return SshHostPrompt::parse(prompt)
                .map_or(Self::Unsupported, Self::SshHostAuthenticity);
        }
        if prompt.starts_with(KEY_PASSPHRASE_PREFIX) {
            return first_group(&KEY_PASSPHRASE, prompt).map_or(Self::Unsupported, |key_path| {
                Self::SshKeyPassphrase {
                    key_path: windows_key_path(key_path),
                }
            });
        }
        if prompt.ends_with(USER_PASSWORD_SUFFIX) {
            return first_group(&USER_PASSWORD, prompt).map_or(Self::Unsupported, |username| {
                Self::SshUserPassword { username }
            });
        }
        Self::Unsupported
    }
}

#[cfg(test)]
mod tests {
    use super::{AskpassPrompt, SshHostPrompt};

    fn host(host: &str, ip: &str, key_type: &str, fingerprint: &str) -> SshHostPrompt {
        SshHostPrompt {
            host: host.to_owned(),
            ip: ip.to_owned(),
            key_type: key_type.to_owned(),
            fingerprint: fingerprint.to_owned(),
        }
    }

    #[test]
    fn extracts_info_from_the_bundled_open_ssh_host_key_fingerprint_prompt() {
        let prompt = "The authenticity of host 'my-domain.com (1.2.3.4)' can't be established.\nED25519 key fingerprint is: SHA256:ThisIsAFakeFingerprintForTestingPurposes\nThis key is not known by any other names.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ";
        assert_eq!(
            SshHostPrompt::parse(prompt).unwrap(),
            host(
                "my-domain.com",
                "1.2.3.4",
                "ED25519",
                "SHA256:ThisIsAFakeFingerprintForTestingPurposes"
            )
        );
    }

    #[test]
    fn extracts_info_when_keys_of_a_different_type_are_available() {
        let prompt = "The authenticity of host 'my-domain.com (1.2.3.4)' can't be established\nbut keys of different type are already known for this host.\nED25519 key fingerprint is: SHA256:ThisIsAFakeFingerprintForTestingPurposes\nThis key is not known by any other names.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ";
        assert_eq!(
            SshHostPrompt::parse(prompt).unwrap(),
            host(
                "my-domain.com",
                "1.2.3.4",
                "ED25519",
                "SHA256:ThisIsAFakeFingerprintForTestingPurposes"
            )
        );
    }

    #[test]
    fn rejects_prompts_with_an_empty_fingerprint() {
        for separator in ["is", "is:"] {
            let prompt = format!(
                "The authenticity of host 'my-domain.com (1.2.3.4)' can't be established.\nED25519 key fingerprint {separator} \nThis key is not known by any other names.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? "
            );
            assert_eq!(SshHostPrompt::parse(&prompt), None);
            assert_eq!(AskpassPrompt::classify(&prompt), AskpassPrompt::Unsupported);
        }
    }

    #[test]
    fn extracts_info_from_the_github_host_key_fingerprint() {
        let prompt = "The authenticity of host 'github.com (140.82.121.3)' can't be established.\nRSA key fingerprint is SHA256:nThbg6kXUpJWGl7E1IGOCspRomTxdCARLviKw6E5SY8.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ";
        assert_eq!(
            SshHostPrompt::parse(prompt).unwrap(),
            host(
                "github.com",
                "140.82.121.3",
                "RSA",
                "SHA256:nThbg6kXUpJWGl7E1IGOCspRomTxdCARLviKw6E5SY8"
            )
        );
    }

    #[test]
    fn extracts_info_from_a_fake_host_key_fingerprint() {
        let prompt = "The authenticity of host 'my-domain.com (1.2.3.4)' can't be established.\nFAKE-TYPE key fingerprint is ThisIsAFakeFingerprintForTestingPurposes.\nThis key is not known by any other names.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ";
        let expected = host(
            "my-domain.com",
            "1.2.3.4",
            "FAKE-TYPE",
            "ThisIsAFakeFingerprintForTestingPurposes",
        );
        assert_eq!(SshHostPrompt::parse(prompt).unwrap(), expected);
        let with_other_keys = "The authenticity of host 'my-domain.com (1.2.3.4)' can't be established\nbut keys of different type are already known for this host.\nFAKE-TYPE key fingerprint is ThisIsAFakeFingerprintForTestingPurposes.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ";
        assert_eq!(SshHostPrompt::parse(with_other_keys).unwrap(), expected);
    }

    #[test]
    fn extracts_info_when_the_fingerprint_option_is_not_present() {
        let prompt = "The authenticity of host 'my-domain.com (1.2.3.4)' can't be established.\nFAKE-TYPE key fingerprint is ThisIsAFakeFingerprintForTestingPurposes.\nThis key is not known by any other names.\nAre you sure you want to continue connecting (yes/no)? ";
        assert_eq!(
            AskpassPrompt::classify(prompt),
            AskpassPrompt::SshHostAuthenticity(host(
                "my-domain.com",
                "1.2.3.4",
                "FAKE-TYPE",
                "ThisIsAFakeFingerprintForTestingPurposes"
            ))
        );
    }

    #[test]
    fn classifies_key_passphrase_prompts_and_converts_unix_drive_paths() {
        assert_eq!(
            AskpassPrompt::classify("Enter passphrase for key '/c/Users/mona/.ssh/id_ed25519': "),
            AskpassPrompt::SshKeyPassphrase {
                key_path: "c:/Users/mona/.ssh/id_ed25519".to_owned()
            }
        );
        assert_eq!(
            AskpassPrompt::classify(r"Enter passphrase for key 'C:\Users\mona/.ssh/id_rsa': "),
            AskpassPrompt::SshKeyPassphrase {
                key_path: r"C:\Users\mona/.ssh/id_rsa".to_owned()
            }
        );
        assert_eq!(
            AskpassPrompt::classify("Enter passphrase for key '/home/mona/.ssh/id_rsa': "),
            AskpassPrompt::SshKeyPassphrase {
                key_path: "/home/mona/.ssh/id_rsa".to_owned()
            }
        );
        assert_eq!(
            AskpassPrompt::classify("Enter passphrase for key without quotes: "),
            AskpassPrompt::Unsupported
        );
    }

    #[test]
    fn classifies_user_password_prompts() {
        assert_eq!(
            AskpassPrompt::classify("git@example.com's password: "),
            AskpassPrompt::SshUserPassword {
                username: "git@example.com".to_owned()
            }
        );
        assert_eq!(
            AskpassPrompt::classify("example.com's password: "),
            AskpassPrompt::Unsupported
        );
    }

    #[test]
    fn leaves_https_prompts_to_the_credential_helper() {
        for prompt in [
            "Username for 'https://github.com': ",
            "Password for 'https://mona@github.com': ",
            "",
        ] {
            assert_eq!(AskpassPrompt::classify(prompt), AskpassPrompt::Unsupported);
        }
    }
}
