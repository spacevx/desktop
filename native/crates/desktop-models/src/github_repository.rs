#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccountKind {
    User,
    Organization,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Owner {
    pub login: String,
    pub endpoint: String,
    pub id: i64,
    pub kind: Option<AccountKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RepositoryPermission {
    Read,
    Write,
    Admin,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GitHubRepository {
    pub name: String,
    pub owner: Owner,
    pub database_id: i64,
    pub is_private: Option<bool>,
    pub html_url: Option<String>,
    pub clone_url: Option<String>,
    pub has_issues_enabled: Option<bool>,
    pub is_archived: Option<bool>,
    pub permission: Option<RepositoryPermission>,
    pub parent: Option<Box<Self>>,
}

impl GitHubRepository {
    pub fn endpoint(&self) -> &str {
        &self.owner.endpoint
    }

    pub fn full_name(&self) -> String {
        format!("{}/{}", self.owner.login, self.name)
    }

    pub const fn is_fork(&self) -> bool {
        self.parent.is_some()
    }

    pub fn has_write_permission(&self) -> bool {
        self.permission != Some(RepositoryPermission::Read)
    }
}
