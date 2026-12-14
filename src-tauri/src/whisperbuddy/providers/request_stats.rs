//! Count the final technical Flash payload once per logical request. Never
//! retain a body, a prompt, a passage, a provider field or a request header.
use super::TextTiming;
use serde::{de::IgnoredAny, Deserialize};
use serde_json::{json, Value};

#[derive(Debug)]
pub(super) struct Sizes {
    request_bytes: usize,
    schema_bytes: usize,
    system_bytes: usize,
    context_bytes: usize,
    question_part_bytes: usize,
    source_count: usize,
    passage_count: usize,
    // Visible UTF-8 before parsing or rendering, for the last attempt only.
    // On interrupted streams this can be partial. None means no text observed.
    pub(super) model_output_bytes: Option<usize>,
}

#[derive(Deserialize)]
struct Context {
    sources: Vec<SourceShape>,
}

#[derive(Deserialize)]
struct SourceShape {
    passages: Option<Vec<IgnoredAny>>,
    text: Option<IgnoredAny>,
}

impl Sizes {
    /// Observe the same serialized bytes as the transport, including JSON
    /// escaping and wrappers. Failure to measure cannot block a request.
    pub(super) fn measure(request: &reqwest::RequestBuilder) -> Option<Self> {
        let prepared = request.try_clone()?.build().ok()?;
        let bytes = prepared.body()?.as_bytes()?;
        let body: Value = serde_json::from_slice(bytes).ok()?;
        let schema = body.pointer("/generationConfig/responseJsonSchema");
        let schema_bytes = match schema {
            Some(schema) => {
                schema.pointer("/properties/actual")?;
                serde_json::to_vec(schema).ok()?.len()
            }
            None => 0,
        };
        let system = body.pointer("/systemInstruction/parts/0/text")?.as_str()?;
        let parts = body.pointer("/contents/0/parts")?.as_array()?;
        let context = parts.first()?.get("text")?.as_str()?;
        let question = parts.get(1)?.get("text")?.as_str()?;
        let shape: Context = serde_json::from_str(context).ok()?;
        if shape.sources.is_empty() {
            return None;
        }
        let passage_count = shape.sources.iter().try_fold(0usize, |total, s| {
            match (&s.passages, &s.text, schema.is_some()) {
                (Some(spans), _, true) => Some(total + spans.len()),
                (None, Some(_), false) => Some(total + 1),
                _ => None,
            }
        })?;
        Some(Self {
            request_bytes: bytes.len(),
            schema_bytes,
            system_bytes: system.len(),
            context_bytes: context.len(),
            question_part_bytes: question.len(),
            source_count: shape.sources.len(),
            passage_count,
            model_output_bytes: None,
        })
    }
}

