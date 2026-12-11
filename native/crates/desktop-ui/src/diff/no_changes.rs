use desktop_kit::{
    Availability, Theme,
    illustrations::{self, illustration},
    tokens::{Tokens, diff as metrics},
};
use desktop_state::{RemoteSuggestion, RepositoryState, format_count};
use gpui_kit::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, Role,
    StatefulInteractiveElement, Styled, div, relative,
};

mod editor;

use self::editor::{available_editor_text, editor_row};
use super::{
    inline::InlineBuilder,
    suggested_action::{ActionEmphasis, ActionText, GroupPosition, SuggestedAction},
};

const TITLE: &str = "No local changes";
const DESCRIPTION: &str = "There are no uncommitted changes in this repository. Here are some friendly suggestions for what to do next.";
const TITLE_LINE_HEIGHT: f32 = 1.5;
const CONTROL: &str = "Ctrl";
const SHIFT: &str = "Shift";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Host {
    GitHub,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RemoteCommand {
    Push,
    Pull,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct RemoteAction {
    command: RemoteCommand,
    text: ActionText,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NoChangesModel {
    remote: Option<RemoteAction>,
    reveal: ActionText,
    availability: Availability,
}

fn publish_branch(branch: &str, host: Host) -> RemoteAction {
    let (target, pull_request) = match host {
        Host::GitHub => ("to GitHub ", "open a pull request, "),
        Host::Other => ("", ""),
    };
    let description = InlineBuilder::default()
        .text("The current branch (")
        .reference(branch)
        .text(&format!(
            ") hasn't been published to the remote yet. By publishing it {target}you can share it, {pull_request}and collaborate with others."
        ))
        .build();
    RemoteAction {
        command: RemoteCommand::Push,
        text: ActionText {
            title: "Publish your branch".into(),
            description: Some(description),
            discoverability: InlineBuilder::default()
                .text("Always available in the toolbar or ")
                .shortcut(&[CONTROL, "P"])
                .build(),
            button: "Publish branch".into(),
        },
    }
}

fn pull(branch: &str, remote: &str, behind: u32, host: Host) -> RemoteAction {
    let (noun, article, verb) = if behind == 1 {
        ("commit", "a commit", "does not")
    } else {
        ("commits", "commits", "do not")
    };
    let place = match host {
        Host::GitHub => "GitHub",
        Host::Other => "the remote",
    };
    let description = InlineBuilder::default()
        .text("The current branch (")
        .reference(branch)
        .text(&format!(
            ") has {article} on {place} that {verb} exist on your machine."
        ))
        .build();
    RemoteAction {
        command: RemoteCommand::Pull,
        text: ActionText {
            title: format!(
                "Pull {} {noun} from the {remote} remote",
                format_count(behind)
            )
            .into(),
            description: Some(description),
            discoverability: InlineBuilder::default()
                .text("Always available in the toolbar when there are remote changes or ")
                .shortcut(&[CONTROL, SHIFT, "P"])
                .build(),
            button: format!("Pull {remote}").into(),
        },
    }
}

fn push(remote: &str, ahead: u32, host: Host) -> RemoteAction {
    let commits = if ahead == 1 {
        "1 local commit".to_owned()
    } else {
        format!("{} local commits", format_count(ahead))
    };
    let place = match host {
        Host::GitHub => "GitHub",
        Host::Other => "the remote",
    };
    let description = InlineBuilder::default()
        .text(&format!(
            "You have {commits} waiting to be pushed to {place}."
        ))
        .build();
    let discoverability = InlineBuilder::default()
        .text(
            "Always available in the toolbar when there are local commits waiting to be pushed or ",
        )
        .shortcut(&[CONTROL, "P"])
        .build();
    RemoteAction {
        command: RemoteCommand::Push,
        text: ActionText {
            title: format!("Push commits to the {remote} remote").into(),
            description: Some(description),
            discoverability,
            button: format!("Push {remote}").into(),
        },
    }
}

fn remote_action(suggestion: &RemoteSuggestion, host: Host) -> RemoteAction {
    match suggestion {
        RemoteSuggestion::PublishBranch { branch } => publish_branch(branch.as_str(), host),
        RemoteSuggestion::Pull {
            branch,
            remote,
            behind,
        } => pull(branch.as_str(), remote.as_str(), *behind, host),
        RemoteSuggestion::Push { remote, ahead } => push(remote.as_str(), *ahead, host),
    }
}

fn reveal_text() -> ActionText {
    ActionText {
        title: "View the files of your repository in Explorer".into(),
        description: None,
        discoverability: InlineBuilder::default()
            .text("Repository menu or ")
            .shortcut(&[CONTROL, SHIFT, "F"])
            .build(),
        button: "Show in Explorer".into(),
    }
}

impl NoChangesModel {
    pub(super) fn of(repository: &RepositoryState) -> Self {
        let host = if repository.repository().github_repository.is_some() {
            Host::GitHub
        } else {
            Host::Other
        };
        let suggestion = RemoteSuggestion::of(
            repository.tip(),
            repository.current_remote(),
            repository.ahead_behind(),
        );
        Self {
            remote: suggestion.map(|suggestion| remote_action(&suggestion, host)),
            reveal: reveal_text(),
            availability: if repository.network_activity().is_some() {
                Availability::Disabled
            } else {
                Availability::Enabled
            },
        }
    }
}

fn header(tokens: &Tokens) -> Div {
    let text = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .mr(tokens.spacing_double)
        .child(
            div()
                .text_size(tokens.font_size_xl)
                .font_weight(FontWeight(f32::from(tokens.font_weight_light)))
                .line_height(relative(TITLE_LINE_HEIGHT))
                .child(TITLE),
        )
        .child(DESCRIPTION);
    div()
        .flex()
        .flex_row()
        .items_end()
        .mb(tokens.spacing_double)
        .child(text)
        .child(illustration(illustrations::PAPER_STACK))
}

fn remote_row(
    action: &RemoteAction,
    model: &NoChangesModel,
    repository: &Entity<RepositoryState>,
) -> SuggestedAction {
    let repository = repository.clone();
    let command = action.command;
    SuggestedAction::new("suggested-remote-action", action.text.clone())
        .emphasis(ActionEmphasis::Primary)
        .availability(model.availability)
        .on_click(move |_, _, cx| {
            repository.update(cx, |repository, cx| match command {
                RemoteCommand::Push => repository.push(cx),
                RemoteCommand::Pull => repository.pull(cx),
            });
        })
}

fn reveal_row(
    model: &NoChangesModel,
    position: GroupPosition,
    repository: &Entity<RepositoryState>,
) -> SuggestedAction {
    let repository = repository.clone();
    SuggestedAction::new("suggested-reveal-action", model.reveal.clone())
        .position(position)
        .on_click(move |_, _, cx| {
            cx.open_with_system(repository.read(cx).repository().path.as_path());
        })
}

pub(super) fn render(
    model: &NoChangesModel,
    repository: &Entity<RepositoryState>,
    cx: &App,
) -> AnyElement {
    let tokens = Theme::tokens(cx);
    let primary = model.remote.as_ref().map(|action| {
        div()
            .flex()
            .flex_col()
            .mb(tokens.spacing)
            .child(remote_row(action, model, repository))
    });
    let editor = available_editor_text(cx);
    let count = usize::from(editor.is_some()).saturating_add(1);
    let editor = editor.map(|text| editor_row(text, GroupPosition::of(0, count), repository));
    let reveal = reveal_row(
        model,
        GroupPosition::of(count.saturating_sub(1), count),
        repository,
    );
    let content = div()
        .flex()
        .flex_col()
        .w_full()
        .max_w(metrics::INTERSTITIAL_CONTENT_MAXIMUM_WIDTH)
        .child(header(tokens))
        .children(primary)
        .child(div().flex().flex_col().children(editor).child(reveal));
    div()
        .id("no-changes")
        .role(Role::Group)
        .aria_label(TITLE)
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .items_center()
        .overflow_y_scroll()
        .p(tokens.spacing_quad)
        .bg(tokens.background_color)
        .child(content)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Host, RemoteCommand, publish_branch, pull, push, reveal_text};
    use crate::diff::inline::Inline;

    fn words(items: &[Inline]) -> String {
        items
            .iter()
            .map(|inline| match inline {
                Inline::Word(text) | Inline::Reference(text) => text.replace('\u{a0}', " "),
                Inline::Key(key) => format!("[{key}]"),
                Inline::Separator(text) => (*text).to_owned(),
                Inline::Alert | Inline::Link { .. } | Inline::PreferencesLink(..) => String::new(),
            })
            .collect()
    }

    #[test]
    fn describes_a_pull_with_the_right_plural() {
        let one = pull("main", "origin", 1, Host::Other);
        assert_eq!(one.command, RemoteCommand::Pull);
        assert_eq!(
            one.text.title.as_ref(),
            "Pull 1 commit from the origin remote"
        );
        assert_eq!(
            words(one.text.description.as_deref().unwrap()),
            "The current branch (main) has a commit on the remote that does not exist on your machine."
        );
        let many = pull("main", "origin", 1200, Host::GitHub);
        assert_eq!(
            many.text.title.as_ref(),
            "Pull 1,200 commits from the origin remote"
        );
        assert_eq!(
            words(many.text.description.as_deref().unwrap()),
            "The current branch (main) has commits on GitHub that do not exist on your machine."
        );
        assert_eq!(many.text.button.as_ref(), "Pull origin");
        assert_eq!(
            words(&many.text.discoverability),
            "Always available in the toolbar when there are remote changes or [Ctrl]+[Shift]+[P]"
        );
    }

    #[test]
    fn describes_a_push_with_the_commit_count() {
        let one = push("origin", 1, Host::Other);
        assert_eq!(one.command, RemoteCommand::Push);
        assert_eq!(one.text.title.as_ref(), "Push commits to the origin remote");
        assert_eq!(
            words(one.text.description.as_deref().unwrap()),
            "You have 1 local commit waiting to be pushed to the remote."
        );
        let many = push("origin", 3, Host::GitHub);
        assert_eq!(
            words(many.text.description.as_deref().unwrap()),
            "You have 3 local commits waiting to be pushed to GitHub."
        );
    }

    #[test]
    fn describes_publishing_a_branch() {
        let other = publish_branch("topic", Host::Other);
        assert_eq!(other.command, RemoteCommand::Push);
        assert_eq!(
            words(other.text.description.as_deref().unwrap()),
            "The current branch (topic) hasn't been published to the remote yet. By publishing it you can share it, and collaborate with others."
        );
        let github = publish_branch("topic", Host::GitHub);
        assert_eq!(
            words(github.text.description.as_deref().unwrap()),
            "The current branch (topic) hasn't been published to the remote yet. By publishing it to GitHub you can share it, open a pull request, and collaborate with others."
        );
        assert_eq!(other.text.button.as_ref(), "Publish branch");
    }

    #[test]
    fn points_to_the_repository_menu_for_the_file_manager() {
        let text = reveal_text();
        assert_eq!(
            words(&text.discoverability),
            "Repository menu or [Ctrl]+[Shift]+[F]"
        );
        assert_eq!(text.description, None);
    }
}
