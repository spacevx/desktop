const SEPARATOR: char = '+';
const DISPLAY_SEPARATOR: &str = "+";
const KEYSTROKE_SEPARATOR: &str = "-";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Modifier {
    Control,
    Shift,
    Alt,
}

impl Modifier {
    fn parse(part: &str) -> Option<Self> {
        match part.to_ascii_lowercase().as_str() {
            "cmdorctrl" | "commandorcontrol" | "ctrl" | "control" => Some(Self::Control),
            "shift" => Some(Self::Shift),
            "alt" => Some(Self::Alt),
            _ => None,
        }
    }

    const fn display_name(self) -> &'static str {
        match self {
            Self::Control => "Ctrl",
            Self::Shift => "Shift",
            Self::Alt => "Alt",
        }
    }

    const fn keystroke_name(self) -> &'static str {
        match self {
            Self::Control => "ctrl",
            Self::Shift => "shift",
            Self::Alt => "alt",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Accelerator(&'static str);

impl Accelerator {
    pub(crate) const fn new(electron_notation: &'static str) -> Self {
        Self(electron_notation)
    }

    pub(crate) fn display_text(self) -> String {
        let parts: Vec<&str> = self
            .0
            .split(SEPARATOR)
            .map(|part| Modifier::parse(part).map_or(part, Modifier::display_name))
            .collect();
        parts.join(DISPLAY_SEPARATOR)
    }

    pub(crate) fn keystroke(self) -> String {
        let parts: Vec<String> = self
            .0
            .split(SEPARATOR)
            .map(|part| {
                Modifier::parse(part).map_or_else(
                    || part.to_ascii_lowercase(),
                    |modifier| modifier.keystroke_name().to_owned(),
                )
            })
            .collect();
        parts.join(KEYSTROKE_SEPARATOR)
    }
}

#[cfg(test)]
mod tests {
    use super::Accelerator;

    #[test]
    fn formats_modifiers_the_way_windows_names_them() {
        assert_eq!(Accelerator::new("CmdOrCtrl+N").display_text(), "Ctrl+N");
        assert_eq!(
            Accelerator::new("CmdOrCtrl+Shift+O").display_text(),
            "Ctrl+Shift+O"
        );
        assert_eq!(
            Accelerator::new("CommandOrControl+Z").display_text(),
            "Ctrl+Z"
        );
        assert_eq!(Accelerator::new("Control+Y").display_text(), "Ctrl+Y");
        assert_eq!(
            Accelerator::new("CmdOrCtrl+Shift+Alt+A").display_text(),
            "Ctrl+Shift+Alt+A"
        );
    }

    #[test]
    fn keeps_plain_keys_as_written() {
        assert_eq!(Accelerator::new("F11").display_text(), "F11");
        assert_eq!(Accelerator::new("Alt+F4").display_text(), "Alt+F4");
        assert_eq!(Accelerator::new("Ctrl+`").display_text(), "Ctrl+`");
        assert_eq!(Accelerator::new("CmdOrCtrl+,").display_text(), "Ctrl+,");
        assert_eq!(Accelerator::new("CmdOrCtrl+=").display_text(), "Ctrl+=");
        assert_eq!(Accelerator::new("CmdOrCtrl+-").display_text(), "Ctrl+-");
        assert_eq!(
            Accelerator::new("CmdOrCtrl+Backspace").display_text(),
            "Ctrl+Backspace"
        );
    }

    #[test]
    fn converts_to_the_keystroke_notation_of_the_key_bindings() {
        assert_eq!(Accelerator::new("CmdOrCtrl+N").keystroke(), "ctrl-n");
        assert_eq!(
            Accelerator::new("CmdOrCtrl+Shift+Backspace").keystroke(),
            "ctrl-shift-backspace"
        );
        assert_eq!(
            Accelerator::new("CmdOrCtrl+Alt+W").keystroke(),
            "ctrl-alt-w"
        );
        assert_eq!(Accelerator::new("CmdOrCtrl+-").keystroke(), "ctrl--");
        assert_eq!(Accelerator::new("F11").keystroke(), "f11");
        assert_eq!(Accelerator::new("Alt+F4").keystroke(), "alt-f4");
    }
}
