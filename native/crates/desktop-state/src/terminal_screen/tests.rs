use super::{
    TerminalAttribute, TerminalAttributes, TerminalColor, TerminalPoint, TerminalScreen,
    TerminalStyle, grid::SCROLLBACK_LINES,
};

fn screen(input: &[u8]) -> TerminalScreen {
    let mut screen = TerminalScreen::new(80);
    screen.feed(input);
    screen
}

fn texts(screen: &TerminalScreen) -> Vec<String> {
    screen
        .lines()
        .iter()
        .map(super::TerminalLine::text)
        .collect()
}

fn style_of(screen: &TerminalScreen, line: usize, run: usize) -> TerminalStyle {
    screen.lines()[line].runs[run].style
}

#[test]
fn starts_with_one_empty_line() {
    let screen = TerminalScreen::new(80);
    assert_eq!(texts(&screen), [""]);
    assert_eq!(screen.plain_text(), "");
}

#[test]
fn converts_line_feeds_to_new_lines() {
    let screen = screen(b"one\ntwo\r\nthree");
    assert_eq!(texts(&screen), ["one", "two", "three"]);
    assert_eq!(screen.plain_text(), "one\ntwo\nthree");
}

#[test]
fn carriage_return_overwrites_the_line() {
    let screen = screen(b"Progress 10%\rProgress 100%\rDone");
    assert_eq!(texts(&screen), ["Doneress 100%"]);
}

#[test]
fn backspace_moves_left() {
    let screen = screen(b"abc\x08X");
    assert_eq!(texts(&screen), ["abX"]);
}

#[test]
fn tab_moves_to_the_next_stop() {
    let screen = screen(b"a\tb\t\tc");
    assert_eq!(texts(&screen), ["a       b               c"]);
}

#[test]
fn wraps_at_the_column_count() {
    let mut screen = TerminalScreen::new(4);
    screen.feed(b"abcdefghij");
    assert_eq!(texts(&screen), ["abcd", "efgh", "ij"]);
    assert_eq!(screen.plain_text(), "abcdefghij");
}

#[test]
fn applies_basic_colours_and_attributes() {
    let screen = screen(b"\x1b[1;31mred\x1b[0m plain \x1b[4;3;7mfancy\x1b[22;23;24;27mback");
    let line = &screen.lines()[0];
    assert_eq!(line.runs.len(), 4);
    let red = style_of(&screen, 0, 0);
    assert_eq!(red.foreground, TerminalColor::Indexed(1));
    assert!(red.has(TerminalAttribute::Bold));
    assert_eq!(style_of(&screen, 0, 1), TerminalStyle::default());
    let fancy = style_of(&screen, 0, 2);
    assert!(fancy.has(TerminalAttribute::Underline));
    assert!(fancy.has(TerminalAttribute::Italic));
    assert!(fancy.has(TerminalAttribute::Inverse));
    assert_eq!(style_of(&screen, 0, 3), TerminalStyle::default());
}

#[test]
fn applies_bright_and_background_colours() {
    let screen = screen(b"\x1b[92;104mA\x1b[39;49;2mB\x1b[43mC");
    let first = style_of(&screen, 0, 0);
    assert_eq!(first.foreground, TerminalColor::Indexed(10));
    assert_eq!(first.background, TerminalColor::Indexed(12));
    let second = style_of(&screen, 0, 1);
    assert_eq!(second.foreground, TerminalColor::Default);
    assert!(second.has(TerminalAttribute::Dim));
    assert_eq!(
        style_of(&screen, 0, 2).background,
        TerminalColor::Indexed(3)
    );
}

