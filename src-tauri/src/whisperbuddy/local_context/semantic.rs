//! Query-time, sparse semantic features for implementation questions.
//! Each axis connects a bilingual operation to executable evidence. A lexical
//! hit still has to support the subject. Only the original verified passage
//! can be sent to a provider. The vectors remain local to this search.
use super::{files, graphify, graphify_evidence, ContextHit, Kind};

const ZONE: u16 = 1;
const SERIALIZE: u16 = 2;
const HIDE: u16 = 4;
const TIMER: u16 = 8;
const FALLBACK: u16 = 16;
const COMPARE: u16 = 32;
const ERROR: u16 = 64;
const COLLECTION: u16 = 128;
const BOUND: u16 = 256;
const CONVERT: u16 = 512;
const EXCLUDE: u16 = 1024;
const DYNAMIC_PATH: u16 = 2048;
const PERIOD: u16 = 4096;

#[derive(Default)]
pub(super) struct Operations(u16);

impl Operations {
    pub fn from_query(words: &[String], duration: bool) -> Self {
        let any = |roots: &[&str]| words.iter().any(|w| roots.iter().any(|root| w.starts_with(root)));
        let mut axes = 0;
        if any(&["timezone", "utc", "gmt"])
            || any(&["zona", "zone", "local"]) && any(&["fecha", "date", "hora", "time"])
        {
            axes |= ZONE;
        }
        if any(&["format", "extensi", "tipo", "type", "sufij", "suffix"])
            && any(&["archiv", "fichero", "file", "disco", "disk", "guard", "sav", "writ", "escrib"])
        {
            axes |= SERIALIZE;
        }
        if any(&["hide", "hidden", "ocult", "descart", "dismiss", "disappear", "desaparec"]) {
            axes |= HIDE;
        }
        if duration && any(&["espera", "wait", "tarda"])
            || any(&["demora", "retard", "delay", "debounce", "timeout"])
        {
            axes |= TIMER;
        }
        if duration {
            axes |= PERIOD;
        }
        if any(&["fallback", "predetermin", "defecto", "default", "sustitut"])
            || words.windows(2).any(|p| p[0].starts_with("fall") && p[1] == "back")
        {
            axes |= FALLBACK;
        }
        if any(&["compar", "coincid", "igualdad", "diferenc", "equal", "match", "distingu"]) {
            axes |= COMPARE;
        }
        if any(&["fallo", "falla", "error", "excep", "fail", "reject", "rechaz", "invalid"]) {
            axes |= ERROR;
        }
        if any(&[
            "colecci",
            "collection",
            "list",
            "arreglo",
            "array",
            "conjunto",
            "todos",
            "every",
            "alguno",
            "cualquiera",
        ]) {
            axes |= COLLECTION;
        }
        if any(&[
            "límite",
            "limite",
            "limit",
            "máxim",
            "maximum",
            "mínim",
            "minimum",
            "threshold",
            "umbral",
            "exceed",
            "supera",
        ]) {
            axes |= BOUND;
        }
        if any(&["convert", "conviert", "conversion", "conversión", "codific", "encod", "decod", "transform"])
        {
            axes |= CONVERT;
        }
        if any(&["exclu", "omit", "discard", "descart", "saltarse", "filtr", "filter", "skip", "ignor"]) {
            axes |= EXCLUDE;
        }
        Self(axes)
    }

