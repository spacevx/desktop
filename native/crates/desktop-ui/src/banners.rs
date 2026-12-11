mod cherry_pick;
mod merge;
mod rebase;
mod rewrite;

use desktop_kit::{Banner as BannerFrame, BannerPresence};
use desktop_state::{AppState, Banner, BannerDismissal};
use gpui_kit::{
    AnyElement, Context, IntoElement, ParentElement, Render, Styled, Subscription, Task, Window,
    div,
};

pub(crate) struct BannerArea {
    current: Option<Banner>,
    last: Option<Banner>,
    dismissal_task: Option<Task<()>>,
    _subscription: Subscription,
}

const fn element_id(banner: &Banner) -> &'static str {
    match banner {
        Banner::SuccessfulMerge { .. }
        | Banner::SuccessfulRebase { .. }
        | Banner::CommitsRewritten(_) => "successful",
        Banner::BranchAlreadyUpToDate { .. } => "successful-merge",
        Banner::MergeConflictsFound { .. } => "merge-conflicts-banner",
        Banner::ConflictsFound(_) => "conflicts-found-banner",
        Banner::CherryPick(banner) => banner.element_id(),
    }
}

fn dismiss(banner: &Banner, cx: &mut gpui_kit::App) {
    AppState::global(cx).update(cx, |state, cx| state.dismiss_banner(banner, cx));
}

impl BannerArea {
    pub(crate) fn new(cx: &mut Context<'_, Self>) -> Self {
        let app_state = AppState::global(cx);
        let subscription = cx.observe(&app_state, |this, _, cx| this.synchronize(cx));
        let mut this = Self {
            current: None,
            last: None,
            dismissal_task: None,
            _subscription: subscription,
        };
        this.synchronize(cx);
        this
    }

    fn synchronize(&mut self, cx: &mut Context<'_, Self>) {
        let banner = AppState::global(cx).read(cx).banner().cloned();
        if banner == self.current {
            return;
        }
        if let Some(previous) = self.current.take() {
            self.last = Some(previous);
        }
        self.dismissal_task = banner
            .as_ref()
            .and_then(|banner| Self::schedule_dismissal(banner, cx));
        self.current = banner;
        cx.notify();
    }

    fn schedule_dismissal(banner: &Banner, cx: &Context<'_, Self>) -> Option<Task<()>> {
        let BannerDismissal::Dismissable {
            timeout: Some(timeout),
        } = banner.dismissal()
        else {
            return None;
        };
        let banner = banner.clone();
        Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(timeout).await;
            cx.update(|cx| dismiss(&banner, cx));
        }))
    }

    fn frame(banner: &Banner, presence: BannerPresence) -> AnyElement {
        let content = merge::content(banner.clone());
        let frame = BannerFrame::new(element_id(banner)).presence(presence);
        let frame = match banner.dismissal() {
            BannerDismissal::Dismissable { .. } => {
                let dismissed = banner.clone();
                frame.on_dismissed(move |_event, _window, cx| dismiss(&dismissed, cx))
            }
            BannerDismissal::OnlyByAction => frame,
        };
        frame.child(content).into_any_element()
    }
}

impl Render for BannerArea {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<'_, Self>) -> impl IntoElement {
        let shown = match (&self.current, &self.last) {
            (Some(current), _) => Some(Self::frame(current, BannerPresence::Shown)),
            (None, Some(last)) => Some(Self::frame(last, BannerPresence::Dismissed)),
            (None, None) => None,
        };
        div().flex().flex_col().flex_none().children(shown)
    }
}