#[test]
fn applies_extended_colours() {
    let screen = screen(b"\x1b[38;5;208mA\x1b[48;2;1;2;3mB\x1b[38:2::4:5:6mC\x1b[38:5:99mD");
    assert_eq!(
        style_of(&screen, 0, 0).foreground,
        TerminalColor::Indexed(208)
    );
    assert_eq!(
        style_of(&screen, 0, 1).background,
        TerminalColor::Rgb(1, 2, 3)
    );
    assert_eq!(
        style_of(&screen, 0, 2).foreground,
        TerminalColor::Rgb(4, 5, 6)
    );
    assert_eq!(
        style_of(&screen, 0, 3).foreground,
        TerminalColor::Indexed(99)
    );
}

#[test]
fn empty_sgr_resets() {
    let screen = screen(b"\x1b[31mA\x1b[mB");
    assert_eq!(style_of(&screen, 0, 1), TerminalStyle::default());
}

#[test]
fn erases_in_line() {
    assert_eq!(texts(&screen(b"abcdef\x1b[3D\rab\x1b[K")), ["ab"]);
    assert_eq!(texts(&screen(b"abcdef\rabc\x1b[1K")), ["    ef"]);
    assert_eq!(texts(&screen(b"abcdef\x1b[2Kx")), ["      x"]);
}

#[test]
fn ignores_cursor_visibility_and_unknown_sequences() {
    let screen = screen(b"\x1b[?25lhi\x1b[?25h\x1b]0;title\x07\x1b[5A there\x1bc");
    assert_eq!(texts(&screen), ["hi there"]);
}

#[test]
fn handles_sequences_and_characters_split_across_chunks() {
    let mut screen = TerminalScreen::new(80);
    let input = "\x1b[32mgr\u{e9}en\x1b[0m done".as_bytes();
    for byte in input {
        screen.feed(std::slice::from_ref(byte));
    }
    assert_eq!(texts(&screen), ["gr\u{e9}en done"]);
    assert_eq!(
        style_of(&screen, 0, 0).foreground,
        TerminalColor::Indexed(2)
    );
}

#[test]
fn keeps_lines_in_sync_across_feeds() {
    let mut screen = TerminalScreen::new(80);
    screen.feed(b"Running pre-commit hook...\n");
    screen.feed(b"\x1b[33mchecking\x1b[0m");
    screen.feed(b" ok\npre-commit hook done\n");
    assert_eq!(
        texts(&screen),
        [
            "Running pre-commit hook...",
            "checking ok",
            "pre-commit hook done",
            ""
        ]
    );
}

#[test]
fn limits_the_scrollback() {
    let mut screen = TerminalScreen::new(80);
    for index in 0..(SCROLLBACK_LINES + 20) {
        screen.feed(format!("line {index}\n").as_bytes());
    }
    assert_eq!(screen.lines().len(), SCROLLBACK_LINES);
    assert_eq!(screen.lines()[0].text(), "line 21");
    assert_eq!(screen.lines()[SCROLLBACK_LINES - 1].text(), "");
}

#[test]
fn selects_text_between_points_in_any_order() {
    let screen = screen(b"first line\nsecond line\nthird");
    let start = TerminalPoint { line: 0, column: 6 };
    let end = TerminalPoint { line: 2, column: 3 };
    assert_eq!(screen.selected_text(start, end), "line\nsecond line\nthi");
    assert_eq!(screen.selected_text(end, start), "line\nsecond line\nthi");
}

#[test]
fn attributes_combine() {
    let attributes = TerminalAttributes::default()
        .with(TerminalAttribute::Bold)
        .with(TerminalAttribute::Dim);
    assert!(attributes.contains(TerminalAttribute::Bold));
    assert!(attributes.contains(TerminalAttribute::Dim));
    assert!(!attributes.contains(TerminalAttribute::Italic));
}

#[test]
fn reports_the_changed_lines() {
    let mut screen = TerminalScreen::new(80);
    let first = screen.feed(b"a\nb\n");
    assert_eq!(first.first_changed_line, 0);
    let second = screen.feed(b"c");
    assert_eq!(second.first_changed_line, 2);
    assert_eq!(second.removed_lines, 0);
}