    pub fn score(&self, hit: &ContextHit) -> i32 {
        if self.0 == 0
            || hit.kind != Kind::Git
            || !files::is_code(&hit.relative_path)
            || graphify::is_test_path(&hit.relative_path)
            || hit.text.contains("assert!(")
            || hit.text.contains("assert_eq!(")
        {
            return 0;
        }
        let mut matched = 0;
        for (line, visible) in graphify_evidence::code_lines(&hit.relative_path, &hit.text) {
            let code = visible.trim_start();
            if code.is_empty() || code.starts_with("use ") || code.starts_with("import ") {
                continue;
            }
            let has = |cues: &[&str]| cues.iter().any(|cue| code.contains(cue));
            if self.0 & ZONE != 0
                && has(&[
                    ".with_timezone(",
                    ".astimezone(",
                    ".toLocal",
                    ".toUTC",
                    ".toISOString(",
                    "timeZone:",
                    ".atZone(",
                    ".getTimezoneOffset(",
                ])
            {
                matched |= ZONE;
            }
            if self.0 & HIDE != 0
                && has(&["return null", "return nil", ".hidden(", "hidden={", "display: none"])
            {
                matched |= HIDE;
            }
            if self.0 & SERIALIZE != 0
                && (has(&[".with_extension(", ".set_extension(", ".with_suffix("])
                    || (has(&[".join(", ".write(", ".create(", "File::create(", "writeFile(", ".save("])
                        && has_file_suffix(line)))
            {
                matched |= SERIALIZE;
                if line.contains('{') || has(&["format!(", "format(", " + "]) {
                    matched |= DYNAMIC_PATH;
                }
            }
            if self.0 & TIMER != 0 && has(&["setTimeout(", "setInterval(", ".debounce(", ".delay("]) {
                matched |= TIMER;
            }
            if self.0 & PERIOD != 0
                && has(&[" - ", ".saturating_sub(", ".elapsed(", ".duration_since("])
                && has(&[" < ", " > ", " >= ", " <= "])
                && code.bytes().any(|b| b.is_ascii_digit())
            {
                matched |= PERIOD;
            }
            if self.0 & FALLBACK != 0 && has(&[".unwrap_or", " ?? ", ".getOrDefault(", ".orElse("]) {
                matched |= FALLBACK;
            }
            if self.0 & COMPARE != 0 && has(&[" == ", " != ", " === ", " !== ", ".equals(", ".cmp(", ".eq("])
            {
                matched |= COMPARE;
            }
            if self.0 & ERROR != 0
                && has(&["return Err(", "throw ", "catch ", "except ", "if let Err(", "Err("])
            {
                matched |= ERROR;
            }
            if self.0 & COLLECTION != 0
                && has(&[
                    ".all(",
                    ".any(",
                    ".some(",
                    ".every(",
                    ".reduce(",
                    ".fold(",
                    ".collect(",
                    ".is_empty(",
                ])
            {
                matched |= COLLECTION;
            }
            if self.0 & BOUND != 0
                && has(&[".min(", ".max(", ".clamp(", ".take(", ".truncate(", ".slice(", " <= ", " >= "])
            {
                matched |= BOUND;
            }
            if self.0 & CONVERT != 0
                && has(&[
                    ".into(",
                    "::from(",
                    ".to_string(",
                    ".encode(",
                    ".decode(",
                    "JSON.stringify(",
                    ".parse(",
                    "::try_from(",
                ])
            {
                matched |= CONVERT;
            }
            if self.0 & EXCLUDE != 0 && has(&[".filter(", ".filter_map(", ".retain(", ".skip(", "continue;"])
            {
                matched |= EXCLUDE;
            }
        }
        // Count each operation only once. A long handler can contain dozens
        // of unrelated fallbacks or timers.
        30 * (matched & (ZONE | SERIALIZE | HIDE | PERIOD)).count_ones() as i32
            + 13 * (matched & (TIMER | FALLBACK)).count_ones() as i32
            + 22 * i32::from(matched & DYNAMIC_PATH != 0)
            + 8 * (matched & (COMPARE | ERROR | COLLECTION | BOUND | CONVERT | EXCLUDE)).count_ones().min(2)
                as i32
    }
}

fn has_file_suffix(line: &str) -> bool {
    line.split(['"', '\'', '`']).skip(1).step_by(2).any(|literal| {
        literal.rsplit_once('.').is_some_and(|(_, ext)| {
            (1..=12).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric())
        })
    })
}
