#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Foldout {
    Repository,
    Branch,
    AppMenu,
    PushPull,
    Worktree,
}
