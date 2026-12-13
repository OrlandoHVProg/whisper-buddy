// Detect known credential formats and encrypted containers before persistence.
// Source authorization still matters because arbitrary passwords lack a marker.
pub(super) fn sensitive_content(text: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "ghp_",
        "gho_",
        "ghs_",
        "github_pat_",
        "sk-live-",
        "sk_live_",
        "sk-proj-",
        "xoxb-",
        "xoxp-",
        "AIza",
    ];
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with("$ANSIBLE_VAULT;")
        || trimmed.starts_with("-----BEGIN PGP MESSAGE-----")
        || trimmed.starts_with("age-encryption.org/")
        || trimmed.starts_with("-----BEGIN AGE ENCRYPTED FILE-----")
        || trimmed.starts_with("%%MELD_ENCRYPT%%")
        || trimmed.starts_with("```meld-encrypt")
    {
        return true;
    }
    text.lines().any(|line| {
        let line = line.trim();
        line.contains("-----BEGIN ")
            && (line.contains("PRIVATE KEY-----") || line.contains("ENCRYPTED FILE-----"))
            || line.starts_with("encrypted: true")
            || line.contains("%%MELD_ENCRYPT%%")
            || ["🔐γ ", "🔐β ", "🔐α ", "%%🔐 "]
                .iter()
                .any(|prefix| line.contains(prefix))
            || line
                .split(|ch: char| !(ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-')))
                .any(|word| {
                    word.len() >= 25 && PREFIXES.iter().any(|prefix| word.starts_with(prefix))
                })
    })
}
