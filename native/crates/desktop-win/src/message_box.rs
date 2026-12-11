use windows::{
    Win32::UI::WindowsAndMessaging::{
        IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_SETFOREGROUND,
        MB_YESNO, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW,
    },
    core::HSTRING,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
    Information,
    Error,
    Question,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageAnswer {
    Accepted,
    Declined,
}

impl MessageKind {
    const fn style(self) -> MESSAGEBOX_STYLE {
        match self {
            Self::Information => MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONINFORMATION.0),
            Self::Error => MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONERROR.0),
            Self::Question => MESSAGEBOX_STYLE(MB_YESNO.0 | MB_ICONQUESTION.0),
        }
    }
}

#[expect(
    unsafe_code,
    reason = "both texts are null-terminated wide strings that outlive the modal call and no owner window is passed"
)]
fn message_box(title: &HSTRING, text: &HSTRING, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, text, title, style) }
}

pub fn show_message(title: &str, text: &str, kind: MessageKind) -> MessageAnswer {
    let style = MESSAGEBOX_STYLE(kind.style().0 | MB_SETFOREGROUND.0);
    let result = message_box(&HSTRING::from(title), &HSTRING::from(text), style);
    match kind {
        MessageKind::Question if result != IDYES => MessageAnswer::Declined,
        MessageKind::Information | MessageKind::Error | MessageKind::Question => {
            MessageAnswer::Accepted
        }
    }
}