impl TextTiming {
    /// Component sizes are the decoded prompt parts and compact schema.
    /// They do not sum to the escaped request body size. Legacy prompt and
    /// display counters keep their original definitions.
    pub(super) fn attach_sizes(&self, audit: &mut Value) {
        let Some(sizes) = &self.sizes else { return };
        let stats = &mut audit["flashRequest"];
        stats["structuredCode"] = json!(true);
        stats["sizeVersion"] = json!(1);
        stats["requestBytes"] = json!(sizes.request_bytes);
        stats["schemaBytes"] = json!(sizes.schema_bytes);
        stats["systemBytes"] = json!(sizes.system_bytes);
        stats["contextBytes"] = json!(sizes.context_bytes);
        stats["questionPartBytes"] = json!(sizes.question_part_bytes);
        stats["sourceCount"] = json!(sizes.source_count);
        stats["passageCount"] = json!(sizes.passage_count);
        if let Some(bytes) = sizes.model_output_bytes {
            stats["modelOutputBytes"] = json!(bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::whisperbuddy::providers::{
        code_answer, flash_code::Mode, gemini_text_request, send_text_with_transport, Provider,
        ProviderPrompt, DEFAULT_GEMINI_FLASH_MODEL,
    };
    use std::time::Instant;

    fn structured_request() -> reqwest::RequestBuilder {
        let prompt = ProviderPrompt {
            instructions: "Una línea\ncon acentos y \"comillas\".".into(),
            evidence: json!({"question":"¿Qué incluye?", "sources":[
                {"kind":"git","text":"uno\ndos\ntres\ncuatro\n".repeat(4),"path":"private-source.rs"},
                {"kind":"obsidian","text":"nota de ejemplo"}
            ]}),
            lookup: None,
            flash_mode: Some(Mode::Trace),
        };
        let config = json!({"responseJsonSchema":code_answer::schema(&prompt)});
        gemini_text_request(
            &reqwest::Client::new(),
            DEFAULT_GEMINI_FLASH_MODEL,
            "synthetic",
            &prompt,
            config,
        )
        .unwrap()
    }

    #[test]
    fn exact_request_and_passage_counts_preserve_existing_fields() {
        let request = structured_request();
        let timing = TextTiming {
            sizes: Sizes::measure(&request),
            ..Default::default()
        };
        let prepared = request.build().unwrap();
        let raw = prepared.body().unwrap().as_bytes().unwrap();
        let body: Value = serde_json::from_slice(raw).unwrap();
        let mut audit = json!({"flashRequest":{"verification":"accepted","revision":14}});
        timing.attach_sizes(&mut audit);
        assert_eq!(
            audit["flashRequest"],
            json!({
                "verification":"accepted","revision":14,"structuredCode":true,"sizeVersion":1,
                "requestBytes":raw.len(),
                "schemaBytes":body["generationConfig"]["responseJsonSchema"].to_string().len(),
                "systemBytes":"Una línea\ncon acentos y \"comillas\".".len(),
                "contextBytes":body["contents"][0]["parts"][0]["text"].as_str().unwrap().len(),
                "questionPartBytes":"\nQuestion:\n¿Qué incluye?".len(),
                "sourceCount":2,"passageCount":5
            })
        );
        assert!(json!(timing).get("sizes").is_none());
    }

    #[test]
    fn short_code_counts_each_inline_excerpt_without_retaining_its_text() {
        let prompt = ProviderPrompt {
            instructions: "Cite sources.".into(),
            evidence: json!({"question":"How does this work?", "sources":[
                {"kind":"git","cite":1,"text":"synthetic_private_string"},
                {"kind":"obsidian","cite":2,"text":"two lines\none excerpt"}
            ]}),
            lookup: None,
            flash_mode: Some(Mode::Trace),
        };
        let request = gemini_text_request(
            &reqwest::Client::new(),
            DEFAULT_GEMINI_FLASH_MODEL,
            "synthetic",
            &prompt,
            json!({"maxOutputTokens":1024}),
        )
        .unwrap();
        let sizes = Sizes::measure(&request).unwrap();
        assert_eq!(sizes.schema_bytes, 0);
        assert_eq!((sizes.source_count, sizes.passage_count), (2, 2));
        let timing = TextTiming {
            sizes: Some(sizes),
            ..Default::default()
        };
        let mut stats = json!({"flashRequest":{"compactCode":true}});
        timing.attach_sizes(&mut stats);
        assert_eq!(stats["flashRequest"]["passageCount"], 2);
        assert!(!stats.to_string().contains("synthetic_private_string"));
    }

    #[test]
    fn non_structured_or_invalid_bodies_are_ignored() {
        for body in ["{}", "not JSON"] {
            let request = reqwest::Client::new().post("http://localhost/").body(body);
            assert!(Sizes::measure(&request).is_none());
        }
        let mut audit = json!({});
        TextTiming::default().attach_sizes(&mut audit);
        assert_eq!(audit, json!({}));
    }

    #[tokio::test]
    async fn raw_utf8_counts_survive_a_rejection_or_interrupted_stream() {
        for complete in [true, false] {
            let mut timing = TextTiming {
                quick_code: true,
                ..Default::default()
            };
            let output = "texto sin formato, aún no validado";
            let mut candidate = json!({"content":{"parts":[
                {"thought":true,"text":"omitir"},{"text":output}
            ]}});
            if complete {
                candidate["finishReason"] = json!("STOP");
            }
            let event = format!("data: {}\n\n", json!({"candidates":[candidate]}));
            let result = send_text_with_transport(
                structured_request(),
                Provider::GeminiFlash,
                |_| {},
                Instant::now(),
                &mut timing,
                || true,
                |_| {
                    let response = tauri::http::Response::builder()
                        .status(200)
                        .body(event.clone())
                        .unwrap();
                    std::future::ready(Ok(response.into()))
                },
            )
            .await;
            assert_eq!(result.is_ok(), complete);
            let mut audit = if complete {
                json!({"flashRequest":{"verification":"shape"}})
            } else {
                json!({"outcome":"provider_error"})
            };
            timing.attach_sizes(&mut audit);
            let stats = &audit["flashRequest"];
            assert_eq!(stats["modelOutputBytes"], output.len());
            assert!(stats["requestBytes"].as_u64().unwrap() > 0);
            if complete {
                assert_eq!(stats["verification"], "shape");
            } else {
                assert!(stats
                    .as_object()
                    .unwrap()
                    .values()
                    .all(|v| v.is_u64() || v.is_boolean()));
            }
        }
    }
}
