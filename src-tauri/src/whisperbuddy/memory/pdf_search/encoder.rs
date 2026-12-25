//! Multilingual E5 only scores meeting turns, authorized excerpts and linked notes locally. No
//! network, document names, text logs or stored query vectors. Only the vectors of the linked
//! notes are kept, in the index that already holds their text.
use ort::{session::Session, value::Tensor};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use tokenizers::Tokenizer;

type Vector = Arc<[f32]>;
static ENCODER: OnceLock<Option<Mutex<Encoder>>> = OnceLock::new();
const LIMIT: usize = 160;
const CACHE: usize = 4096;

struct Encoder {
    tokenizer: Tokenizer,
    session: Session,
    cache: HashMap<[u8; 32], Vector>,
}

fn assets() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let base = exe.parent()?.join("../Resources/e5");
    #[cfg(any(test, debug_assertions))]
    if !base.is_dir() {
        return Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ort/e5"));
    }
    Some(base)
}

impl Encoder {
    fn open() -> Option<Self> {
        let path = assets()?;
        if !path.is_dir() {
            return None;
        }
        crate::ort_runtime::ensure_loaded().ok()?;
        let tokenizer = Tokenizer::from_file(path.join("tokenizer.json")).ok()?;
        let session = Session::builder()
            .ok()?
            .with_intra_threads(3)
            .ok()?
            .with_intra_op_spinning(false)
            .ok()?
            .commit_from_file(path.join("model_quantized.onnx"))
            .ok()?;
        Some(Self {
            tokenizer,
            session,
            cache: HashMap::new(),
        })
    }

    fn embed(&mut self, text: &str) -> Option<Vector> {
        let tokens = self.tokenizer.encode(text, true).ok()?;
        let ids = tokens.get_ids();
        let n = ids.len().min(LIMIT);
        if n < 2 {
            return None;
        }
        let mut input: Vec<i64> = ids.iter().take(n).map(|&i| i as i64).collect();
        input[n - 1] = *ids.last()? as i64;
        let tensor = |v: Vec<i64>| Tensor::from_array(([1, n], v)).ok();
        let outputs = self
            .session
            .run(ort::inputs![
                "input_ids"=>tensor(input)?,
                "attention_mask"=>tensor(vec![1;n])?,
                "token_type_ids"=>tensor(vec![0;n])?
            ])
            .ok()?;
        let (shape, hidden) = outputs[0].try_extract_tensor::<f32>().ok()?;
        if shape.len() != 3 || shape[0] != 1 || shape[1] != n as i64 || shape[2] != 384 {
            return None;
        }
        // No padding. The mean and sum give the same unit vector.
        let mut pool = vec![0.0; 384];
        for token in hidden.chunks_exact(384) {
            for (p, value) in pool.iter_mut().zip(token) {
                *p += value;
            }
        }
        let length = dot(&pool, &pool).sqrt();
        if !length.is_finite() || length == 0.0 {
            return None;
        }
        for x in &mut pool {
            *x /= length;
        }
        Some(pool.into())
    }

    fn passage(&mut self, text: &str) -> Option<Vector> {
        // Only a caller in possession of this exact authorized excerpt can
        // get a hit. Identifiers, paths and raw PDF text never enter the cache.
        let hash: [u8; 32] = Sha256::digest(text.as_bytes()).into();
        if let Some(v) = self.cache.get(&hash) {
            return Some(v.clone());
        }
        let value = self.embed(&format!("passage: {text}"))?;
        if self.cache.len() >= CACHE {
            self.cache.clear();
        }
        self.cache.insert(hash, value.clone());
        Some(value)
    }
}

fn encoder() -> Option<&'static Mutex<Encoder>> {
    ENCODER
        .get_or_init(|| {
            let model = Encoder::open();
            if model.is_none() {
                eprintln!("[search] local multilingual model unavailable, using keyword search");
            }
            model.map(Mutex::new)
        })
        .as_ref()
}

/// Load the model, so that the first question does not wait for it.
pub(in crate::whisperbuddy::memory) fn load() {
    encoder();
}

/// The vector of a note, which stays in the index of the local sources and not in memory.
pub(in crate::whisperbuddy::memory) fn passage(text: &str) -> Option<Vec<f32>> {
    encoder()?.lock().ok()?.embed(&format!("passage: {text}")).map(|vector| vector.to_vec())
}

/// The vector of a question, to compare it with those of the notes. `None` if the model is free
/// too late, so that a question nobody waits for does not take it from the meeting.
pub(in crate::whisperbuddy::memory) fn question(text: &str, deadline: Instant) -> Option<Vec<f32>> {
    let mut encoder = encoder()?.lock().ok().filter(|_| Instant::now() < deadline)?;
    encoder.embed(&format!("query: {text}")).map(|vector| vector.to_vec())
}

/// Scores of this text will reuse the vector computed here.
pub(in crate::whisperbuddy::memory) fn prepare(text: &str) {
    if let Some(Ok(mut encoder)) = encoder().map(Mutex::lock) {
        encoder.passage(text);
    }
}

/// Whether every vector is ready, so that comparing these texts takes no time.
pub(super) fn prepared(texts: &[&str]) -> bool {
    encoder().and_then(|encoder| encoder.lock().ok()).is_some_and(|encoder| {
        texts.iter().all(|text| encoder.cache.contains_key(<[u8; 32]>::from(Sha256::digest(text.as_bytes())).as_slice()))
    })
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

pub(in crate::whisperbuddy::memory) fn scores(queries: &[&str], passages: &[&str]) -> Option<Vec<Vec<f32>>> {
    QueryVectors::default().scores(queries, passages)
}

// One retrieval may check several excerpts against the same query. Never
// keep a user's questions or their embeddings between retrievals.
#[derive(Default)]
pub(super) struct QueryVectors(HashMap<String, Vector>);

impl QueryVectors {
    pub(super) fn scores(&mut self, queries: &[&str], passages: &[&str]) -> Option<Vec<Vec<f32>>> {
        if queries.is_empty() || passages.is_empty() {
            return None;
        }
        let mut encoder = encoder()?.lock().ok()?;
        let questions: Vec<_> = queries
            .iter()
            .map(|&q| {
                if let Some(vector) = self.0.get(q) {
                    return Some(vector.clone());
                }
                let vector = encoder.embed(&format!("query: {q}"))?;
                self.0.insert(q.to_owned(), vector.clone());
                Some(vector)
            })
            .collect::<Option<_>>()?;
        passages
            .iter()
            .map(|p| {
                let v = encoder.passage(p)?;
                Some(questions.iter().map(|q| dot(q, &v)).collect())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires staged multilingual model and ONNX Runtime"]
    fn interview_encoder_cross_language() {
        let now = std::time::Instant::now();
        let q = &[
            "¿Cómo recuperamos los envíos perdidos?",
            "What is the company's parental leave policy?",
        ];
        let p = &[
            "We locate missing shipments using a parcel tracking service.",
            "La organización ofrece veinte semanas de permiso por nacimiento a padres y madres.",
        ];
        let first = scores(q, p).expect("E5 assets or inference unavailable");
        println!("cold {:?} {:?}", now.elapsed(), first);
        let now = std::time::Instant::now();
        let second = scores(q, p).unwrap();
        println!("warm {:?}", now.elapsed());
        assert_eq!(first, second);
        assert!(first[0][0] > first[1][0] && first[1][1] > first[0][1]);
    }
}
