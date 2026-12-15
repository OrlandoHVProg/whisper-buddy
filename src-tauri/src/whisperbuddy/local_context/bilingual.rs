//! Evidence discovery only. A translation is a search term, never a claim
//! or a replacement for the source text. Each query term gets one vote.
use super::memory::fold;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

fn translations(word: &str) -> &'static str {
    static TABLE: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    let rows = TABLE.get_or_init(|| {
        include_str!("bilingual.txt")
            .split_once("\n---\n")
            .expect("lexicon header")
            .1
            .lines()
            .filter_map(|line| line.split_once(' '))
            .collect()
    });
    rows.binary_search_by_key(&word, |(key, _)| *key)
        .map_or("", |i| rows[i].1)
}

fn words(text: &str) -> Vec<String> {
    let mut expanded = String::new();
    let mut lower = false;
    for c in text.chars() {
        if lower && c.is_uppercase() {
            expanded.push(' ');
        }
        expanded.push(c);
        lower = c.is_lowercase();
    }
    const COMMON: &str = "the and for what how why where who that then this those these after before \
        when which would should will can did does with without into from have has been was were are either \
        such some one two both all each other out any our its there their they even now still then same more \
        than just today also you your not only get use make want need new change fix current version return \
        true false null const let import export type string number function code rule approved proposal \
        para por pero del las los con una uno hay otra otro otras otros que como cuando cuales cual donde \
        quien son era sea esta este estas estos estan desde hasta entre sin tiene hacer hace dos tres ambos \
        segun caso cada eso ahora todos todas siempre solo hoy mismo misma porque mas tiene algo ejemplo \
        sobre asi muy luego aun nuestro nuestra puede nueva nuevo cambiar cambio minuto minutos segundos seconds minutes \
        regla criterio acuerdo aprobado aprobada propuesta codigo implementacion funcion valor";
    static STOP: OnceLock<BTreeSet<&str>> = OnceLock::new();
    let stop = STOP.get_or_init(|| COMMON.split_whitespace().collect());
    fold(&expanded)
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|w| w.len() >= 3 && !stop.contains(*w))
        .map(str::to_owned)
        .collect()
}

// Share inflections without prefix-matching arbitrary identifiers.
fn forms(word: &str) -> BTreeSet<String> {
    let mut result = BTreeSet::from([word.to_owned()]);
    if word.len() >= 4 && word.ends_with('a') {
        result.insert(format!("{word}r"));
    }
    for suffix in [
        "s", "es", "ed", "ing", "ies", "ar", "er", "ir", "ado", "ada", "ados", "adas", "ador",
        "adores", "ando", "iendo", "an", "en", "os", "as", "a", "e",
    ] {
        if let Some(stem) = word
            .strip_suffix(suffix)
            .filter(|s| s.len() >= if suffix == "e" || suffix == "a" { 5 } else { 3 })
        {
            result.insert(stem.to_owned());
            match suffix {
                "ing" | "ed" | "es" => {
                    result.insert(format!("{stem}e"));
                }
                "ies" => {
                    result.insert(format!("{stem}y"));
                }
                "ados" | "adas" | "ado" | "ada" | "ando" | "an" => {
                    result.insert(format!("{stem}ar"));
                }
                "ar" => {
                    result.insert(format!("{stem}ador"));
                }
                _ => {}
            }
            if suffix == "ing"
                && stem.len() >= 4
                && stem.as_bytes()[stem.len() - 2] == stem.as_bytes()[stem.len() - 1]
            {
                result.insert(stem[..stem.len() - 1].to_owned());
            }
        }
    }
    result
}

#[derive(Default)]
pub(in crate::whisperbuddy) struct Query {
    direct: BTreeMap<String, u64>,
    translated: BTreeMap<String, u64>,
    lookup: BTreeSet<String>,
}

#[derive(Default, Clone, Copy)]
pub(in crate::whisperbuddy) struct Signals {
    pub direct: u64,
    pub translated: u64,
}

impl Signals {
    pub fn all(&self) -> u64 {
        self.direct | self.translated
    }
}

impl Query {
    pub fn new(text: &str) -> Self {
        let mut query = Self::default();
        for (i, word) in words(text).into_iter().take(64).enumerate() {
            let bit = 1u64 << i;
            let variants = forms(&word);
            if variants.iter().any(|w| query.direct.contains_key(w)) {
                continue;
            }
            for variant in variants {
                query.direct.insert(variant.clone(), bit);
                let terms = translations(&variant);
                for equivalent in terms.split_whitespace() {
                    if equivalent.len() >= 4 && terms.len() < 90 {
                        query.lookup.insert(equivalent.to_owned());
                    }
                    for form in forms(equivalent) {
                        query.translated.entry(form).or_insert(bit);
                    }
                }
            }
        }
        query
    }

    // Large grants go through FTS5. Only bounded alphabetic tokens,
    // never user-supplied FTS syntax, reach the expression.
    pub fn expression(&self) -> String {
        self.direct
            .keys()
            .chain(self.lookup.iter())
            .filter(|w| w.len() >= 4)
            .take(48)
            .map(|w| format!("\"{w}\"*"))
            .collect::<Vec<_>>()
            .join(" OR ")
    }

    pub fn signals(&self, text: &str) -> Signals {
        let mut hits = Signals::default();
        for word in words(text) {
            for variant in forms(&word) {
                if let Some(&bit) = self.direct.get(&variant) {
                    hits.direct |= bit;
                    break;
                }
                if let Some(&bit) = self.translated.get(&variant) {
                    hits.translated |= bit;
                    break;
                }
            }
        }
        hits
    }
}
