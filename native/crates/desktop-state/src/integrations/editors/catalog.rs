use super::{EditorDefinition, ExecutableSource, KeyScope, KeySource, UninstallKey};

const fn user(name: &'static str) -> UninstallKey {
    UninstallKey(KeyScope::CurrentUser, name)
}

const fn machine(name: &'static str) -> UninstallKey {
    UninstallKey(KeyScope::LocalMachine, name)
}

const fn wow64(name: &'static str) -> UninstallKey {
    UninstallKey(KeyScope::Wow64LocalMachine, name)
}

const fn editor(
    name: &'static str,
    keys: KeySource,
    location: ExecutableSource,
    display_names: &'static [&'static str],
    publishers: &'static [&'static str],
) -> EditorDefinition {
    EditorDefinition {
        name,
        keys,
        location,
        display_names,
        publishers,
    }
}

const fn shims(paths: &'static [&'static [&'static str]]) -> ExecutableSource {
    ExecutableSource::InstallLocation(paths)
}

const JETBRAINS: &[&str] = &["JetBrains s.r.o."];
const MICROSOFT: &[&str] = &["Microsoft Corporation"];

const fn jetbrains(
    name: &'static str,
    product: &'static str,
    executables: &'static [&'static [&'static str]],
    display_names: &'static [&'static str],
) -> EditorDefinition {
    editor(
        name,
        KeySource::JetBrains(product),
        shims(executables),
        display_names,
        JETBRAINS,
    )
}

const VISUAL_STUDIO_CODE: EditorDefinition = editor(
    "Visual Studio Code",
    KeySource::Fixed(&[
        user("{771FD6B0-FA20-440A-A002-3B3BAC16DC50}_is1"),
        user("{D628A17A-9713-46BF-8D57-E671B46A741E}_is1"),
        user("{D9E514E7-1A56-452D-9337-2990C0DC4310}_is1"),
        machine("{EA457B21-F73E-494C-ACAB-524FDE069978}_is1"),
        wow64("{F8A2A208-72B3-4D61-95FC-8A65D340689B}_is1"),
        machine("{A5270FC5-65AD-483E-AC30-2C276B63D0AC}_is1"),
    ]),
    shims(&[&["code.exe"]]),
    &["Microsoft Visual Studio Code"],
    MICROSOFT,
);

const VISUAL_STUDIO_CODE_INSIDERS: EditorDefinition = editor(
    "Visual Studio Code (Insiders)",
    KeySource::Fixed(&[
        user("{217B4C08-948D-4276-BFBB-BEE930AE5A2C}_is1"),
        user("{26F4A15E-E392-4887-8C09-7BC55712FD5B}_is1"),
        user("{69BD8F7B-65EB-4C6F-A14E-44CFA83712C0}_is1"),
        machine("{1287CAD5-7C8D-410D-88B9-0D1EE4A83FF2}_is1"),
        wow64("{C26E74D1-022E-4238-8B9D-1E7564A36CC9}_is1"),
        machine("{0AEDB616-9614-463B-97D7-119DD86CCA64}_is1"),
    ]),
    shims(&[&["Code - Insiders.exe"]]),
    &["Microsoft Visual Studio Code Insiders"],
    MICROSOFT,
);

const VSCODIUM: EditorDefinition = editor(
    "VSCodium",
    KeySource::Fixed(&[
        user("{2E1F05D1-C245-4562-81EE-28188DB6FD17}_is1"),
        user("{0FD05EB4-651E-4E78-A062-515204B47A3A}_is1"),
        user("{57FD70A5-1B8D-4875-9F40-C5553F094828}_is1"),
        machine("{88DA3577-054F-4CA1-8122-7D820494CFFB}_is1"),
        wow64("{763CBF88-25C6-4B10-952F-326AE657F16B}_is1"),
        machine("{67DEE444-3D04-4258-B92A-BC1F0FF2CAE4}_is1"),
        user("{C6065F05-9603-4FC4-8101-B9781A25D88E}}_is1"),
        user("{3AEBF0C8-F733-4AD4-BADE-FDB816D53D7B}_is1"),
        machine("{D77B7E06-80BA-4137-BCF4-654B95CCEBC5}_is1"),
        wow64("{E34003BB-9E10-4501-8C11-BE3FAA83F23F}_is1"),
        machine("{D1ACE434-89C5-48D1-88D3-E2991DF85475}_is1"),
    ]),
    shims(&[&["VSCodium.exe"]]),
    &["VSCodium"],
    &["VSCodium", "Microsoft Corporation"],
);

const VSCODIUM_INSIDERS: EditorDefinition = editor(
    "VSCodium (Insiders)",
    KeySource::Fixed(&[
        user("{20F79D0D-A9AC-4220-9A81-CE675FFB6B41}_is1"),
        user("{ED2E5618-3E7E-4888-BF3C-A6CCC84F586F}_is1"),
        user("{2E362F92-14EA-455A-9ABD-3E656BBBFE71}_is1"),
        machine("{B2E0DDB2-120E-4D34-9F7E-8C688FF839A2}_is1"),
        wow64("{EF35BB36-FA7E-4BB9-B7DA-D1E09F2DA9C9}_is1"),
        machine("{44721278-64C6-4513-BC45-D48E07830599}_is1"),
    ]),
    shims(&[&["VSCodium - Insiders.exe"]]),
    &["VSCodium Insiders", "VSCodium (Insiders)"],
    &["VSCodium"],
);

const SLICK_EDIT: EditorDefinition = editor(
    "SlickEdit",
    KeySource::Fixed(&[
        machine("{18406187-F49E-4822-CAF2-1D25C0C83BA2}"),
        wow64("{18006187-F49E-4822-CAF2-1D25C0C83BA2}"),
        machine("{18606187-F49E-4822-CAF2-1D25C0C83BA2}"),
        wow64("{18206187-F49E-4822-CAF2-1D25C0C83BA2}"),
        machine("{15406187-F49E-4822-CAF2-1D25C0C83BA2}"),
        wow64("{15006187-F49E-4822-CAF2-1D25C0C83BA2}"),
        machine("{10C06187-F49E-4822-CAF2-1D25C0C83BA2}"),
        machine("{10406187-F49E-4822-CAF2-1D25C0C83BA2}"),
        machine("{0DC06187-F49E-4822-CAF2-1D25C0C83BA2}"),
        machine("{0D406187-F49E-4822-CAF2-1D25C0C83BA2}"),
        machine("{7CC0E567-ACD6-41E8-95DA-154CEEDB0A18}"),
    ]),
    shims(&[&["win", "vs.exe"]]),
    &["SlickEdit"],
    &["SlickEdit Inc."],
);

const CLASSIC_EDITORS: [EditorDefinition; 6] = [
    editor(
        "Sublime Text",
        KeySource::Fixed(&[machine("Sublime Text_is1"), machine("Sublime Text 3_is1")]),
        shims(&[&["subl.exe"]]),
        &["Sublime Text"],
        &["Sublime HQ Pty Ltd"],
    ),
    editor(
        "Brackets",
        KeySource::Fixed(&[wow64("{4F3B6E8C-401B-4EDE-A423-6481C239D6FF}")]),
        shims(&[&["Brackets.exe"]]),
        &["Brackets"],
        &["brackets.io"],
    ),
    editor(
        "ColdFusion Builder",
        KeySource::Fixed(&[
            machine("Adobe ColdFusion Builder 3_is1"),
            machine("Adobe ColdFusion Builder 2016"),
        ]),
        shims(&[&["CFBuilder.exe"]]),
        &["Adobe ColdFusion Builder"],
        &["Adobe Systems Incorporated"],
    ),
    editor(
        "Typora",
        KeySource::Fixed(&[
            machine("{37771A20-7167-44C0-B322-FD3E54C56156}_is1"),
            wow64("{37771A20-7167-44C0-B322-FD3E54C56156}_is1"),
        ]),
        shims(&[&["typora.exe"]]),
        &["Typora"],
        &["typora.io"],
    ),
    SLICK_EDIT,
    editor(
        "Aptana Studio 3",
        KeySource::Fixed(&[wow64("{2D6C1116-78C6-469C-9923-3E549218773F}")]),
        shims(&[&["AptanaStudio3.exe"]]),
        &["Aptana Studio"],
        &["Appcelerator"],
    ),
];

const MIDDLE_EDITORS: [EditorDefinition; 5] = [
    jetbrains(
        "JetBrains Webstorm",
        "WebStorm",
        &[&["bin", "webstorm64.exe"], &["bin", "webstorm.exe"]],
        &["WebStorm"],
    ),
    jetbrains(
        "JetBrains PhpStorm",
        "PhpStorm",
        &[&["bin", "phpstorm64.exe"], &["bin", "phpstorm.exe"]],
        &["PhpStorm"],
    ),
    editor(
        "Android Studio",
        KeySource::Fixed(&[machine("Android Studio")]),
        ExecutableSource::UninstallString(&[
            &["..", "bin", "studio64.exe"],
            &["..", "bin", "studio.exe"],
        ]),
        &["Android Studio"],
        &["Google LLC"],
    ),
    editor(
        "Notepad++",
        KeySource::Fixed(&[machine("Notepad++"), wow64("Notepad++")]),
        ExecutableSource::DisplayIcon,
        &["Notepad++"],
        &["Notepad++ Team"],
    ),
    jetbrains(
        "JetBrains Rider",
        "JetBrains Rider",
        &[&["bin", "rider64.exe"], &["bin", "rider.exe"]],
        &["JetBrains Rider"],
    ),
];

const IDEA: &[&[&str]] = &[&["bin", "idea64.exe"], &["bin", "idea.exe"]];
const PYCHARM: &[&[&str]] = &[&["bin", "pycharm64.exe"], &["bin", "pycharm.exe"]];

const LATER_EDITORS: [EditorDefinition; 11] = [
    editor(
        "RStudio",
        KeySource::Fixed(&[user("RStudio"), machine("RStudio"), wow64("RStudio")]),
        ExecutableSource::DisplayIcon,
        &["RStudio"],
        &["RStudio", "Posit Software"],
    ),
    jetbrains(
        "JetBrains IntelliJ Idea",
        "IntelliJ IDEA",
        IDEA,
        &["IntelliJ IDEA "],
    ),
    jetbrains(
        "JetBrains IntelliJ Idea Community Edition",
        "IntelliJ IDEA Community Edition",
        IDEA,
        &["IntelliJ IDEA Community Edition "],
    ),
    jetbrains("JetBrains PyCharm", "PyCharm", PYCHARM, &["PyCharm "]),
    jetbrains(
        "JetBrains PyCharm Community Edition",
        "PyCharm Community Edition",
        PYCHARM,
        &["PyCharm Community Edition"],
    ),
    jetbrains(
        "JetBrains CLion",
        "CLion",
        &[&["bin", "clion64.exe"], &["bin", "clion.exe"]],
        &["CLion "],
    ),
    jetbrains(
        "JetBrains RubyMine",
        "RubyMine",
        &[&["bin", "rubymine64.exe"], &["bin", "rubymine.exe"]],
        &["RubyMine "],
    ),
    jetbrains(
        "JetBrains GoLand",
        "GoLand",
        &[&["bin", "goland64.exe"], &["bin", "goland.exe"]],
        &["GoLand "],
    ),
    editor(
        "JetBrains Fleet",
        KeySource::Fixed(&[machine("Fleet")]),
        ExecutableSource::DisplayIcon,
        &["Fleet "],
        JETBRAINS,
    ),
    jetbrains(
        "JetBrains DataSpell",
        "DataSpell",
        &[&["bin", "dataspell64.exe"], &["bin", "dataspell.exe"]],
        &["DataSpell "],
    ),
    jetbrains(
        "JetBrains RustRover",
        "RustRover",
        &[&["bin", "rustrover64.exe"], &["bin", "rustrover.exe"]],
        &["RustRover "],
    ),
];

const RECENT_EDITORS: [EditorDefinition; 4] = [
    editor(
        "Pulsar",
        KeySource::Fixed(&[
            user("0949b555-c22c-56b7-873a-a960bdefa81f"),
            machine("0949b555-c22c-56b7-873a-a960bdefa81f"),
        ]),
        shims(&[&["..", "pulsar", "Pulsar.exe"]]),
        &["Pulsar"],
        &["Pulsar-Edit"],
    ),
    editor(
        "Cursor",
        KeySource::Fixed(&[
            user("62625861-8486-5be9-9e46-1da50df5f8ff"),
            user("{DADADADA-ADAD-ADAD-ADAD-ADADADADADAD}}_is1"),
            user("{DBDBDBDB-BDBD-BDBD-BDBD-BDBDBDBDBDBD}}_is1"),
        ]),
        ExecutableSource::DisplayIcon,
        &["Cursor", "Cursor (User)"],
        &["Cursor AI, Inc.", "Anysphere"],
    ),
    editor(
        "Windsurf",
        KeySource::Fixed(&[user("{5A8B7D94-9B5F-4D1F-93FC-5609F7159349}_is1")]),
        ExecutableSource::DisplayIcon,
        &["Windsurf", "Windsurf (User)"],
        &["Codeium"],
    ),
    editor(
        "Zed",
        KeySource::Fixed(&[user("{2DB0DA96-CA55-49BB-AF4F-64AF36A86712}_is1")]),
        ExecutableSource::DisplayIcon,
        &["Zed"],
        &["Zed Industries"],
    ),
];

pub(super) fn editors() -> impl Iterator<Item = &'static EditorDefinition> {
    static LEADING: [EditorDefinition; 4] = [
        VISUAL_STUDIO_CODE,
        VISUAL_STUDIO_CODE_INSIDERS,
        VSCODIUM,
        VSCODIUM_INSIDERS,
    ];
    static CLASSIC: [EditorDefinition; 6] = CLASSIC_EDITORS;
    static MIDDLE: [EditorDefinition; 5] = MIDDLE_EDITORS;
    static LATER: [EditorDefinition; 11] = LATER_EDITORS;
    static RECENT: [EditorDefinition; 4] = RECENT_EDITORS;
    LEADING
        .iter()
        .chain(CLASSIC.iter())
        .chain(MIDDLE.iter())
        .chain(LATER.iter())
        .chain(RECENT.iter())
}
