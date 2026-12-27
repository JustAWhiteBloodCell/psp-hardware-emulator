//! The texts about the folder of ARK-4. See docs/launcher.md#setup

/// The setup needs a folder, or a different one.
pub fn is_reason(code: &str) -> bool {
    ["needs-ark", "ark-files"].contains(&code)
}

/// The text of the tool itself is for a person in a terminal.
pub fn problem(absent: &[String]) -> Option<String> {
    let start = "This folder is not a complete ARK-4 release. These files are absent:";
    (!absent.is_empty()).then(|| format!("{start}\n{}", absent.join("\n")))
}
