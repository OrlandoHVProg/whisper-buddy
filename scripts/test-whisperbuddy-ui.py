#!/usr/bin/env python3
"""Run the desktop frontend in Chromium with a deterministic Tauri bridge."""

import argparse
import json
from pathlib import Path
import re
from time import perf_counter

from playwright.sync_api import expect, sync_playwright


MOCK = r"""
({turns, controls, savedMeetings = [], localSources = [], macTitlebar = false}) => {
  const callbacks = new Map();
  const listeners = new Map();
  const calls = [];
  const waiting = new Map();
  const delayed = new Set();
  const automaticOutcomes = new Map();
  const files = ["/tmp/scan.pdf"];
  const event = {id:"calendar-1", title:"Project Aster · requisitos", calendar:"Calendario ficticio",
                 startMs:1794574800000, endMs:1794578400000, allDay:false};
  const png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jf1sAAAAASUVORK5CYII=";
  const state = JSON.parse(sessionStorage.getItem("wb-fixture") ?? "null") ??
    {meetings: savedMeetings, segments: Object.fromEntries(savedMeetings.map(({id}) => [id, []])),
      gaps: Object.fromEntries(savedMeetings.map(({id}) => [id, []])), documents: [], screenshots: {},
      whisperTurboInstalled: false, ultraInstalled: true};
  state.answers ??= {};
  let offline = false;
  let currentMeeting;
  let currentCapture;
  let globalShortcut = false;
  let screenshotShortcut = false;
  let screenshotMode = "image";
  let screenshotText = "Factura CAP-74 · Retención 37 días";
  let pendingScreenshot;
  let failSourceChange = false;
  let calendarMode = "events";
  let pendingCalendar;
  let geminiAccess = "missing";
  const localGemini = {enabled:false, unlocked:false, hasKey:false, passphrase:""};
  // One entry per meeting with what the person sees now and, in `marked`, what the reading will find.
  const privateNotes = {};
  const notesReader = (meetingId) => state.meetings.find(({id}) => id === meetingId)?.options?.notesModel ?? "gemini-3.5-flash-lite";
  let finishReading;
  let readPart;
  let holdPrivateNotes;
  let failPrivateChoices = 0;
  let setupPdf = "/tmp/requirements.pdf";
  let windowSize = {width:1280,height:900};
  let windowPosition = {x:84,y:52};
  let maximized = false;
  let fullscreen = false;
  let screen = {name:"Desktop fixture",scaleFactor:1,position:{x:0,y:0},size:{width:1440,height:1000},
    workArea:{position:{x:0,y:28},size:{width:1440,height:972}}};
  const scaleGeometry = (geometry, scale) =>
    Object.fromEntries(Object.entries(geometry).map(([key, value]) => [key, value * scale]));
  const logicalGeometry = (value) => {
    const encoded = value.toJSON?.() ?? value;
    return encoded.Logical ?? scaleGeometry(encoded.Physical, 1 / screen.scaleFactor);
  };
  const realNow = Date.now.bind(Date);
  let virtualOffset = 0;
  Date.now = () => realNow() + virtualOffset;
  const save = () => sessionStorage.setItem("wb-fixture", JSON.stringify(state));
  const setModelDownloaded = (modelId, downloaded) => {
    if (modelId === "large-v3-turbo-q5_0") state.whisperTurboInstalled = downloaded;
    else if (modelId === "parakeet-ultra-int8") state.ultraInstalled = downloaded;
    else throw new Error(`Modelo simulado desconocido: ${modelId}`);
    save();
  };
  const emit = (name, payload) => {
    for (const handler of listeners.get(name) ?? []) callbacks.get(handler)?.({event:name, id:handler, payload});
  };
  const toCaption = (row) => ({
    id:row.id, startMs:Math.round(row.at * 1000), endMs:Math.round(row.end * 1000),
    channel:row.channel === "remote" ? "system" : "mic", language:row.language,
    speaker:row.channel === "remote" ? "Lucía" : "Daniel", text:row.text,
  });
  const caption = (meetingId, row, isFinal) => {
    const segment = toCaption(row);
    if (isFinal && !state.segments[meetingId].some((existing) => existing.id === segment.id)) {
      state.segments[meetingId].push({...segment, originalText:segment.text, reviewed:false, status:"unreviewed"});
      save();
    }
    const confirmed = isFinal && segment.text.trim() ? state.segments[meetingId].find(({id}) => id === segment.id) : undefined;
    emit("wb-caption", {meetingId, segment, isFinal, confirmed});
  };
  const docs = (id) => {
    const meeting = state.meetings.find((item) => item.id === id);
    return state.documents.filter((doc) => doc.meetingId === id ||
      (doc.profile === meeting.profile && !meeting.excludedDocumentIds?.includes(doc.id)))
      .map(doc => ({...doc, allowGemini: !!meeting.geminiDocumentIds?.includes(doc.id)}));
  };
  const source = (segment) => ({id:segment.id, kind:"transcript", text:segment.text,
    startMs:segment.startMs, speaker:segment.speaker});
  const pages = (doc) => doc.pages.map((page) => ({kind:"pdf", id:`${doc.id}-${page.page}`,
    documentName:doc.name, documentId:doc.id, page:page.page, text:page.text}));
  const reply = ({meetingId, question, provider, focusSegmentId, automatic, previousReplyId, turnAction}) => {
    const segments = state.segments[meetingId];
    if (question.includes("código de la captura")) {
      const capture = state.screenshots[meetingId]?.[0];
      const usable = capture?.text && (provider === "ollama" || capture.allowGemini);
      return {text:usable ? capture.text : "No hay texto autorizado de la captura.",
        sources:usable ? [{id:capture.id, kind:"screenshot", startMs:capture.startMs, text:capture.text}] : [],
        contextByKind:{transcript:0, pdf:0, screenshot:Number(Boolean(usable)), obsidian:0, git:0},
        provider, model:"simulado", elapsedMs:30};
    }
    if (question.startsWith("¿Quién avisa a los clientes?")) {
      return {text:"Ana, el lunes [1].", notesOnly:true, provider, model:"simulado", elapsedMs:30,
        sources:[{id:"plan", kind:"obsidian", citationNumber:1, text:"Ana avisa a los clientes el lunes.",
          local:{sourceId:"notas", label:"Notas", title:"plan", path:"plan.md", startLine:1, endLine:1, revision:"r1", dirty:false}}],
        contextByKind:{transcript:0, pdf:0, obsidian:1, git:3}};
    }
    const automaticOutcome = automatic ? automaticOutcomes.get(question) : undefined;
    if (automaticOutcome) return {text:"", sources:[], provider, model:"simulado", elapsedMs:30, automaticOutcome,
      contextByKind:{transcript:5, pdf:0, obsidian:1, git:3}, localSearchTimedOut:true};
    if (focusSegmentId && !automatic) {
      const selected = segments.find((segment) => segment.id === focusSegmentId);
      if (!selected) throw new Error("Intervención simulada no disponible");
      if (turnAction === "compare") {
        return {text:"Se propuso un cambio a 90 días [1].", sources:[source(selected)], provider, comparison:true,
          contextByKind:{transcript:2,pdf:0,obsidian:1,git:1}, model:"simulado", elapsedMs:30};
      }
      const talkingPoints = {
        "turn-04": "Let's keep the 30-day retention period as the baseline while we discuss any changes.",
        "turn-19": "Podemos valorar los 90 días como propuesta y mantener por ahora el plazo acordado.",
      };
      return {text:talkingPoints[selected.id] ?? "Sugerencia para la intervención seleccionada.", sources:[source(selected)], provider,
              model:"simulado", elapsedMs:30};
    }
    if (question === "¿Por qué están pidiendo eso?" && !automatic) {
      return {text:"Respuesta a la pregunta nueva sin anclaje.", sources:[source(segments[0])], provider, model:"simulado", elapsedMs:30};
    }
    if (/retention|retención/i.test(question)) {
      const approved = segments.find((segment) => segment.startMs === 180000 && segment.status === "agreed");
      const pending = segments.find((segment) => segment.startMs === 1365000 && segment.status === "proposed");
      if (approved && pending) {
        return {text:"Se acordaron 30 días. La propuesta de 90 días sigue pendiente.",
                sources:[source(approved), source(pending)], provider, model:"simulado", elapsedMs:30};
      }
    }
    const proposals = {
      "Dame un ejemplo de deduplicación de webhooks con SQL.":
        "Propongo que el ID del evento sea único.\n\n```sql\nCREATE UNIQUE INDEX once_per_event ON events(event_id);\n```\n\nAsí la base rechaza el duplicado aunque entren dos eventos a la vez.",
      "Sí, PostgreSQL. ¿Cómo evito repetir el efecto en el consumidor?":
        "Usa INSERT ON CONFLICT DO NOTHING y registra el efecto en la misma transacción.",
      "¿Cómo implementarías reintentos de un webhook sin duplicar efectos?":
        "Reintenta con el mismo identificador y deduplica en una transacción.",
    };
    if (Object.hasOwn(proposals, question)) {
      const previous = calls.find(({name, args}) => name === "wb_ask" && args.ask.requestId === previousReplyId)?.args.ask;
      if (question.startsWith("Sí, PostgreSQL") && (previous?.meetingId !== meetingId || previous.question !== "Dame un ejemplo de deduplicación de webhooks con SQL.")) {
        throw new Error("La propuesta anterior no llegó con el seguimiento simulado");
      }
      return {text:proposals[question], proposal:true, sources:[], provider, model:"simulado", elapsedMs:30};
    }
    const text = question.includes("escaneado") ? "La clave es OCR-74." : "Respuesta de la reunión ficticia.";
    const refs = question.includes("escaneado") ? docs(meetingId).flatMap(pages).filter((page) => page.page === 2) : [];
    if (automatic) {
      const sourceTurn = segments.find((segment) => /invoice/.test(segment.text));
      if (sourceTurn) refs.push(source(sourceTurn));
    }
    return {text, sources:refs, provider, model:"simulado", elapsedMs:30};
  };
  const markdown = (id) => {
    const anchor = (segment) => `transcripcion.md#segment-${segment.id}`;
    const transcript = state.segments[id].map((segment) =>
      `<a id="segment-${segment.id}"></a>\n\n**${segment.startMs} · ${segment.speaker ?? "audio"}**\n\n${segment.text}\n`).join("\n");
    const agreed = state.segments[id].filter((segment) => segment.status === "agreed");
    const selected = state.segments[id].filter((segment) => ["agreed","requirement"].includes(segment.status)
      && segment.reviewed && segment.includeInTickets && !segment.legacyReview);
    const pending = state.segments[id].filter((segment) => segment.status === "proposed");
    const links = (segments) => segments.map((segment) => `- ${segment.summary} [Fuente](${anchor(segment)})`).join("\n");
    return {
      transcript,
      minutes:`## Acuerdos\n${links(agreed)}\n## Propuestas pendientes\n${links(pending)}`,
      tickets:selected.length ? `# Draft tickets · Test\n\n## Technical Story\n\n### Acceptance criteria\n\n${links(selected)}` : "# Draft tickets · Test",
      brief:`## Restricciones confirmadas\n${links(selected)}\n## Preguntas pendientes\n${links(pending)}`,
    };
  };
  const calendarReply = (mode) => ({
    access: mode === "events" || mode === "empty" ? "granted" : mode,
    events: mode === "events" ? [event] : [],
  });
  const normalizeOptions = (options) => options && ({
    ...options,
    audioConsent: options.provider === "gemini_live" && options.audioConsent,
    responseModel: options.responseModel ?? ({
      ollama: "gemma3:4b", gemini_flash: "gemini-3.5-flash-lite", gemini_live: "gemini-3.8-live", demo: "simulador",
    })[options.provider],
  });
  const handlers = {
    wb_open_whisperdev: () => { if (window.fixture.failWebsite) throw new Error("offline"); },
    wb_check_updates: () => {
      if (window.fixture.updateError) throw window.fixture.updateError;
      return window.fixture.availableUpdate ?? null;
    },
    wb_install_update: () => {
      if (window.fixture.installError) throw window.fixture.installError;
    },
    wb_open_releases: () => {},
    wb_set_ui_locale: () => {},
    wb_set_overlay_mode: () => {},
    wb_start_overlay_resize: () => {},
    wb_get_window_privacy: () => state.windowPrivacy ?? true,
    wb_set_window_privacy: ({enabled}) => { state.windowPrivacy = enabled; save(); },
    wb_list_meetings: () => state.meetings,
    wb_library_counts: () => [],
    wb_library_search: () => [],
    wb_marked_turns: ({meetingId}) => state.marked?.[meetingId] ?? [],
    wb_mark_turn: ({meetingId, segmentId, marked}) => {
      state.marked ??= {};
      const ids = new Set(state.marked[meetingId] ?? []);
      if (marked) ids.add(segmentId);
      else ids.delete(segmentId);
      state.marked[meetingId] = [...ids];
      save();
    },
    wb_series_agenda: () => [],
    wb_close_reminder: () => {},
    wb_recording_info: () => ({files:0, bytes:0}),
    wb_segment_audio: () => null,
    wb_delete_recordings: () => {},
    wb_calendar_events: () => {
      if (calendarMode === "prompt") return new Promise((resolve) => { pendingCalendar = resolve; });
      if (calendarMode === "error") throw new Error("Calendar query failed (simulated)");
      return calendarReply(calendarMode);
    },
    wb_open_calendar_settings: () => {},
    wb_create_meeting: (args) => {
      const meeting = {id:`meeting-${state.meetings.length + 1}`, createdAt:"2026-11-13T12:00:00Z", ...args};
      meeting.options = normalizeOptions(meeting.options);
      state.meetings.push(meeting);
      state.segments[meeting.id] = [];
      state.gaps[meeting.id] = [];
      save();
      return meeting;
    },
    wb_set_meeting_options: ({meetingId, options}) => {
      const meeting = state.meetings.find((meeting) => meeting.id === meetingId);
      if (!meeting) throw new Error("No se encuentra la reunión");
      meeting.options = normalizeOptions(options);
      save();
      return meeting.options;
    },
    wb_prepare_provider: () => {},
    wb_private_notes: async ({meetingId}) => {
      await holdPrivateNotes;
      const notes = privateNotes[meetingId];
      const model = notesReader(meetingId);
      return notes ? {reading:Boolean(finishReading), model, documents:notes.documents, tooLong:notes.tooLong ?? []}
        : {reading:false, model, documents:[], tooLong:[]};
    },
    wb_read_private_notes: ({meetingId}) => new Promise((resolve, reject) => {
      readPart = (found, reader = notesReader(meetingId)) => {
        for (const document of found ? privateNotes[meetingId].documents : []) for (const page of document.pages) {
          if (!document.ahead) continue;
          page.reader = reader;
          page.pending = reader !== notesReader(meetingId);
          for (const sentence of page.sentences) sentence.gemini = (found[sentence.text] ?? []);
        }
        emit("wb-private-notes", {meetingId});
      };
      finishReading = (found, error, reader) => {
        finishReading = undefined;
        readPart(found, reader);
        if (error) reject(error); else resolve();
      };
    }),
    wb_choose_private: ({meetingId, decisions}) => {
      if (failPrivateChoices > 0) { failPrivateChoices--; throw new Error("Disco lleno (simulado)"); }
      for (const made of decisions) for (const document of privateNotes[meetingId].documents) {
        if (document.id === made.document) document.lost = document.lost.filter((gone) => gone.sentence !== made.sentence);
      }
      for (const made of decisions) for (const document of privateNotes[meetingId].documents) for (const page of document.pages) {
        if (document.id !== made.document || page.place !== made.place) continue;
        for (const sentence of page.sentences) if (sentence.text === made.sentence) sentence.yours = made.hidden;
      }
    },
    wb_cancel_summary: () => {},
    wb_meeting: ({meetingId}) => ({
      meeting:state.meetings.find((meeting) => meeting.id === meetingId),
      segments:state.segments[meetingId], gaps:state.gaps[meetingId], documents:docs(meetingId),
    }),
    wb_answers: ({meetingId}) => state.answers[meetingId] ?? [],
    wb_pin_answer: ({meetingId, answerId, pinned}) => {
      const entry = state.answers[meetingId]?.find(item => item.id === answerId);
      if (!entry) throw new Error("Respuesta de prueba ausente");
      entry.reviewPinned = pinned;
      save();
    },
    wb_start_capture: ({meetingId, options}) => {
      currentMeeting = meetingId;
      currentCapture = options;
      state.meetings.find((meeting) => meeting.id === meetingId).captureStartedMs ??= Date.now();
      save();
      for (const channel of ["mic","system"]) emit("wb-capture", {meetingId, channel, state:"live", level:.15});
      return {globalShortcut, screenshotShortcut};
    },
    wb_change_capture_sources: ({meetingId, options}) => {
      if (meetingId !== currentMeeting) throw new Error("La sesión simulada no está activa");
      if (failSourceChange) throw new Error("No se pudo conectar la fuente simulada");
      currentCapture = options;
    },
    wb_retry_transcription: ({meetingId, channel}) => {
      if (meetingId !== currentMeeting) throw new Error("La sesión simulada no está activa");
      emit("wb-capture", {meetingId, channel, state:"live", level:.15});
    },
    wb_pause_capture: () => {},
    wb_end_capture: ({meetingId}) => {
      state.meetings.find((meeting) => meeting.id === meetingId).endedAt = "2026-11-13T12:50:00Z";
      save();
    },
    list_audio_devices: () => JSON.stringify({
      inputs:[
        {id:"MacBook Pro Microphone",name:"MacBook Pro Microphone",is_default:true},
        {id:"Virtual Desktop Mic",name:"Virtual Desktop Mic",is_default:false},
        {id:"Virtual Desktop Speakers",name:"Virtual Desktop Speakers",is_default:false},
        {id:"Other Loopback",name:"Other Loopback",is_default:false},
      ],
      outputs:[
        {id:"MacBook Pro Speakers",name:"MacBook Pro Speakers",is_default:true},
        {id:"Virtual Desktop Speakers",name:"Virtual Desktop Speakers",is_default:false},
      ],
    }),
    list_local_stt_engines: () => JSON.stringify([
      {engine:"whisper_cpp",models:[
        {definition:{model_id:"large-v3-turbo-q5_0"},is_downloaded:state.whisperTurboInstalled},
      ]},
      {engine:"parakeet_tdt",models:[
        {definition:{model_id:"parakeet-ultra-int8"},is_downloaded:state.ultraInstalled},
      ]},
    ]),
    download_local_stt_model: ({engine, modelId}) => {
      const expectedEngine = modelId === "parakeet-ultra-int8" ? "parakeet_tdt" : "whisper_cpp";
      if (engine !== expectedEngine) throw new Error("Motor inesperado en la descarga simulada");
      setModelDownloaded(modelId, true);
      emit("model_download_progress", {engine, model_id:modelId, percent:100, status:"complete"});
    },
    wb_output_processes: () => [],
    wb_profile_documents: ({profile}) => state.documents.filter(doc => doc.profile === profile)
      .map(doc => ({...doc, allowGemini:false})),
    wb_set_document_consent: ({meetingId, documentId, allow}) => {
      const meeting = state.meetings.find(item => item.id === meetingId);
      const ids = new Set(meeting.geminiDocumentIds ?? []);
      if (allow) ids.add(documentId);
      else ids.delete(documentId);
      meeting.geminiDocumentIds = [...ids];
      save();
    },
    wb_local_context_list: () => localSources,
    wb_screenshots: ({meetingId}) => (state.screenshots[meetingId] ?? []).map(({preview, text, ...rest}) => rest),
    wb_screenshot: ({meetingId, screenshotId}) => (state.screenshots[meetingId] ?? [])
      .find(item => !screenshotId || screenshotId === item.id) ?? null,
    wb_screenshot_preview: () => {
      if (screenshotMode === "hold") return new Promise((resolve) => { pendingScreenshot = resolve; });
      return screenshotMode === "cancel" ? null : png;
    },
    wb_attach_screenshot: ({meetingId, preview, replaceId}) => {
      const entries = state.screenshots[meetingId] ?? [];
      if (replaceId && !entries.some(item => item.id === replaceId)) throw new Error("La captura adjunta cambió");
      const started = state.meetings.find(({id}) => id === meetingId)?.captureStartedMs ?? Date.now();
      const attached = {id:crypto.randomUUID(), startMs:Math.max(0, Date.now() - started), preview,
        text:screenshotText, allowGemini:false, legacy:false};
      state.screenshots[meetingId] = [attached, ...entries.filter(item => item.id !== replaceId)];
      save();
      return attached;
    },
    wb_remove_screenshot: ({meetingId, screenshotId}) => {
      if (!state.screenshots[meetingId]?.some(item => item.id === screenshotId)) throw new Error("La captura adjunta cambió");
      state.screenshots[meetingId] = state.screenshots[meetingId].filter(item => item.id !== screenshotId);
      save();
    },
    wb_set_screenshot_consent: ({meetingId, screenshotId, allow}) => {
      const attached = state.screenshots[meetingId]?.find(item => item.id === screenshotId);
      if (attached?.id !== screenshotId || !attached.text) throw new Error("Esta captura no tiene texto disponible");
      attached.allowGemini = allow;
      save();
    },
    wb_pdf_pages: ({path}) => {
      if (path.endsWith("empty.pdf")) return [{page:1,text:" \n",ocr:true}];
      if (path.endsWith("scan.pdf")) return [{page:1,text:"Portada escaneada",ocr:true},
        {page:2,text:"La clave escaneada es OCR-74.",ocr:true}];
      return [{page:1,text:"Policy handbook: retention decisions require evidence.",ocr:false}];
    },
    wb_add_document: (args) => {
      const doc = {id:`pdf-${state.documents.length + 1}`, pageCount:args.pages.length,
        ocrPages:args.pages.filter((page) => page.ocr).length, ...args};
      state.documents.push(doc); save(); return doc;
    },
    wb_document_page: ({meetingId, documentId, page}) => docs(meetingId)
      .find((doc) => doc.id === documentId).pages.find((record) => record.page === page),
    wb_search: ({meetingId, query}) => ({sources: [...state.segments[meetingId].map(source), ...docs(meetingId).flatMap(pages)]
      .filter((ref) => ref.text.toLowerCase().includes(query.toLowerCase()))}),
    wb_review_segment: ({meetingId, segmentId, review}) => {
      const segment = state.segments[meetingId].find((item) => item.id === segmentId);
      const changed = ["text", "status", "topic", "summary", "owner", "due"].some(key => (segment[key] ?? "") !== (review[key] ?? ""));
      const reviewed = !!review.confirm || (!!segment.reviewed && !changed);
      Object.assign(segment, review, {reviewed, includeInTickets:review.confirm ? !!review.includeInTickets : reviewed && segment.includeInTickets});
      state.revisions ??= {};
      state.revisions[meetingId] = (state.revisions[meetingId] ?? 1) + 1;
      save();
    },
    wb_summary_draft: ({meetingId}) => ({markdown: null, previous: null, revision: "r" + (state.revisions?.[meetingId] ?? 1), needsReview: false}),
    wb_preview_exports: ({meetingId}) => ({meetingId, revision: "r" + (state.revisions?.[meetingId] ?? 1),
      cutoffMs: Math.max(0, ...state.segments[meetingId].map(({endMs}) => endMs)), documents: markdown(meetingId)}),
    wb_reveal_export: () => undefined,
    wb_publish: () => "http://127.0.0.1:8790/meetings/synthetic",
    wb_export: ({directory}) => ["transcripcion.md","acta.md","tickets.md","brief-claude.md"]
      .map((filename) => `${directory}/${filename}`),
    wb_has_secret: () => false,
    wb_gemini_access_status: () => !localGemini.enabled ? geminiAccess
      : !localGemini.unlocked ? "locked" : localGemini.hasKey ? "ready" : "missing",
    wb_authorize_gemini: () => { geminiAccess = "ready"; },
    wb_local_gemini_status: () => ({enabled:localGemini.enabled, unlocked:localGemini.unlocked}),
    wb_configure_local_gemini: ({passphrase, value, importExisting}) => {
      if (localGemini.enabled) throw new Error("Almacenamiento ya activado");
      const hasKey = Boolean(value) || importExisting && geminiAccess !== "missing";
      Object.assign(localGemini, {enabled:true, unlocked:true, hasKey, passphrase});
    },
    wb_unlock_local_gemini: ({passphrase}) => {
      if (passphrase !== localGemini.passphrase) throw new Error("Contraseña local incorrecta.");
      localGemini.unlocked = true;
    },
    wb_lock_local_gemini: () => { localGemini.unlocked = false; },
    wb_set_secret: ({kind, value}) => {
      if (kind !== "gemini") return;
      if (localGemini.enabled) {
        if (!localGemini.unlocked) throw new Error("Almacenamiento bloqueado");
        localGemini.hasKey = Boolean(value);
      } else geminiAccess = value ? "ready" : "missing";
    },
    wb_ask: ({ask}) => {
      if (offline) throw new Error("Proveedor simulado sin conexión");
      if (window.fixture.askError) throw new Error(window.fixture.askError);
      return new Promise((resolve, reject) => {
        const finish = () => {
          waiting.delete(ask.requestId);
          const result = { ...reply(ask), retryOf:ask.retryOf };
          if (result.automaticOutcome === "unanswered" || (result.text.trim() && (!ask.automatic || result.proposal || result.sources.length))) {
            const heading = ask.focusSegmentId && !ask.automatic && !ask.focusedQuestion
              ? state.segments[ask.meetingId].find(({id}) => id === ask.focusSegmentId)?.text : ask.question;
            const saved = state.answers[ask.meetingId] ??= [];
            saved.unshift({id:ask.requestId, question:heading ?? ask.question,
              createdAt:new Date().toISOString(), automatic:Boolean(ask.automatic),
              focusSegmentId:ask.focusSegmentId, answer:result});
            save();
          }
          emit("wb-answer", {requestId:ask.requestId, text:result.text});
          resolve(result);
        };
        const ms = [...delayed].some((part) => ask.question.includes(part)) ? 15000 : 30;
        if (ask.automatic) emit("wb-answer", {requestId:ask.requestId, text:"Borrador automático sin verificar"});
        const timer = setTimeout(finish, ms);
        waiting.set(ask.requestId, () => {clearTimeout(timer); reject(new Error("Consulta cancelada"));});
      });
    },
    wb_cancel: ({requestId}) => {
      waiting.get(requestId)?.();
      waiting.delete(requestId);
    },
    "plugin:dialog|open": ({options}) => {
      if (options.directory) return "/tmp/exports";
      if (options.multiple) return [setupPdf];
      return files.shift() ?? null;
    },
  };
  window.isTauri = true;
  if (macTitlebar) window.__WB_MAC_TITLEBAR__ = true;
  window.__TAURI_INTERNALS__ = {
    metadata: {currentWindow:{label:"launcher"}, currentWebview:{label:"launcher"}},
    invoke: async (name, args) => {
      if (name === "plugin:event|listen") {
        if (!listeners.has(args.event)) listeners.set(args.event, new Set());
        listeners.get(args.event).add(args.handler);
        return args.handler;
      }
      if (name === "plugin:event|unlisten") {listeners.get(args.event)?.delete(args.eventId); return;}
      calls.push({name,args:args && JSON.parse(JSON.stringify(args))});
      if (name === "plugin:window|is_maximized") return maximized;
      if (name === "plugin:window|is_fullscreen") return fullscreen;
      if (name === "plugin:window|toggle_maximize") {
        maximized = !maximized;
        window.dispatchEvent(new Event("resize"));
      }
      if (name === "plugin:window|set_fullscreen") {
        fullscreen = args.value;
        window.dispatchEvent(new Event("resize"));
      }
      if (name === "plugin:window|inner_size" || name === "plugin:window|outer_size") return scaleGeometry(windowSize, screen.scaleFactor);
      if (name === "plugin:window|outer_position") return scaleGeometry(windowPosition, screen.scaleFactor);
      if (name === "plugin:window|current_monitor") return screen;
      if (name === "plugin:window|scale_factor") return screen.scaleFactor;
      if (name === "plugin:window|set_size") windowSize = logicalGeometry(args.value);
      if (name === "plugin:window|set_position") windowPosition = logicalGeometry(args.value);
      if (name.startsWith("plugin:window|")) return;
      if (!(name in handlers)) throw new Error(`Missing mock: ${name}`);
      return structuredClone(await handlers[name](args));
    },
    transformCallback: (fn) => {const id = callbacks.size + 1; callbacks.set(id, fn); return id;},
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: (name, id) => {listeners.get(name)?.delete(id); callbacks.delete(id);},
  };
  window.fixture = {
    calls, state, event, setModelDownloaded,
    captureStatus: (channel, transcription, level = .15) => emit("wb-capture", {meetingId:currentMeeting, channel, state:"live", level, transcription}),
    answerLatest: (meetingId = currentMeeting) => emit("wb-answer-latest", {meetingId}),
    setGlobalShortcut: (registered) => {globalShortcut = registered;},
    setScreenshotShortcut: (registered) => {screenshotShortcut = registered;},
    screenshotShortcut: (meetingId = currentMeeting) => emit("wb-screenshot-shortcut", {meetingId}),
    setScreenshotMode: (mode) => {screenshotMode = mode;},
    setScreenshotText: (text) => {screenshotText = text;},
    completeScreenshot: () => {
      if (!pendingScreenshot) throw new Error("No hay selector pendiente");
      const complete = pendingScreenshot;
      pendingScreenshot = undefined;
      screenshotMode = "image";
      complete(png);
    },
    captureOptions: () => JSON.parse(JSON.stringify(currentCapture)),
    failSourceChange: (enabled) => {failSourceChange = enabled;},
    size: () => windowSize,
    position: () => windowPosition,
    moveToDisplay: ({scale, origin, area, position}) => {
      screen = {
        scaleFactor: scale,
        position: scaleGeometry(origin, scale),
        size: scaleGeometry(area, scale),
        workArea: {position: scaleGeometry(origin, scale), size: scaleGeometry(area, scale)},
      };
      windowPosition = position;
    },
    setPrivateNotes: (meetingId, notes) => {privateNotes[meetingId] = notes;},
    finishReading: (...result) => finishReading(...result),
    readPart: (...result) => readPart(...result),
    holdPrivateNotes: () => {holdPrivateNotes = new Promise((resolve) => {fixture.releasePrivateNotes = resolve;});},
    failPrivateChoices: (count) => {failPrivateChoices = count;},
    setCalendar: (mode) => {calendarMode = mode;},
    setGeminiAccess: (access) => {geminiAccess = access;},
    completeCalendarPermission: (mode) => {
      if (!pendingCalendar) throw new Error("No hay solicitud de calendario pendiente");
      const complete = pendingCalendar;
      pendingCalendar = undefined;
      calendarMode = mode;
      complete(calendarReply(mode));
    },
    setSetupPdf: (path) => {setupPdf = path;},
    outage: (enabled) => {offline = enabled;},
    delay: (phrase, enable) => enable ? delayed.add(phrase) : delayed.delete(phrase),
    automaticOutcome: (question, outcome) => automaticOutcomes.set(question, outcome),
    time: (seconds) => {
      const started = state.meetings.find((meeting) => meeting.id === currentMeeting)?.captureStartedMs;
      if (started !== undefined) virtualOffset = started + seconds * 1000 - realNow();
    },
    play: ({from,to}) => turns.filter((row) => row.at >= from && row.at <= to)
      .forEach((row) => caption(currentMeeting,row,true)),
    emit: ({tag,text,isFinal}) => {
      const row = turns.find((item) => item.tag === tag);
      caption(currentMeeting, {...row, text:text ?? row.text}, isFinal);
    },
    speech: ({id,text,isFinal,at=2990,channel="remote"}) => caption(currentMeeting, {id, text, at, end:at+1, channel, language:"es"}, isFinal),
    forgetSpeech: (id) => {
      state.segments[currentMeeting] = state.segments[currentMeeting].filter((segment) => segment.id !== id);
      save();
    },
    gap: (open) => {
      const change = controls.find((control) => control.scope === "remote");
      if (open) {
        state.gaps[currentMeeting].push({id:"remote-device-gap", startMs:change.start * 1000,
          channel:"system", reason:"Dispositivo remoto desconectado"});
      } else {
        state.gaps[currentMeeting].find((gap) => gap.id === "remote-device-gap").endMs = change.end * 1000;
      }
      save();
      emit("wb-gap", {meetingId:currentMeeting});
      emit("wb-capture", {meetingId:currentMeeting, channel:"system", state:open ? "gap" : "live", level:0});
    },
  };
}
"""


def check(results, name, begin):
    elapsed_ms = round((perf_counter() - begin) * 1000, 1)
    results.append({"case": name, "result": "pass", "elapsed_ms": elapsed_ms})
    print(f"{name}: PASS {elapsed_ms:.1f} ms", flush=True)


def check_whisperdev_credit(browser, url, artifacts, results):
    start = perf_counter()
    session = {"id": "test-history", "title": "Project Aster", "profile": "meeting",
               "language": "auto", "createdAt": "2026-11-13T12:00:00Z", "endedAt": "2026-11-13T12:50:00Z"}
    for locale, settings, byline in [("es-ES", "Ajustes", "Una app de"), ("en-US", "Settings", "An app by")]:
        for saved in (False, True):
            page = browser.new_page(locale=locale, viewport={"width": 760, "height": 580})
            try:
                data = {"turns": [], "controls": [], "savedMeetings": [session] if saved else []}
                page.add_init_script(f"({MOCK})({json.dumps(data)})")
                page.goto(url, wait_until="networkidle")
                expect(page.locator(".library-list" if saved else ".first-meeting")).to_be_visible()
                expect(page.locator(".window-controls")).to_have_count(0)
                link = page.get_by_role("link", name=re.compile("^WhisperDev"))
                expect(link).to_be_in_viewport(ratio=1)
                assert page.locator(".topbar").evaluate("el => el.scrollWidth <= el.clientWidth")
                calls = "fixture.calls.filter(c => c.name === 'wb_open_whisperdev')"
                assert not page.evaluate(calls)
                if artifacts:
                    artifacts.mkdir(parents=True, exist_ok=True)
                    kind = "history" if saved else "empty"
                    page.screenshot(path=artifacts / f"whisperdev-{kind}-{locale}.png")
                page.keyboard.press("Tab")
                expect(link).to_be_focused()
                page.keyboard.press("Enter")
                assert len(page.evaluate(calls)) == 1
                page.get_by_role("button", name=settings, exact=True).click()
                footer = page.locator(".settings-about")
                expect(footer).to_contain_text(byline)
                website = footer.get_by_role("link", name=re.compile("^WhisperDev"))
                expect(website).to_be_in_viewport(ratio=1)
                if artifacts and not saved:
                    page.screenshot(path=artifacts / f"whisperdev-settings-{locale}.png")
                page.evaluate("fixture.failWebsite = true")
                website.click()
                expect(footer.get_by_role("alert")).to_contain_text("whisperdev.es")
                page.evaluate("fixture.failWebsite = false")
                website.press("Enter")
                expect(footer.get_by_role("alert")).to_have_count(0)
                requests = page.evaluate(calls)
                assert len(requests) == 3 and all(not call.get("args") for call in requests)
                assert len(page.context.pages) == 1 and page.url.rstrip("/") == url.rstrip("/")
            finally:
                page.close()
    check(results, "WhisperDev credit, keyboard, fixed destination and retry in both languages at 760 × 580", start)


def fixed_bar(page):
    """Rule, window controls, brand and Settings. They stay put between screens."""
    return page.evaluate("""() => {
      const bar = document.querySelector('.topbar, .live-toolbar');
      const settings = [...bar.querySelectorAll('button')].find(el => ['Ajustes', 'Settings'].includes(el.ariaLabel));
      const below = bar.matches('.topbar') ? bar.getBoundingClientRect().bottom - 1 : bar.querySelector('.live-tracks').getBoundingClientRect().top;
      const box = el => { const r = el.getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round); };
      return [Math.round(below), box(bar.querySelector('.window-controls')), box(bar.querySelector('.brand img')), box(settings)];
    }""")


def check_mac_window_and_recovery(browser, url, artifacts, results):
    meeting = {"id": "window-probe", "title": "Project Pavo", "profile": "interview",
               "language": "auto", "createdAt": "2026-11-27T14:00:00Z",
               "options": {"captureModel": "parakeet-ultra", "provider": "gemini_flash",
                           "responseModel": "gemini-3.5-flash-lite"}}
    other = {**meeting, "id": "other", "title": "Other project"}
    manifest = {"turns": [], "controls": [], "macTitlebar": True, "savedMeetings": [meeting, other]}
    for locale in ("es-ES", "en-US"):
        start = perf_counter()
        spanish = locale == "es-ES"
        size = {"width": 760, "height": 580}
        page = browser.new_page(locale=locale, viewport=size)
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        try:
            page.set_default_timeout(5000)
            page.add_init_script(f"({MOCK})({json.dumps(manifest)}); fixture.setGeminiAccess('ready');")
            page.goto(url, wait_until="networkidle")
            controls = page.get_by_role("group", name="Controles de ventana" if spanish else "Window controls")
            close = controls.get_by_role("button", name="Cerrar ventana" if spanish else "Close window")
            minimize = controls.get_by_role("button", name="Minimizar ventana" if spanish else "Minimize window")
            zoom = controls.get_by_role("button", name="Maximizar ventana" if spanish else "Maximize window")
            restore = controls.get_by_role("button", name="Restaurar ventana" if spanish else "Restore window")
            exit_full = controls.get_by_role("button", name="Salir de pantalla completa" if spanish else "Exit full screen")
            expect(page.locator(".topbar")).to_have_attribute("data-tauri-drag-region", "deep")
            expect(controls).to_have_attribute("data-tauri-drag-region", "false")
            expect(controls.get_by_role("button")).to_have_count(3)
            for button in (close, minimize, zoom):
                expect(button).to_be_in_viewport(ratio=1)
                assert button.get_attribute("title").startswith(button.get_attribute("aria-label"))
                assert button.bounding_box()["width"] >= 24 and button.bounding_box()["height"] >= 24
            assert page.locator(".topbar").evaluate("el => el.scrollWidth <= el.clientWidth")
            library_bar = fixed_bar(page)
            if artifacts:
                page.screenshot(path=artifacts / f"mac-titlebar-{locale}.png")
            close.focus()
            page.keyboard.press("Tab")
            expect(minimize).to_be_focused()
            minimize.press("Space")
            page.keyboard.press("Tab")
            expect(zoom).to_be_focused()
            zoom.press("Enter")
            expect(restore).to_be_visible()
            restore.click()
            expect(zoom).to_be_visible()
            assert page.evaluate("fixture.calls.filter(c=>c.name==='plugin:window|minimize').length") == 1
            assert page.evaluate("fixture.calls.filter(c=>c.name==='plugin:window|toggle_maximize').length") == 2
            page.get_by_role("button", name=meeting["title"]).click()
            expect(controls).to_be_visible()
            expect(page.locator(".meeting-heading")).to_be_visible()
            assert page.locator(".topbar").evaluate("el => el.scrollWidth <= el.clientWidth")
            assert fixed_bar(page) == library_bar
            page.get_by_role("button", name="Iniciar captura" if spanish else "Start capture").click()
            toolbar = page.locator(".live-toolbar")
            expect(toolbar).to_have_attribute("data-tauri-drag-region", "deep")
            assert fixed_bar(page) == library_bar
            assert toolbar.evaluate("el => el.scrollWidth <= el.clientWidth")
            compact = toolbar.get_by_role("button", name="Modo compacto" if spanish else "Compact mode")
            zoom.click(modifiers=["Alt"])
            expect(exit_full).to_be_visible()
            expect(minimize).to_be_disabled()
            expect(compact).to_be_disabled()
            assert toolbar.get_attribute("data-tauri-drag-region") is None
            exit_full.press("Enter")
            expect(zoom).to_be_visible()
            expect(compact).to_be_enabled()

            failure = "Gemini no está disponible (503). Espera 30 s o cambia de modelo." if spanish else "Gemini is unavailable (503). Wait 30 s or switch models."
            page.evaluate("error => fixture.askError = error", failure)
            composer = page.locator(".ask input")
            composer.fill("What happens when this operation is repeated?")
            composer.press("Enter")
            card = page.locator(".suggestion").first
            expect(card.get_by_role("alert")).to_have_text(failure)
            actions = card.locator(".suggestion-actions")
            retry = actions.get_by_role("button", name="Reintentar" if spanish else "Retry")
            change = actions.get_by_role("button", name="Cambiar proveedor" if spanish else "Switch provider")
            alternate = actions.get_by_role("button", name="Usar Gemini 3.1 Flash-Lite" if spanish else "Use Gemini 3.1 Flash-Lite")

            def check_action_spacing(count):
                expect(actions.get_by_role("button")).to_have_count(count)
                assert actions.evaluate("""group => {
                    const boxes = Array.from(group.children, button => button.getBoundingClientRect());
                    return group.scrollWidth <= group.clientWidth && boxes.every((box, i) =>
                        box.width > 0 && box.height > 0 && boxes.slice(i+1).every(next =>
                            next.left - box.right >= 7.9 || next.top - box.bottom >= 7.9));
                }""")

            check_action_spacing(3)
            change.press("Enter")
            expect(page.locator(".provider-select select")).to_be_focused()
            compact.click()
            page.wait_for_function("fixture.size().width === 690")
            page.set_viewport_size({"width": 510, "height": 400})
            expect(controls).to_have_count(0)
            assert toolbar.get_attribute("data-tauri-drag-region") is None
            check_action_spacing(3)
            assert actions.evaluate("""group => group.getBoundingClientRect().bottom <=
                group.closest('.suggestions').getBoundingClientRect().bottom + 1""")
            if artifacts:
                page.screenshot(path=artifacts / f"mac-overlay-503-{locale}.png")
            compact.click()
            page.set_viewport_size(size)
            page.wait_for_function("fixture.size().width === 1280")
            expect(controls).to_be_visible()
            assert not page.evaluate("fixture.calls.some(c=>c.name==='plugin:window|set_decorations')")
            alternate.press("Enter")
            expect(card.get_by_role("status")).to_contain_text("gemini-3.1-flash-lite")
            check_action_spacing(2)
            requests = "fixture.calls.filter(c=>c.name==='wb_ask').map(c=>c.args.ask)"
            assert len(page.evaluate(requests)) == 1
            assert page.evaluate("fixture.state.meetings.find(m=>m.id==='other').options.responseModel") == "gemini-3.5-flash-lite"
            assert page.evaluate("fixture.state.meetings.find(m=>m.id==='window-probe').options.responseModel") == "gemini-3.1-flash-lite"
            page.evaluate("fixture.askError = 'Quota (429)'")
            retry.press("Enter")
            expect(card.get_by_role("alert")).to_have_text("Quota (429)")
            check_action_spacing(2)
            sent = page.evaluate(requests)
            assert len(sent) == 2 and sent[0]["question"] == sent[1]["question"]
            assert sent[1]["provider"] == "gemini_flash" and sent[1]["model"] == "gemini-3.1-flash-lite"
            close.press("Enter")
            page.wait_for_function("fixture.calls.filter(c=>c.name==='plugin:window|close').length === 1")
            assert not page.evaluate("fixture.calls.some(c=>c.name==='plugin:window|destroy')")
            assert not errors, errors
            check(results, f"macOS titlebar, full screen, overlay and explicit Flash recovery · {locale}", start)
        finally:
            page.close()


def check_ui_languages(browser, manifest, url, artifacts, results):
    meeting_id = "language-fixture"
    title = "Aster · Reunión de prueba"
    meeting = {
        "id": meeting_id, "title": title, "createdAt": "2026-11-13T12:00:00Z",
        "language": "es", "profile": "meeting",
        "options": {"captureModel": "parakeet-ultra", "provider": "ollama"},
    }
    page = browser.new_page(locale="en-US", viewport={"width": 1080, "height": 720})
    page.set_default_timeout(8000)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    setup = {**manifest, "savedMeetings": [meeting]}
    page.add_init_script(f"({MOCK})({json.dumps(setup, ensure_ascii=False)})")
    try:
        start = perf_counter()
        page.goto(url, wait_until="networkidle")
        button = lambda name: page.get_by_role("button", name=name, exact=True)
        document = page.locator("html")
        expect(document).to_have_attribute("lang", "en")
        expect(button("New meeting")).to_be_visible()
        page.wait_for_function(
            "fixture.calls.some(({name,args}) => name === 'wb_set_ui_locale' && args.locale === 'en')"
        )
        button("Settings").click()
        page.get_by_role("tab", name="Window & language", exact=True).click()
        language_picker = page.locator("#ui-language")
        expect(language_picker).to_have_value("system")
        page.get_by_role("combobox", name="Interface language", exact=True).select_option("es")
        expect(document).to_have_attribute("lang", "es")
        expect(page.get_by_role("combobox", name="Idioma de la interfaz", exact=True)).to_have_value("es")
        page.wait_for_function(
            "fixture.calls.some(({name,args}) => name === 'wb_set_ui_locale' && args.locale === 'es')"
        )
        page.reload(wait_until="networkidle")
        expect(button("Nueva reunión")).to_be_visible()
        button("Ajustes").click()
        page.get_by_role("tab", name="Ventana e idioma", exact=True).click()
        expect(language_picker).to_have_value("es")
        language_picker.select_option("en")
        expect(document).to_have_attribute("lang", "en")
        expect(page.get_by_role("combobox", name="Interface language", exact=True)).to_have_value("en")
        page.reload(wait_until="networkidle")
        expect(button("New meeting")).to_be_visible()
        button("Settings").click()
        page.get_by_role("tab", name="Window & language", exact=True).click()
        expect(language_picker).to_have_value("en")
        language_picker.select_option("system")
        expect(language_picker).to_have_value("system")
        button("Close").click()
        check(results, "Interface follows system language and persists explicit Spanish and English preferences", start)

        start = perf_counter()
        page.get_by_role("button", name=re.compile(f"^{re.escape(title)}")).click()
        expect(page.get_by_role("heading", name=title, exact=True)).to_be_visible()
        button("Start capture").click()
        page.wait_for_function("fixture.calls.some(({name}) => name === 'wb_start_capture')")
        assert page.evaluate(
            "(id) => fixture.state.meetings.find(meeting => meeting.id === id).language", meeting_id
        ) == "es"
        sentence = "Acordamos conservar los datos durante treinta días."
        page.evaluate(
            "(text) => fixture.speech({id: 'locale-turn', text, channel: 'remote', at: 180, isFinal: true})",
            sentence,
        )
        expect(page.locator("#segment-locale-turn")).to_contain_text(sentence)
        expect(page.get_by_role("heading", name="Transcript", exact=True)).to_be_visible()
        expect(page.get_by_role("heading", name="Assistant", exact=True)).to_be_visible()
        page.locator(".live-toolbar").get_by_role("button", name="Settings", exact=True).click()
        page.get_by_role("tab", name="Window & language", exact=True).click()
        expect(page.locator(".whisperdev-credit")).to_have_count(0)
        language_picker.select_option("es")
        expect(document).to_have_attribute("lang", "es")
        language_picker.select_option("en")
        expect(document).to_have_attribute("lang", "en")
        button("Close").click()
        assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_start_capture').length") == 1
        expect(page.locator("#segment-locale-turn")).to_contain_text(sentence)
        if artifacts:
            artifacts.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=artifacts / "whisperbuddy-live-en-simulated.png")
        button("Compact mode").click()
        page.set_viewport_size({"width": 510, "height": 410})
        expect(page.locator(".workspace")).to_have_class(re.compile("compact-mode"))
        expect(page.locator(".whisperdev-credit")).to_have_count(0)
        toolbar = page.locator(".live-toolbar")
        expect(toolbar.get_by_role("button", name="Assistant", exact=True)).to_be_visible()
        expect(toolbar.get_by_role("button", name="Transcript", exact=True)).to_be_visible()
        assert toolbar.evaluate("(element) => element.scrollWidth <= element.clientWidth + 1")
        assert toolbar.evaluate("""el => el.querySelector('.overlay-transcript').getBoundingClientRect().left
          < el.querySelector('.overlay-assistant').getBoundingClientRect().left""")
        view = toolbar.get_by_role("button", name="View", exact=True)
        strip = toolbar.get_by_role("button", name="Transcript strip", exact=True)
        view.press("Enter")
        page.keyboard.press("Tab")
        expect(strip).to_be_focused()
        page.keyboard.press("Shift+Tab")
        expect(view).to_be_focused()
        page.keyboard.press("Escape")
        expect(view).to_have_attribute("aria-expanded", "false")
        view.press("Enter")
        for control in (strip, toolbar.get_by_role("button", name="Keep on top"),
                        toolbar.get_by_role("slider", name="Background opacity"),
                        toolbar.get_by_role("button", name="Settings", exact=True), button("Compact mode")):
            page.keyboard.press("Tab")
            expect(control).to_be_focused()
        expect(view).to_have_attribute("aria-expanded", "false")
        expect(page.locator("#segment-locale-turn")).to_contain_text(sentence)
        check(results, "English live and floating controls keep Spanish transcription and fit at 510 px", start)
        assert not errors, errors
    finally:
        page.close()


def check_live_capture_context(browser, manifest, url, artifacts, results):
    title = "Continuidad de captura ficticia"
    meeting = {"id": "live-context", "title": title, "createdAt": "2026-11-13T12:00:00Z",
               "language": "auto", "profile": "meeting", "options": {"autoAnswer": False,
               "retainAudio": True, "audioConsent": False, "captureModel": "parakeet-ultra", "provider": "ollama"}}
    page = browser.new_page(locale="es-ES", viewport={"width": 1280, "height": 900})
    try:
        note = {"id": "test-note", "kind": "obsidian", "label": "Contrato", "path": "/tmp/Contrato.md",
                "files": 1, "allowGemini": False, "scope": {"kind": "meeting", "id": meeting["id"]}}
        data = {**manifest, "savedMeetings": [meeting], "localSources": [note]}
        page.add_init_script(f"({MOCK})({json.dumps(data, ensure_ascii=False)})")
        page.goto(url, wait_until="networkidle")
        button = page.get_by_role
        button("navigation", name="Sesiones guardadas").get_by_role("button", name=title).click()
        button("button", name="Iniciar captura").click()
        tracks = button("group", name="Pistas de audio")
        mic, remote = (tracks.get_by_role("img", name=f"{label} conectado") for label in ("Micrófono", "Audio remoto"))
        expect(mic).to_be_visible()
        expect(remote).to_be_visible()

        start = perf_counter()
        page.evaluate("fixture.emit({tag:'intro',text:'Good morning, Lu',isFinal:false})")
        turn = page.locator("#segment-turn-01")
        expect(turn).to_contain_text("Provisional")
        page.evaluate("window.firstCaptionNode = document.querySelector('#segment-turn-01')")
        meeting_reads = "fixture.calls.filter(({name}) => name === 'wb_meeting').length"
        reads_before = page.evaluate(meeting_reads)
        page.evaluate("fixture.emit({tag:'intro',isFinal:true})")
        expect(turn).to_contain_text("Good morning, Lucía")
        expect(turn).not_to_contain_text("Provisional")
        assert page.evaluate("document.querySelector('#segment-turn-01') === window.firstCaptionNode")
        assert page.evaluate(meeting_reads) == reads_before
        check(results, "Final caption updates the provisional row without reloading the meeting", start)

        start = perf_counter()
        page.evaluate("fixture.captureStatus('system', {state:'failed',detail:'El transcriptor simulado se cerró',retryAvailable:true})")
        expect(mic).to_be_visible()
        expect(remote).to_be_visible()
        expect(tracks.get_by_text("Transcripción interrumpida", exact=True)).to_be_visible()
        tracks.get_by_role("button", name="Reintentar transcripción de audio remoto").click()
        expect(tracks.get_by_text("Transcripción interrumpida", exact=True)).not_to_be_attached()
        assert page.evaluate("fixture.calls.find(({name}) => name === 'wb_retry_transcription').args.channel") == "system"
        assert page.evaluate("fixture.calls.every(({name}) => !['wb_pause_capture','wb_end_capture'].includes(name))")
        expect(mic).to_be_visible()
        expect(remote).to_be_visible()
        check(results, "Decoder failure preserves both signals and retries only the affected track", start)

        start = perf_counter()
        answer = page.locator(".live-shell .live-answer")
        asks = "fixture.calls.filter(({name}) => name === 'wb_ask')"
        page.evaluate("fixture.speech({id:'partial',text:'¿Se ha aprobado',isFinal:false,at:1})")
        expect(page.locator("#meeting-target time")).to_have_text("00:01")
        answer.click()
        expect(page.locator("#meeting-target")).to_contain_text("Esperando fin de frase")
        assert page.evaluate(f"{asks}.length") == 0
        page.evaluate("fixture.speech({id:'partial',text:'¿Se ha aprobado el plazo?',isFinal:true,at:1})")
        page.wait_for_function(f"{asks}.length === 1")
        assert page.evaluate(f"{asks}[0].args.ask.focusSegmentId") == "partial"
        button("button", name="Aclarar", exact=True).click()
        page.wait_for_function(f"{asks}.length === 2")
        clarification = page.evaluate(f"{asks}.at(-1).args.ask")
        assert clarification["focusSegmentId"] == "partial" and clarification["focusedQuestion"]
        assert clarification["turnAction"] == "clarify" and "pregunta breve" in clarification["question"]
        button("button", name="Guardar para el cierre", exact=True).click()
        bookmark = button("button", name="Guardada para el cierre", exact=True)
        expect(bookmark).to_be_visible()
        assert page.evaluate("fixture.state.answers['live-context'][0].reviewPinned")
        bookmark.click()
        expect(button("button", name="Guardar para el cierre", exact=True)).to_be_visible()
        button("button", name="Contrastar", exact=True).click()
        page.wait_for_function(f"{asks}.length === 3")
        compare = page.evaluate(f"{asks}.at(-1).args.ask")
        assert compare["focusSegmentId"] == "partial" and compare["focusedQuestion"]
        assert compare["turnAction"] == "compare" and "Contrasta esta" in compare["question"]
        expect(page.get_by_text("Fuentes sin citar · notas, repositorio", exact=True)).to_be_visible()
        expect(page.get_by_text("Comprueba el plazo. No aparece en las citas · 90 días", exact=True)).to_be_visible()
        if artifacts:
            artifacts.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=artifacts / "whisperbuddy-compare-simulated.png")
        check(results, "Reply, Clarify and Compare preserve the confirmed speaker and action", start)

        start = perf_counter()
        auto = page.locator(".live-auto")
        auto.click()
        expect(auto).to_have_attribute("aria-pressed", "true")
        provider = button("region", name="Asistencia").get_by_role("combobox")
        page.evaluate("fixture.speech({id:'local-only',text:'¿Quién aprueba el contrato?',at:3,isFinal:true})")
        provider.select_option("gemini_flash")
        expect(page.locator(".live-route")).to_contain_text("Gemini Flash")
        page.wait_for_timeout(1100)
        assert page.evaluate(f"{asks}.length") == 3, "A waiting turn must not cross providers"
        provider.select_option("gemini_live")
        expect(auto).to_have_attribute("aria-pressed", "false")
        expect(auto).to_have_accessible_name(re.compile("Falta permiso de audio"))
        auto.click()
        expect(page.get_by_label("Enviar hasta 12 s de audio reciente")).not_to_be_checked()
        provider.select_option("ollama")
        page.get_by_label("Auto-Answer", exact=True).uncheck()
        page.locator(".assistant-options > summary").click()
        check(results, "Switching provider drops pending Auto questions and Live identifies missing consent", start)

        start = perf_counter()
        page.locator(".documents > summary").click()
        button("button", name="Entregables", exact=True).click()
        exports = button("dialog", name="Entregables de la reunión")
        transcript_tab = exports.get_by_role("tab", name="Transcripción")
        transcript_tab.focus()
        transcript_tab.press("ArrowRight")
        expect(exports.get_by_role("tab", name="Acta")).to_be_focused()
        transcript_tab.click()
        exports.get_by_role("button", name="Ver Markdown").click()
        panel = exports.get_by_role("tabpanel")
        original = panel.inner_text()
        expect(exports.get_by_text(re.compile(r"^Vista del minuto \d{2}:\d{2}$"))).to_be_visible()
        marker = "Una intervención que llegó con los entregables abiertos."
        page.evaluate("(text) => fixture.emit({tag:'confirmed-retention', text, isFinal:true})", marker)
        expect(panel).not_to_contain_text(marker)
        exports.get_by_role("button", name="Guardar los cuatro").click()
        expect(exports.get_by_text("Se guardaron 4 archivos.")).to_be_visible()
        saved = page.evaluate("fixture.calls.findLast(({name}) => name === 'wb_export').args.snapshot")
        assert saved["documents"]["transcript"] == original
        exports.get_by_role("button", name="Publicar en servidor privado").click()
        publish = button("dialog", name="Publicar en servidor privado")
        publish.get_by_role("button", name="Publicar reunión").click()
        expect(publish.get_by_label("Enlace de la reunión")).to_be_visible()
        published = page.evaluate("fixture.calls.findLast(({name}) => name === 'wb_publish').args.snapshot")
        assert published == saved
        publish.get_by_role("button", name="Volver a entregables").click()
        exports.get_by_role("button", name="Actualizar vista").click()
        expect(panel).to_contain_text(marker)
        exports.get_by_role("button", name="Guardar los cuatro").click()
        expect(exports.get_by_text("Se guardaron 4 archivos.")).to_be_visible()
        refreshed = page.evaluate("fixture.calls.findLast(({name}) => name === 'wb_export').args.snapshot")
        assert marker in refreshed["documents"]["transcript"] and refreshed["cutoffMs"] > saved["cutoffMs"]
        exports.get_by_role("button", name="Cerrar").click()
        page.locator(".documents > summary").click()
        check(results, "Live preview, file save and publication share the same revision until refresh", start)

        start = perf_counter()
        capture = page.locator(".live-shell").get_by_role("button", name="Capturar pantalla")
        capture.click()
        button("button", name="Adjuntar a esta reunión").click()
        page.locator(".documents > summary").click()
        attached = button("button", name="Ver captura adjunta")
        attached.click()
        dialog = button("dialog", name=re.compile(r"Captura ·"))
        permit = dialog.get_by_label("Permitir el envío del texto al proveedor remoto")
        expect(permit).not_to_be_checked()
        dialog.get_by_text("Texto reconocido", exact=True).click()
        expect(dialog.get_by_text("Factura CAP-74 · Retención 37 días", exact=True)).to_be_visible()
        dialog.get_by_role("button", name="Cerrar").click()

        def ask_capture(suffix):
            question = f"¿Cuál es el código de la captura? {suffix}"
            button("textbox", name="Pregunta para el asistente").fill(question)
            button("button", name="Enviar pregunta").click()
            return page.locator(".suggestion").filter(has=button("heading", name=question, exact=True))

        local = ask_capture("Local")
        expect(local.get_by_text("Factura CAP-74 · Retención 37 días", exact=False)).to_be_visible()
        old_cite = local.get_by_role("button", name=re.compile(r"Captura ·"))
        old_cite.click()
        expect(dialog).to_be_visible()
        dialog.get_by_role("button", name="Cerrar").click()

        page.evaluate("fixture.setGeminiAccess('ready')")
        provider = button("region", name="Asistencia").get_by_role("combobox")
        provider.select_option("gemini_flash")
        blocked = ask_capture("Antes de autorizar")
        expect(blocked.get_by_text("No hay texto autorizado de la captura.")).to_be_visible()
        expect(blocked.get_by_role("button", name=re.compile(r"Captura ·"))).to_have_count(0)
        attached.click()
        permit.check()
        expect(permit).to_be_checked()
        dialog.get_by_role("button", name="Cerrar").click()
        cloud = ask_capture("Con permiso")
        expect(cloud.get_by_text("Factura CAP-74 · Retención 37 días", exact=False)).to_be_visible()
        expect(cloud.get_by_role("button", name=re.compile(r"Captura ·"))).to_be_visible()
        check(results, "Local screenshot OCR is cited and remote text requires explicit consent", start)

        start = perf_counter()
        notice = "Solo cita tus notas. No se ha comprobado en el código."
        button("textbox", name="Pregunta para el asistente").fill("¿Quién avisa a los clientes?")
        button("button", name="Enviar pregunta").click()
        from_notes = page.locator(".suggestion").filter(has=button("heading", name="¿Quién avisa a los clientes?", exact=True))
        expect(from_notes.get_by_text("Ana, el lunes", exact=False)).to_be_visible()
        expect(from_notes.get_by_text(notice, exact=True)).to_be_visible()
        expect(cloud.get_by_text(notice, exact=True)).to_have_count(0)
        check(results, "An answer that only cites notes says that the code was not checked", start)

        start = perf_counter()
        old_id = page.evaluate("fixture.state.screenshots['live-context'][0].id")
        page.evaluate("fixture.setScreenshotText('Factura CAP-92 · Retención 12 días')")
        capture.click()
        page.get_by_label("Destino de la captura").select_option(old_id)
        button("button", name="Reemplazar captura").click()
        expect(button("dialog", name="Vista previa de la captura")).not_to_be_visible()
        attached.click()
        expect(permit).not_to_be_checked()
        dialog.get_by_text("Texto reconocido", exact=True).click()
        expect(dialog.get_by_text("Factura CAP-92 · Retención 12 días", exact=True)).to_be_visible()
        dialog.get_by_role("button", name="Cerrar").click()
        assert page.evaluate("fixture.state.screenshots['live-context'][0].id") != old_id
        button("button", name=re.compile("Anteriores ·")).click()
        old_cite.click()
        expect(button("alert").filter(has_text="La captura citada se retiró o fue reemplazada.")).to_be_visible()
        expect(dialog).not_to_be_visible()
        assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_screenshot').at(-1).args.screenshotId") == old_id
        capture.click()
        button("button", name="Adjuntar a esta reunión").click()
        expect(attached).to_have_count(2)
        button("button", name="Retirar captura").first.click()
        expect(attached).to_have_count(1)
        button("button", name="Retirar captura").click()
        expect(attached).not_to_be_visible()
        check(results, "Replacing a screenshot resets consent and old citations never resolve to the new image", start)
    finally:
        page.close()


def check_audio_preferences(browser, manifest, url, results):
    start = perf_counter()
    scenarios = (
        ("Virtual Desktop Mic", "Virtual Desktop Speakers", "default", "output", "default"),
        ("Virtual Desktop Mic", "Virtual Desktop Mic", "default", "output", "default"),
        ("Virtual Desktop Mic", "Other Loopback", "default", "input", "Other Loopback"),
        ("MacBook Pro Microphone", "Virtual Desktop Speakers", "MacBook Pro Microphone", "output", "default"),
    )
    for old_mic, old_system, new_mic, new_source, new_system in scenarios:
        page = browser.new_page(locale="es-ES", viewport={"width": 1280, "height": 900})
        try:
            page.add_init_script(f"({MOCK})({json.dumps(manifest, ensure_ascii=False)})")
            pilot_preferences = {"capture": {
                "micDevice": old_mic, "systemDevice": old_system, "systemIsInput": True,
                "model": "parakeet", "retainAudio": True, "processId": 31,
            }}
            page.add_init_script(f"""
              if (!localStorage.getItem("whisperbuddy.preferences.v1")) {{
                localStorage.setItem("whisperbuddy.preferences.v1", JSON.stringify({json.dumps(pilot_preferences)}));
              }}
            """)
            page.goto(url, wait_until="networkidle")
            page.get_by_role("button", name="Ajustes", exact=True).click()
            settings = page.get_by_role("dialog", name="Ajustes")
            mic = settings.get_by_label("Micrófono")
            source = settings.get_by_label("Fuente remota")
            system = settings.get_by_label("Dispositivo remoto")
            expect(mic).to_have_value(new_mic)
            expect(source).to_have_value(new_source)
            expect(system).to_have_value(new_system)
            expect(settings.get_by_label("Conservar audio en este Mac (WAV)")).to_have_count(0)
            settings.get_by_role("tab", name="Transcripción", exact=True).click()
            expect(settings.get_by_label("Modelo de transcripción")).to_have_value("parakeet-ultra")
            settings.get_by_role("tab", name="Audio", exact=True).click()
            saved_capture = page.evaluate("JSON.parse(localStorage.getItem('whisperbuddy.preferences.v2')).capture")
            assert saved_capture.get("processId") is None

            if old_system != "Virtual Desktop Speakers" or old_mic != "Virtual Desktop Mic":
                continue
            mic.select_option("Virtual Desktop Mic")
            source.select_option("input")
            system.select_option("Virtual Desktop Speakers")
            page.reload(wait_until="networkidle")
            page.get_by_role("button", name="Ajustes", exact=True).click()
            expect(mic).to_have_value("Virtual Desktop Mic")
            expect(source).to_have_value("input")
            expect(system).to_have_value("Virtual Desktop Speakers")
            settings.get_by_role("button", name="Usar dispositivos predeterminados").click()
            expect(mic).to_have_value("default")
            expect(source).to_have_value("output")
            expect(system).to_have_value("default")
        finally:
            page.close()
    check(results, "Pilot audio preferences migrate and explicitly chosen virtual sources remain selectable", start)


def check_retired_model_preferences(browser, manifest, url, results):
    start = perf_counter()
    for retired_model, language, expected in (
        ("parakeet", "auto", "parakeet-ultra"),
        ("whisper", "es", "whisper-turbo"),
        ("whisper-small", "en", "whisper-turbo"),
        ("unknown", "es", "whisper-turbo"),
    ):
        page = browser.new_page(locale="es-ES", viewport={"width": 1280, "height": 900})
        try:
            meeting = {"id": "saved-meeting", "title": "Sesión ficticia guardada", "language": language,
                       "createdAt": "2026-11-13T12:00:00Z", "profile": "meeting"}
            arguments = {**manifest, "savedMeetings": [meeting]}
            preferences = {"capture": {"model": retired_model}}
            page.add_init_script(f"""
                localStorage.setItem('whisperbuddy.preferences.v2', JSON.stringify({json.dumps(preferences)}));
                ({MOCK})({json.dumps(arguments, ensure_ascii=False)});
                fixture.setModelDownloaded('large-v3-turbo-q5_0', true);
            """)
            page.goto(url, wait_until="networkidle")
            library = page.get_by_role("navigation", name="Sesiones guardadas")
            library.get_by_role("button", name=re.compile(meeting["title"])).click()
            page.get_by_role("button", name="Ajustes", exact=True).click()
            settings = page.get_by_role("dialog", name="Ajustes")
            settings.get_by_role("tab", name="Transcripción", exact=True).click()
            expect(settings.get_by_label("Modelo de transcripción")).to_have_value(expected)
            settings.get_by_role("button", name="Cerrar").click()
            page.get_by_role("button", name="Iniciar captura").click()
            page.wait_for_function("fixture.calls.some(({name}) => name === 'wb_start_capture')")
            selected = page.evaluate("fixture.calls.find(({name}) => name === 'wb_start_capture').args.options.model")
            assert selected == expected, (retired_model, language, selected, expected)
        finally:
            page.close()
    check(results, "Saved meetings can start with the recommended engine when a retired model is stored", start)


def check_response_length_preferences(browser, manifest, url, results):
    start = perf_counter()
    page = browser.new_page(locale="es-ES", viewport={"width": 760, "height": 580})
    try:
        page.add_init_script(f"({MOCK})({json.dumps(manifest, ensure_ascii=False)})")
        page.goto(url, wait_until="networkidle")
        open_settings = page.get_by_role("button", name="Ajustes", exact=True)
        settings = page.get_by_role("dialog", name="Ajustes")
        length = settings.get_by_label("Longitud de las respuestas")
        preferences = "JSON.parse(localStorage.getItem('whisperbuddy.preferences.v2'))"
        open_settings.click()
        settings.get_by_role("tab", name="Asistencia", exact=True).click()
        expect(length.get_by_role("option")).to_have_text(["Breve", "Estándar", "Detallada"])
        expect(length).to_have_value("standard")
        assert settings.evaluate("dialog => dialog.scrollWidth <= dialog.clientWidth + 1")
        length.select_option("brief")
        page.wait_for_function(f"{preferences}.responseLength === 'brief'")
        page.reload(wait_until="networkidle")
        open_settings.click()
        settings.get_by_role("tab", name="Asistencia", exact=True).click()
        expect(length).to_have_value("brief")
        page.evaluate(f"localStorage.setItem('whisperbuddy.preferences.v2', JSON.stringify({{...{preferences}, responseLength: 'legacy'}}))")
        page.reload(wait_until="networkidle")
        open_settings.click()
        settings.get_by_role("tab", name="Asistencia", exact=True).click()
        expect(length).to_have_value("standard")
    finally:
        page.close()
    check(results, "Global response length defaults to standard, survives reload and tolerates invalid preferences", start)


def check_gemini_permission(browser, manifest, url, results):
    start = perf_counter()
    page = browser.new_page(locale="es-ES", viewport={"width": 1000, "height": 760})
    try:
        page.add_init_script(f"({MOCK})({json.dumps(manifest, ensure_ascii=False)})")
        page.goto(url, wait_until="networkidle")
        page.evaluate("fixture.setGeminiAccess('locked')")
        page.get_by_role("button", name="Nueva reunión").click()
        page.get_by_label("Nombre").fill("Autorización de prueba")
        page.get_by_role("button", name="Continuar").click()
        page.get_by_role("button", name="Crear reunión").click()
        expect(page.get_by_role("button", name="Iniciar captura")).to_be_visible()
        authorizations = "fixture.calls.filter(({name}) => name === 'wb_authorize_gemini').length"
        assert page.evaluate(authorizations) == 0
        page.get_by_role("button", name="Ajustes", exact=True).click()
        settings = page.get_by_role("dialog", name="Ajustes")
        settings.get_by_role("tab", name="Asistencia", exact=True).click()
        settings.get_by_role("combobox", name="Configurar proveedor", exact=True).select_option("gemini_flash")
        authorize = settings.get_by_role("button", name="Autorizar acceso")
        expect(authorize).to_be_visible()
        expect(settings.get_by_label("Clave de Gemini")).to_have_value("")
        assert page.evaluate(authorizations) == 0
        authorize.click()
        expect(authorize).not_to_be_visible()
        expect(settings.get_by_label("Clave de Gemini")).to_have_attribute("placeholder", "••••••••••••")
        expect(settings.get_by_label("Clave de Gemini")).to_have_value("")
        assert page.evaluate(authorizations) == 1
        settings.get_by_role("button", name="Cerrar").click()
        page.get_by_role("button", name="Ajustes", exact=True).click()
        settings.get_by_role("tab", name="Asistencia", exact=True).click()
        settings.get_by_role("combobox", name="Configurar proveedor", exact=True).select_option("gemini_flash")
        expect(settings.get_by_label("Clave de Gemini")).to_have_attribute("placeholder", "••••••••••••")
        expect(settings.get_by_label("Clave de Gemini")).to_have_value("")
        expect(authorize).not_to_be_visible()
        assert page.evaluate(authorizations) == 1
        settings.get_by_role("button", name="Cerrar").click()
        open_assistant = page.get_by_role("button", name="Abrir asistente")
        if open_assistant.is_visible():
            open_assistant.click()
        page.locator(".provider-select select").select_option("gemini_flash")
        page.get_by_role("button", name="Iniciar captura").click()
        page.get_by_role("button", name="Pausar", exact=True).click()
        page.get_by_role("button", name="Reuniones", exact=True).click()
        page.get_by_role("button", name="Nueva reunión").click()
        page.get_by_label("Nombre").fill("Segunda reunión de prueba")
        page.get_by_role("button", name="Continuar").click()
        page.get_by_label("Proveedor de respuestas").select_option("gemini_flash")
        page.get_by_role("button", name="Crear reunión").click()
        page.get_by_role("button", name="Iniciar captura").click()
        expect(page.get_by_role("button", name="Pausar", exact=True)).to_be_visible()
        assert page.evaluate("fixture.calls.filter(({name, args}) => name === 'wb_prepare_provider' && args.choice.provider === 'gemini_flash').length") == 2
        assert page.evaluate(authorizations) == 1
    finally:
        page.close()
    check(results, "Explicit Gemini access in Settings is reused across two meetings", start)


def check_default_and_library(browser, url, results):
    """Cover the handoff from an empty library to a second, separately authorized session."""
    start = perf_counter()
    page = browser.new_page(locale="es-ES", viewport={"width": 900, "height": 650})
    page.set_default_timeout(5000)
    try:
        page.add_init_script(f"({MOCK})({{turns:[],controls:[]}})")
        page.goto(url, wait_until="networkidle")
        button = lambda name: page.get_by_role("button", name=name, exact=True)
        expect(button("03:13")).to_have_attribute("aria-pressed", "true")
        expect(page.locator("#sample-excerpt time")).to_have_text("03:13")
        button("03:13").click()
        expect(page.locator(".first-meeting blockquote")).to_contain_text("30 días")
        button("23:00").press("Enter")
        expect(button("03:13")).to_have_attribute("aria-pressed", "false")
        expect(button("23:00")).to_have_attribute("aria-pressed", "true")
        expect(page.locator("#sample-excerpt time")).to_have_text("23:00")
        expect(page.locator(".first-meeting blockquote")).to_contain_text("90 días")
        assert not page.evaluate("fixture.calls.some(c => ['wb_ask', 'wb_create_meeting'].includes(c.name))")
        page.evaluate("fixture.setGeminiAccess('ready')")
        button("Nueva reunión").click()
        page.get_by_label("Nombre", exact=True).fill("Preferencia explícita")
        button("Continuar").click()
        page.locator("#session-provider").select_option("gemini_flash")
        page.get_by_text("Editar modelo", exact=True).click()
        page.get_by_label("Modelo de respuestas").fill("fixture-flash")
        button("Usar proveedor y modelo en nuevas reuniones").click()
        button("Crear reunión").click()
        current = page.locator(".provider-select select")
        expect(current).to_have_value("gemini_flash")
        current.select_option("ollama")
        expect(current).to_have_value("ollama")
        current.select_option("gemini_flash")
        expect(current).to_have_value("gemini_flash")
        saved = page.evaluate("fixture.calls.findLast(c => c.name === 'wb_set_meeting_options').args.options")
        assert saved["responseModel"] == "fixture-flash"
        assert not saved["audioConsent"]
        button("Reuniones").click()
        page.reload(wait_until="networkidle")
        button("Nueva reunión").click()
        page.get_by_label("Nombre", exact=True).fill("Segunda sesión")
        button("Continuar").click()
        expect(page.locator("#session-provider")).to_have_value("gemini_flash")
        expect(page.locator(".response-model-editor input")).to_have_value("fixture-flash")
        button("Crear e iniciar captura").click()
        page.wait_for_function("fixture.calls.some(c => c.name === 'wb_start_capture')")
        created = page.evaluate("fixture.calls.find(c => c.name === 'wb_create_meeting').args")
        assert not created.get("allowPreviousContextInGemini") and not created.get("geminiDocumentIds")
        assert not created["options"]["audioConsent"] and not created["options"]["retainAudio"]
        assert not page.evaluate("fixture.calls.some(c => c.name === 'wb_ask')")
    finally:
        page.close()
    check(results, "Offline citations, persistent Flash selection, isolated permissions and quick start", start)


def check_notes_model(browser, url, artifacts, results):
    """Who reads the notes of an interview: a preference for new ones, and a choice in each one."""
    start = perf_counter()
    page = browser.new_page(locale="es-ES", viewport={"width": 1180, "height": 800})
    page.set_default_timeout(5000)
    button = lambda name: page.get_by_role("button", name=name, exact=True)
    options = lambda name: page.evaluate("name => fixture.calls.findLast(call => call.name === name).args.options", name)
    prepared = lambda: page.evaluate("fixture.calls.filter(({name}) => name === 'wb_prepare_provider').length")
    saved = lambda model: page.wait_for_function(
        "model => JSON.parse(localStorage.getItem('whisperbuddy.preferences.v2')).notesModel === model", arg=model)
    hydrogen, lite = "gemini-4-hydrogen", "gemini-3.5-flash-lite"
    try:
        page.add_init_script(f"({MOCK})({json.dumps({'turns': [], 'controls': []})})")
        page.goto(url, wait_until="networkidle")
        settings = page.get_by_role("dialog", name="Ajustes")
        preference = settings.get_by_label("Modelo que lee las notas en nuevas entrevistas")

        def open_settings():
            button("Ajustes").click()
            settings.get_by_role("tab", name="Asistencia", exact=True).click()

        open_settings()
        expect(preference.get_by_role("option")).to_have_text(["Gemini 3.5 Flash-Lite · recomendado", "Gemini 4 Hydrogen"])
        expect(preference).to_have_value(lite)
        settings.get_by_label("Proveedor por defecto").select_option("gemini_flash")
        preference.select_option(hydrogen)
        saved(hydrogen)
        page.reload(wait_until="networkidle")
        open_settings()
        expect(preference).to_have_value(hydrogen)
        preference.scroll_into_view_if_needed()
        assert settings.evaluate("dialog => dialog.scrollWidth <= dialog.clientWidth + 1")
        if artifacts:
            page.screenshot(path=artifacts / "notes-model-settings.png")
        settings.get_by_role("button", name="Cerrar").click()

        # A new interview starts with the preference, and the model of the answers is another choice.
        button("Nueva reunión").click()
        setup = page.get_by_role("dialog", name="Preparar reunión")
        setup.get_by_role("radio", name="Entrevista").check()
        setup.get_by_label("Nombre", exact=True).fill("Entrevista Faro")
        button("Continuar").click()
        choice = setup.get_by_label("Modelo que lee las notas", exact=True)
        expect(choice).to_have_value(hydrogen)
        choice.scroll_into_view_if_needed()
        if artifacts:
            page.screenshot(path=artifacts / "notes-model-setup.png")
        button("Crear reunión").click()
        page.wait_for_function("fixture.calls.some(({name}) => name === 'wb_create_meeting')")
        assert options("wb_create_meeting")["notesModel"] == hydrogen

        # During the interview the change is saved and the notes are read with it.
        button("Iniciar captura").click()
        page.wait_for_function("fixture.calls.some(({name}) => name === 'wb_prepare_provider')")
        page.locator(".assistant-options > summary").click()
        page.get_by_role("checkbox", name="Auto-Answer").check()
        reader = page.get_by_role("combobox", name="Modelo que lee las notas", exact=True)
        expect(reader).to_have_value(hydrogen)
        before = prepared()
        page.evaluate("""() => {
            const invoke = window.__TAURI_INTERNALS__.invoke;
            window.__TAURI_INTERNALS__.invoke = async (name, args) => {
              if (name === 'wb_set_meeting_options' && !fixture.saveNow) await new Promise((resolve) => {fixture.saveNow = resolve;});
              return invoke(name, args);
            };
        }""")
        reader.select_option(lite)
        page.wait_for_function("Boolean(fixture.saveNow)")
        # Another option could be lost while this one is saved.
        ahead = page.get_by_role("checkbox", name="Leer las notas antes de empezar")
        expect(ahead).to_be_disabled()
        # A question that arrives while it is saved is answered.
        question = "¿Por qué quieres cambiar de hotel?"
        page.evaluate("text => {fixture.delay(text, true); fixture.speech({id:'auto-reader', text, isFinal:true});}", question)
        page.wait_for_function("fixture.calls.some(({name, args}) => name === 'wb_ask' && args.ask.automatic)")
        page.evaluate("fixture.saveNow()")
        readings = "fixture.calls.filter(({name}) => name === 'wb_read_private_notes').map(({args}) => args.again)"
        page.wait_for_function(f"{readings}.length === 1")
        expect(reader).to_have_value(lite)
        expect(ahead).to_be_enabled()
        assert options("wb_set_meeting_options")["notesModel"] == lite
        # Another change does not stop that answer.
        reader.select_option(hydrogen)
        page.wait_for_function(f"{readings}.length === 2")
        expect(reader).to_have_value(hydrogen)
        changed = options("wb_set_meeting_options")
        assert (changed["notesModel"], changed["responseModel"]) == (hydrogen, lite), changed
        assert page.evaluate(readings) == [False, False]
        assert prepared() == before and not page.evaluate("fixture.calls.some(({name}) => name === 'wb_cancel')")
        answering = page.locator(".suggestion").filter(has=page.get_by_role("heading", name=question, exact=True))
        expect(answering).to_have_count(1)
        expect(answering.get_by_role("alert")).to_have_count(0)
        box = page.locator(".assistant-options-body")
        assert box.evaluate("body => body.scrollWidth <= body.clientWidth + 1")
        if artifacts:
            page.screenshot(path=artifacts / "notes-model-options.png")
        page.set_viewport_size({"width": 700, "height": 560})
        assert box.evaluate("body => body.scrollWidth <= body.clientWidth + 1")
        expect(reader).to_be_in_viewport(ratio=1)
        if artifacts:
            page.screenshot(path=artifacts / "notes-model-options-narrow.png")
        page.set_viewport_size({"width": 1180, "height": 800})
        saved(hydrogen)

        # A preference that is not offered any more goes back to the recommended one.
        page.evaluate("""() => {
            const key = "whisperbuddy.preferences.v2";
            localStorage.setItem(key, JSON.stringify({...JSON.parse(localStorage.getItem(key)), notesModel: "gemini-old"}));
        }""")
        page.reload(wait_until="networkidle")
        open_settings()
        expect(preference).to_have_value(lite)
    finally:
        page.close()
    check(results, "The model that reads the notes is a preference and a choice of each interview", start)


def check_private_notes(browser, url, artifacts, results):
    """What stays private: read on opening, corrected by hand and saved for the next answers."""
    start = perf_counter()
    page = browser.new_page(locale="es-ES", viewport={"width": 1180, "height": 800})
    page.set_default_timeout(5000)
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    sentence = lambda text, yours=None: {"text": text, "gemini": [], "yours": yours}
    sheet = lambda number, *rows, speaker=None: {
        "place": number, "speaker": speaker, "reader": None, "pending": speaker is None, "sentences": [sentence(row) for row in rows]}
    salary = "Sueldo: pedir 30, el suelo es 27,5 y de ahí no bajo."
    again = "Repasar tarifas"
    notes = {"documents": [
        {"id": "cv", "name": "CV_Nerea.pdf", "kind": "pdf", "ahead": True, "pages": [
            sheet(1, "Segunda jefa de recepción desde 2023."), sheet(2, "Inglés C1, alemán B1.")], "lost": []},
        {"id": "notes", "name": "notas_miralar.pdf", "kind": "pdf", "ahead": True, "pages": [sheet(1,
            "Siete años en recepción, tres de segunda jefa.", "Si preguntan por Ramiro, cambiar de tema.", salary,
            "Overbooking de agosto: el canal lo dejé abierto yo.", "Preaviso de 15 días.", again, again,
            *(f"Dato {number} sobre el hotel y su equipo de recepción." for number in range(1, 31)))], "lost": []},
        {"id": "before", "name": "Ensayo con Rubén", "kind": "transcript", "ahead": False, "pages": [
            sheet(4000, "¿Expectativas salariales?", speaker="Rubén"), sheet(9000, "Pensaba decir treinta.", speaker="Tú")],
         "lost": [{"place": 9000, "sentence": "Por debajo de veintisiete no me muevo."}]},
    ], "tooLong": ["Manual del hotel.pdf"]}
    found = {"Si preguntan por Ramiro, cambiar de tema.": [[0, 41]], salary: [[18, 52]]}
    meeting = lambda id, title, profile, provider: {"id": id, "title": title, "profile": profile, "language": "es",
        "createdAt": "2026-11-13T12:00:00Z", "options": {"autoAnswer": False, "retainAudio": False, "audioConsent": False, "provider": provider}}
    meetings = [meeting("hotel", "Entrevista Miralar", "interview", "gemini_flash"), meeting("local", "Entrevista local", "interview", "ollama"),
                meeting("team", "Reunión de equipo", "meeting", "gemini_flash"), meeting("bank", "Entrevista Banco", "interview", "gemini_flash"),
                meeting("school", "Entrevista Escuela", "interview", "gemini_flash")]
    meetings[0]["options"]["notesModel"] = "gemini-4-hydrogen"
    button = lambda name, **options: page.get_by_role("button", name=name, **{"exact": True, **options})
    calls = lambda name: page.evaluate("name => fixture.calls.filter(call => call.name === name).map(call => call.args)", name)
    try:
        page.add_init_script(f"({MOCK})({json.dumps({'turns': [], 'controls': [], 'savedMeetings': meetings}, ensure_ascii=False)})")
        page.goto(url, wait_until="networkidle")
        page.evaluate("notes => fixture.setPrivateNotes('hotel', notes)", notes)
        library = page.get_by_role("navigation", name="Sesiones guardadas")
        entry = page.get_by_role("button", name=re.compile("^Lo que no se va a contar"))

        def open_sources(title):
            library.get_by_role("button", name=re.compile(title)).click()
            open_assistant = button("Abrir asistente")
            if open_assistant.is_visible():
                open_assistant.click()
            page.locator("details.documents summary").click()
            expect(button("PDF para la reunión")).to_be_visible()

        # Only an interview with Gemini Flash keeps something back, and only when somebody looks is it loaded.
        for title in ("Entrevista local", "Reunión de equipo"):
            open_sources(title)
            expect(entry).to_have_count(0)
            button("Reuniones").click()
        assert calls("wb_private_notes") == []
        open_sources("Entrevista Miralar")
        expect(entry).to_contain_text("Sin leer")
        assert calls("wb_read_private_notes") == [], "Looking at the sources must not send the notes"
        if artifacts:
            page.screenshot(path=artifacts / "private-notes-entry.png")

        entry.click()
        dialog = page.get_by_role("dialog", name="Lo que no se va a contar")
        state = dialog.locator(".private-state")
        text = dialog.locator(".private-text")
        documents = dialog.get_by_role("navigation", name="Documentos")
        # The accessible name of a part is its text.
        part = lambda name: text.get_by_role("button", name=name, exact=True)
        expect(state).to_contain_text("Gemini está leyendo las notas")
        assert calls("wb_read_private_notes") == [{"meetingId": "hotel", "again": False}]
        expect(documents).to_contain_text("Demasiado largo para revisarlo aquí: Manual del hotel.pdf")
        documents.get_by_role("button", name=re.compile("notas_miralar")).click()
        mistake = part("Overbooking de agosto: el canal lo dejé abierto yo.")
        # It can be marked while Gemini reads, and nothing moves when the reading ends.
        mistake.click()
        expect(mistake).to_have_attribute("aria-pressed", "true")
        expect(dialog.locator("footer")).to_contain_text("Esa frase ya no se cuenta.")
        assert calls("wb_choose_private")[-1]["decisions"] == [
            {"document": "notes", "place": 1, "sentence": "Overbooking de agosto: el canal lo dejé abierto yo.", "hidden": [[0, 51]]}]
        top = text.bounding_box()["y"]
        if artifacts:
            page.screenshot(path=artifacts / "private-notes-reading.png")
        page.evaluate("fixture.finishReading()")
        expect(state).to_contain_text("Gemini aún no ha podido leer todas las notas")
        assert text.bounding_box()["y"] == top
        if artifacts:
            page.screenshot(path=artifacts / "private-notes-waiting.png")
        button("Reintentar ahora").click()
        assert calls("wb_read_private_notes")[-1] == {"meetingId": "hotel", "again": True}
        page.evaluate("fixture.finishReading(undefined, 'Falta la clave de Gemini (simulado)')")
        expect(state).to_contain_text("Falta la clave de Gemini (simulado)")
        button("Reintentar ahora").click()
        # When the chosen model is busy another one reads, and the person can ask for the first one again.
        page.evaluate("found => fixture.finishReading(found, undefined, 'gemini-3.5-flash-lite')", found)
        expect(state).to_contain_text("Gemini 4 Hydrogen no está disponible ahora y lo que faltaba lo ha leído Gemini 3.5 Flash-Lite")
        assert text.bounding_box()["y"] == top
        if artifacts:
            page.screenshot(path=artifacts / "private-notes-reserve.png")
        button("Reintentar ahora").click()
        assert calls("wb_read_private_notes")[-1] == {"meetingId": "hotel", "again": True}
        # A long reading has parts, and the answers use each one as soon as it ends.
        ramiro = part("Si preguntan por Ramiro, cambiar de tema.")
        expect(ramiro).to_have_attribute("aria-pressed", "true")
        page.evaluate("fixture.readPart({})")
        expect(ramiro).to_have_attribute("aria-pressed", "false")
        expect(state).to_contain_text("Gemini está leyendo las notas")
        page.evaluate("found => fixture.finishReading(found)", found)
        expect(state).to_contain_text("Gemini ha marcado lo que parece solo para ti")
        assert text.bounding_box()["y"] == top
        expect(mistake).to_have_attribute("aria-pressed", "true")
        expect(ramiro).to_have_attribute("aria-pressed", "true")
        floor = part("el suelo es 27,5 y de ahí no bajo.")
        expect(floor).to_have_attribute("aria-pressed", "true")
        expect(part("Sueldo: pedir 30,")).to_have_attribute("aria-pressed", "false")
        expect(documents.get_by_role("button", name=re.compile("notas_miralar"))).to_contain_text("3 frases ocultas")
        expect(documents.get_by_role("button", name=re.compile("CV_Nerea"))).to_contain_text("Se puede contar entero")
        if artifacts:
            page.screenshot(path=artifacts / "private-notes.png")

        # The keyboard walks through the parts, keeps its place and can undo.
        mistake.press("ArrowUp")
        expect(floor).to_be_focused()
        floor.press("Enter")
        expect(part(salary)).to_be_focused()
        assert calls("wb_choose_private")[-1]["decisions"][0]["hidden"] == []
        undo = dialog.locator("[data-line]", has_text=salary).get_by_role("button", name="Cambiado por ti")
        page.keyboard.press("Tab")
        expect(undo).to_be_focused()
        undo.press("Enter")
        assert calls("wb_choose_private")[-1]["decisions"][0]["hidden"] is None
        expect(floor).to_have_attribute("aria-pressed", "true")
        expect(undo).to_have_count(0)

        # Part of a sentence, chosen with the mouse, is hidden in whole words. Selecting does not press.
        def select(first, start, last, end, last_copy=0):
            box = lambda name, offset, copy=0: part(name).nth(copy).evaluate("""(element, offset) => {
                const range = document.createRange();
                range.setStart(element.firstChild, offset);
                range.setEnd(element.firstChild, offset + 1);
                const {left, top, height} = range.getBoundingClientRect();
                return [left + 1, top + height / 2];
            }""", offset)
            part(first).first.evaluate("element => element.scrollIntoView({block:'center'})")
            page.mouse.move(*box(first, start))
            page.mouse.down()
            page.mouse.move(*box(last, end, last_copy), steps=6)
            page.mouse.up()

        notice = "Preaviso de 15 días."
        pick = button("No contar esto")
        before = len(calls("wb_choose_private"))
        select(notice, 12, notice, 13)
        expect(pick).to_be_visible()
        if artifacts:
            page.screenshot(path=artifacts / "private-notes-selection.png")
        # A click elsewhere only drops the selection.
        part("Dato 5 sobre el hotel y su equipo de recepción.").click()
        expect(pick).to_have_count(0)
        assert len(calls("wb_choose_private")) == before
        select(notice, 12, notice, 13)
        pick.click()
        expect(part("15")).to_have_attribute("aria-pressed", "true")
        expect(pick).to_have_count(0)
        assert calls("wb_choose_private")[-1]["decisions"] == [{"document": "notes", "place": 1, "sentence": notice, "hidden": [[12, 14]]}]
        select("Dato 1 sobre el hotel y su equipo de recepción.", 24, "Dato 2 sobre el hotel y su equipo de recepción.", 5)
        pick.click()
        assert [made["hidden"] for made in calls("wb_choose_private")[-1]["decisions"]] == [[[24, 47]], [[0, 4]]]

        # Two copies of a sentence share one decision, which joins what was selected in each.
        saved = len(calls("wb_choose_private"))
        select(again, 9, again, 3, last_copy=1)
        pick.click()
        assert len(calls("wb_choose_private")) == saved + 1
        assert calls("wb_choose_private")[-1]["decisions"] == [{"document": "notes", "place": 1, "sentence": again, "hidden": [[0, 15]]}]
        dialog.locator("[data-line]", has_text=again).first.get_by_role("button", name="Cambiado por ti").click()

        # What could not be saved goes back to how it was, and the reason stays in view.
        page.evaluate("fixture.failPrivateChoices(1)")
        first = part("Siete años en recepción, tres de segunda jefa.")
        second = part("Dato 7 sobre el hotel y su equipo de recepción.")
        said = dialog.locator("footer p")
        # The second one is saved, and does not hide that the first one was not.
        first.evaluate("(first, second) => { first.click(); second.click(); }", second.element_handle())
        expect(second).to_have_attribute("aria-pressed", "true")
        expect(first).to_have_attribute("aria-pressed", "false")
        expect(state).to_contain_text("No se ha podido guardar lo que has marcado. Disco lleno (simulado)")
        expect(said).to_have_text("Se guarda en este Mac y solo para esta entrevista.")
        if artifacts:
            page.screenshot(path=artifacts / "private-notes-unsaved.png")
        button("Reintentar ahora").click()
        expect(first).to_have_attribute("aria-pressed", "true")
        expect(state).to_contain_text("Gemini ha marcado lo que parece solo para ti")
        first.click()
        second.click()
        expect(second).to_have_attribute("aria-pressed", "false")

        button("Solo lo oculto").click()
        expect(text.locator(".private-line")).to_have_count(6)
        documents.get_by_role("button", name=re.compile("CV_Nerea")).click()
        expect(text).to_contain_text("En este documento no hay nada oculto.")
        button("Todo el texto").click()
        expect(text.get_by_role("heading", name="Página 2")).to_be_visible()
        documents.get_by_role("button", name=re.compile("Sesión anterior: Ensayo con Rubén")).click()
        expect(text).to_contain_text("Gemini solo recibe extractos")
        expect(text).to_contain_text("Rubén: ¿Expectativas salariales?")
        # What was hidden and changed afterwards is announced until the person looks at it.
        expect(text).to_contain_text("Ocultaste «Por debajo de veintisiete no me muevo.»")
        if artifacts:
            page.screenshot(path=artifacts / "private-notes-changed.png")
        button("Quitar aviso").click()
        expect(text).not_to_contain_text("Ocultaste «")
        assert calls("wb_choose_private")[-1]["decisions"] == [
            {"document": "before", "place": 9000, "sentence": "Por debajo de veintisiete no me muevo.", "hidden": None}]
        documents.get_by_role("button", name=re.compile("notas_miralar")).click()

        page.set_viewport_size({"width": 430, "height": 700})
        fits = dialog.evaluate("""dialog => dialog.scrollWidth <= dialog.clientWidth && [...dialog.querySelectorAll('.private-text, footer, header')]
            .every(area => area.scrollWidth <= area.clientWidth)""")
        assert fits, "The narrow layout must not scroll sideways"
        if artifacts:
            page.screenshot(path=artifacts / "private-notes-narrow.png")
        page.set_viewport_size({"width": 1180, "height": 800})
        page.keyboard.press("Escape")
        expect(dialog).to_have_count(0)
        expect(entry).to_contain_text("6 frases ocultas")
        # Opening it again loads what was saved without reading the notes again.
        readings = len(calls("wb_read_private_notes"))
        entry.click()
        expect(part("15")).to_have_attribute("aria-pressed", "true")
        assert len(calls("wb_read_private_notes")) == readings
        button("Listo").click()
        expect(dialog).to_have_count(0)

        # A reading that ends in one interview does not touch what another one is loading.
        page.evaluate("""() => {
            const notes = (read) => ({documents:[{id:"plan", name:"plan.pdf", kind:"pdf", ahead:true, lost:[], pages:[{place:1, speaker:null, reader:read ? "gemini-3.5-flash-lite" : null, pending:!read,
              sentences:[{text:"Sonreír.", gemini:read ? [[0, 8]] : [], yours:null}]}]}]});
            fixture.setPrivateNotes("bank", notes(false));
            fixture.setPrivateNotes("school", notes(true));
        }""")
        button("Reuniones").click()
        open_sources("Entrevista Banco")
        entry.click()
        expect(state).to_contain_text("Gemini está leyendo las notas")
        page.keyboard.press("Escape")
        button("Reuniones").click()
        page.evaluate("fixture.holdPrivateNotes()")
        open_sources("Entrevista Escuela")
        page.wait_for_function("fixture.calls.at(-1).name === 'wb_private_notes' && fixture.calls.at(-1).args.meetingId === 'school'")
        page.evaluate("fixture.finishReading()")
        page.evaluate("fixture.releasePrivateNotes()")
        expect(entry).to_contain_text("1 frase oculta")
        assert not errors, errors
    finally:
        page.close()
    check(results, "Private notes are read on opening, corrected by hand and saved for the interview", start)


def check_meeting_provider_policy(browser, manifest, url, results):
    start = perf_counter()
    page = browser.new_page(locale="es-ES", viewport={"width": 1280, "height": 900})
    try:
        page.add_init_script(f"""({MOCK})({json.dumps(manifest, ensure_ascii=False)});
            fixture.setModelDownloaded('large-v3-turbo-q5_0', true);
        """)
        page.goto(url, wait_until="networkidle")
        library = page.get_by_role("navigation", name="Sesiones guardadas")
        back = page.get_by_role("button", name="Reuniones", exact=True)
        provider_select = page.locator(".provider-select select")
        start_capture = page.get_by_role("button", name="Iniciar captura")
        assistant = page.get_by_role("region", name="Asistencia")

        def create(name, provider, engine, response_model):
            page.get_by_role("button", name="Nueva reunión").click()
            page.get_by_label("Nombre").fill(name)
            page.get_by_role("button", name="Continuar").click()
            page.get_by_label("Proveedor de respuestas").select_option(provider)
            page.get_by_label("Transcripción local").select_option(engine)
            page.get_by_text("Editar modelo", exact=True).click()
            page.get_by_label("Modelo de respuestas").fill(response_model)
            page.get_by_role("button", name="Crear reunión").click()
            expect(start_capture).to_be_visible()
            back.click()

        create("Prueba en local", "ollama", "whisper-turbo", "local-model:4b")
        create("Prueba en la nube", "gemini_flash", "parakeet-ultra", "fixture-flash")
        page.reload(wait_until="networkidle")
        page.evaluate("""() => {
            const invoke = window.__TAURI_INTERNALS__.invoke;
            window.__TAURI_INTERNALS__.invoke = (name, args) => {
              if (name === 'wb_prepare_provider' && args.choice.provider === 'ollama') {
                return new Promise((resolve, reject) => { fixture.rejectOldProvider = reject; });
              }
              if (name === 'wb_set_meeting_options' && args.options.audioConsent && fixture.failAudioConsent) {
                return Promise.reject(new Error('Almacenamiento de prueba ocupado'));
              }
              return invoke(name, args);
            };
        }""")
        library.get_by_role("button", name=re.compile("Prueba en local")).click()
        start_capture.click()
        expect(provider_select).to_have_value("ollama")
        page.wait_for_function("fixture.rejectOldProvider !== undefined")
        assert page.evaluate("fixture.calls.find(({name}) => name === 'wb_start_capture').args.options.model") == "whisper-turbo"
        composer = page.get_by_label("Pregunta para el asistente")
        composer.fill("Check meeting configuration")
        composer.press("Enter")
        page.wait_for_function("fixture.calls.some(({name}) => name === 'wb_ask')")
        first = page.evaluate("fixture.calls.find(({name}) => name === 'wb_ask').args.ask")
        assert (first["provider"], first["model"]) == ("ollama", "local-model:4b")

        provider_select.select_option("gemini_live")
        expect(provider_select).to_have_value("gemini_live")
        page.evaluate("fixture.rejectOldProvider(new Error('Resultado obsoleto de prueba'))")
        options = assistant.locator(".assistant-options")
        if not options.evaluate("element => element.open"):
            options.locator("summary").click()
        expect(assistant.get_by_text("Clave disponible", exact=True)).to_be_visible()
        expect(page.get_by_text("Resultado obsoleto de prueba", exact=False)).to_have_count(0)
        audio = assistant.get_by_label("Enviar hasta 12 s de audio reciente")
        page.evaluate("fixture.failAudioConsent = true")
        audio.click()
        expect(assistant.get_by_text("No se pudo guardar el permiso de audio.", exact=False)).to_be_visible()
        expect(audio).not_to_be_checked()
        composer.fill("¿Ahora enviaría el audio?")
        composer.press("Enter")
        expect(page.get_by_text("Para usar Gemini Live, autoriza el audio o cambia de proveedor.", exact=True)).to_be_visible()
        assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_ask').length") == 1
        assert page.evaluate("fixture.state.meetings.find(({title}) => title === 'Prueba en local').options.audioConsent") is False
        page.evaluate("fixture.failAudioConsent = false")
        options.get_by_role("button", name="Reintentar", exact=True).click()
        expect(audio).to_be_checked()
        expect(page.get_by_role("button", name="Pausar", exact=True)).to_be_visible()
        page.get_by_role("button", name="Pausar", exact=True).click()
        back.click()
        library.get_by_role("button", name=re.compile("Prueba en la nube")).click()
        start_capture.click()
        expect(provider_select).to_have_value("gemini_flash")
        composer.fill("How should we extend this?")
        composer.press("Enter")
        page.wait_for_function("fixture.calls.filter(({name}) => name === 'wb_ask').length === 2")
        second = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_ask').at(-1).args.ask")
        assert (second["provider"], second["model"], second["audioConsent"]) == ("gemini_flash", "fixture-flash", False)
    finally:
        page.close()
    check(results, "Per-meeting models, stale provider checks and failed audio consent during capture", start)


def check_local_gemini_storage(browser, manifest, url, results):
    start = perf_counter()
    page = browser.new_page(locale="es-ES", viewport={"width": 760, "height": 580})
    try:
        page.add_init_script(f"({MOCK})({json.dumps(manifest, ensure_ascii=False)})")
        page.goto(url, wait_until="networkidle")
        page.evaluate("fixture.setGeminiAccess('ready')")
        page.get_by_role("button", name="Ajustes", exact=True).click()
        settings = page.get_by_role("dialog", name="Ajustes")
        settings.get_by_role("tab", name="Asistencia", exact=True).click()
        settings.get_by_role("combobox", name="Configurar proveedor", exact=True).select_option("gemini_flash")
        field = settings.get_by_label("Clave de Gemini", exact=True)
        actions = settings.get_by_role("region", name="Asistencia")
        expect(field).to_have_attribute("placeholder", "••••••••••••")
        expect(field).to_have_value("")
        expect(actions.get_by_role("button", name="Guardar", exact=True)).to_be_disabled()
        expect(settings.get_by_text("Guardada en el Llavero · Lista para usar", exact=True)).not_to_be_attached()
        expect(settings.get_by_text("Sin token guardado", exact=True)).not_to_be_attached()
        assert page.evaluate("fixture.calls.every(({name}) => !['wb_set_secret','wb_configure_local_gemini'].includes(name))")

        setup = settings.get_by_role("button", name="Activar almacenamiento local cifrado")
        setup.click()
        passphrase = settings.get_by_label("Contraseña local", exact=True)
        confirmation = settings.get_by_label("Confirmar contraseña", exact=True)
        expect(passphrase).to_be_focused()
        fake_passphrase = "whisperbuddy synthetic passphrase"
        passphrase.fill(fake_passphrase)
        confirmation.fill("a different synthetic passphrase")
        expect(settings.get_by_role("button", name="Activar", exact=True)).to_be_disabled()
        settings.get_by_label("Copiar clave del Llavero").check()
        settings.get_by_role("button", name="Activar", exact=True).click()
        expect(settings.get_by_text("Las contraseñas no coinciden.", exact=True)).to_be_visible()
        assert page.evaluate("fixture.calls.every(({name}) => name !== 'wb_configure_local_gemini')")
        confirmation.fill(fake_passphrase)
        settings.get_by_label("Copiar clave del Llavero").check()
        settings.get_by_role("button", name="Activar", exact=True).click()
        lock = settings.get_by_role("button", name="Bloquear clave")
        expect(lock).to_be_visible()
        assert page.evaluate("fixture.calls.find(({name}) => name === 'wb_configure_local_gemini').args") == {
            "passphrase": fake_passphrase, "importExisting": True,
        }
        expect(field).to_have_value("")
        expect(field).to_have_attribute("placeholder", "••••••••••••")
        lock.click()
        unlock = settings.get_by_role("button", name="Desbloquear clave")
        expect(unlock).to_be_visible()
        expect(field).not_to_be_attached()
        expect(settings.get_by_role("button", name="Autorizar acceso")).not_to_be_attached()
        passphrase.fill("wrong test passphrase")
        unlock.click()
        expect(settings.get_by_role("alert", name="")).to_have_text("Contraseña local incorrecta.")
        expect(passphrase).to_have_value("")
        passphrase.fill(fake_passphrase)
        unlock.click()
        expect(lock).to_be_visible()
        expect(field).to_have_value("")
        actions.get_by_role("button", name="Quitar", exact=True).click()
        expect(field).not_to_have_attribute("placeholder", "••••••••••••")
        field.fill("synthetic-key-for-this-test")
        actions.get_by_role("button", name="Guardar", exact=True).click()
        expect(field).to_have_value("")
        expect(field).to_have_attribute("placeholder", "••••••••••••")
        assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_set_secret').map(({args}) => args.value)") == [
            "", "synthetic-key-for-this-test",
        ]

        # Start a separate simulated install without a legacy key to import.
        page.reload(wait_until="networkidle")
        page.get_by_role("button", name="Ajustes", exact=True).click()
        settings.get_by_role("tab", name="Asistencia", exact=True).click()
        settings.get_by_role("combobox", name="Configurar proveedor", exact=True).select_option("gemini_flash")
        setup.click()
        expect(field).to_be_focused()
        expect(settings.get_by_label("Copiar clave del Llavero")).not_to_be_attached()
        expect(actions.get_by_role("button", name="Guardar", exact=True)).not_to_be_attached()
        field.fill("synthetic-new-key")
        passphrase.fill(fake_passphrase)
        confirmation.fill(fake_passphrase)
        settings.get_by_role("button", name="Activar", exact=True).click()
        expect(lock).to_be_visible()
        expect(field).to_have_value("")
        assert page.evaluate("fixture.calls.find(({name}) => name === 'wb_configure_local_gemini').args") == {
            "passphrase": fake_passphrase, "importExisting": False, "value": "synthetic-new-key",
        }
        assert page.evaluate("fixture.calls.every(({name}) => !['wb_set_secret', 'wb_authorize_gemini'].includes(name))")
    finally:
        page.close()
    check(results, "Gemini mask uses an empty input and optional local encryption supports import, lock and unlock", start)


def check_calendar_permissions(browser, manifest, url, results):
    page = browser.new_page(locale="es-ES", viewport={"width": 760, "height": 580})
    try:
        page.set_default_timeout(8000)
        page.add_init_script(f"({MOCK})({json.dumps(manifest, ensure_ascii=False)})")
        page.goto(url, wait_until="networkidle")
        calendar = page.get_by_role("dialog", name="Calendario de macOS")
        choose = page.get_by_role("button", name="Elegir del calendario")
        upcoming = calendar.get_by_role("button", name=re.compile(r"Project Aster · requisitos"))
        settings = calendar.get_by_role("button", name="Abrir Ajustes de Calendarios")
        recheck = calendar.get_by_role("button", name="Volver a comprobar")
        alert = calendar.get_by_role("alert")
        permission_message = "Permite que WhisperBuddy lea tus eventos en Ajustes del Sistema."
        no_events_message = "No hay eventos en los próximos siete días."
        calendar_requests = "fixture.calls.filter(({name}) => name === 'wb_calendar_events')"
        settings_requests = "fixture.calls.filter(({name}) => name === 'wb_open_calendar_settings')"
        return_to_app = """() => {
          window.dispatchEvent(new Event("focus"));
          document.dispatchEvent(new Event("visibilitychange"));
          return new Promise(requestAnimationFrame);
        }"""

        def open_calendar(mode, from_setup=False):
            page.evaluate("(mode) => fixture.setCalendar(mode)", mode)
            expected = page.evaluate(f"{calendar_requests}.length") + 1
            if from_setup:
                page.get_by_role("dialog", name="Preparar reunión").get_by_role("button", name="Elegir del calendario").click()
            else:
                choose.click()
            expect(calendar).to_be_visible()
            page.wait_for_function(f"{calendar_requests}.length === {expected}")
            assert page.evaluate(f"{calendar_requests}.at(-1).args.requestAccess") is True
            return expected

        def close_calendar():
            calendar.get_by_role("button", name="Cerrar").click()
            expect(calendar).not_to_be_visible()

        start = perf_counter()
        count = open_calendar("prompt")
        page.evaluate(return_to_app)
        assert page.evaluate(f"{calendar_requests}.length") == count
        page.evaluate("fixture.completeCalendarPermission('events')")
        expect(upcoming).to_be_visible()
        expect(alert).not_to_be_visible()
        close_calendar()
        check(results, "Calendar asks once on opening, then shows events after native approval", start)

        start = perf_counter()
        count = open_calendar("denied")
        expect(alert).to_have_text(permission_message)
        expect(recheck).to_be_visible()
        settings.click()
        page.wait_for_function(f"{settings_requests}.length === 1")
        page.evaluate("fixture.setCalendar('empty')")
        page.evaluate(return_to_app)
        expect(calendar.get_by_role("status")).to_have_text(no_events_message)
        expect(alert).not_to_be_visible()
        assert page.evaluate(f"{calendar_requests}.length") == count + 1
        assert page.evaluate(f"{calendar_requests}.at(-1).args.requestAccess") is False
        page.evaluate(return_to_app)
        assert page.evaluate(f"{calendar_requests}.length") == count + 1
        close_calendar()
        check(results, "Calendar denial opens Settings and checks exactly once on returning", start)

        start = perf_counter()
        count = open_calendar("writeOnly")
        expect(alert).to_have_text(permission_message)
        expect(settings).to_be_visible()
        page.evaluate("fixture.setCalendar('events')")
        recheck.click()
        expect(upcoming).to_be_visible()
        assert page.evaluate(f"{calendar_requests}.length") == count + 1
        assert page.evaluate(f"{calendar_requests}.at(-1).args.requestAccess") is False
        close_calendar()
        open_calendar("restricted")
        expect(alert).to_have_text("El acceso al calendario está restringido en este Mac.")
        expect(settings).not_to_be_visible()
        close_calendar()
        check(results, "Calendar distinguishes write-only and restricted access", start)

        start = perf_counter()
        count = open_calendar("notDetermined")
        page.evaluate("fixture.setCalendar('events')")
        calendar.get_by_role("button", name="Permitir acceso al calendario").click()
        expect(upcoming).to_be_visible()
        assert page.evaluate(f"{calendar_requests}.length") == count + 1
        assert page.evaluate(f"{calendar_requests}.at(-1).args.requestAccess") is True
        close_calendar()
        count = open_calendar("error")
        expect(alert).to_have_text("No se pudo consultar el calendario.")
        expect(settings).not_to_be_visible()
        page.evaluate("fixture.setCalendar('events')")
        calendar.get_by_role("button", name="Reintentar").click()
        expect(upcoming).to_be_visible()
        assert page.evaluate(f"{calendar_requests}.length") == count + 1
        assert page.evaluate(f"{calendar_requests}.at(-1).args.requestAccess") is True
        close_calendar()
        check(results, "Calendar offers a request button or a retry in recoverable states", start)

        start = perf_counter()
        page.get_by_role("button", name="Nueva reunión", exact=True).click()
        manual_title = "Nombre elegido durante la preparación"
        manual_context = "Contexto introducido antes de abrir el calendario"
        page.get_by_label("Nombre").fill(manual_title)
        page.get_by_label("Contexto o preparación").fill(manual_context)
        open_calendar("empty", from_setup=True)
        expect(calendar.get_by_role("status")).to_have_text(no_events_message)
        close_calendar()
        expect(page.get_by_label("Nombre")).to_have_value(manual_title)
        expect(page.get_by_label("Contexto o preparación")).to_have_value(manual_context)
        open_calendar("events", from_setup=True)
        upcoming.click()
        expect(calendar).not_to_be_visible()
        expect(page.get_by_label("Nombre")).to_have_value(manual_title)
        expect(page.get_by_label("Contexto o preparación")).to_have_value(manual_context)
        expect(page.get_by_text("Calendario ficticio", exact=False)).to_be_visible()
        check(results, "Calendar opens from setup and preserves the manual title and context", start)
    finally:
        page.close()



def check_mixed_scale_window(browser, url, results):
    meeting = {"id": "geometry-fixture", "title": "Pantallas de prueba", "profile": "meeting",
               "language": "auto", "createdAt": "2026-11-27T14:00:00Z",
               "options": {"captureModel": "parakeet-ultra", "provider": "ollama"}}
    manifest = {"turns": [], "controls": [], "savedMeetings": [meeting]}
    full_size = {"width": 1280, "height": 900}
    for initial_scale, target_scale in ((1, 2), (2, 1)):
        start = perf_counter()
        page = browser.new_page(locale="es-ES", viewport=full_size)
        try:
            page.set_default_timeout(5000)
            page.add_init_script(f"({MOCK})({json.dumps(manifest)})")
            page.goto(url, wait_until="networkidle")
            initial_origin = {"x": -1728 if initial_scale == 2 else 0, "y": 30}
            initial_position = {"x": initial_origin["x"] + 84, "y": 52}
            page.evaluate("display => fixture.moveToDisplay(display)", {
                "scale": initial_scale, "origin": initial_origin,
                "area": {"width": 1728, "height": 1000}, "position": initial_position,
            })
            page.get_by_role("button", name=meeting["title"]).click()
            page.get_by_role("button", name="Iniciar captura").click()
            compact = page.get_by_role("button", name="Modo compacto")
            compact.click()
            page.wait_for_function("fixture.size().width === 690")
            target_origin = {"x": -620 if target_scale == 2 else 0, "y": 40}
            page.evaluate("display => fixture.moveToDisplay(display)", {
                "scale": target_scale, "origin": target_origin, "area": {"width": 620, "height": 490},
                "position": {"x": target_origin["x"] + 300, "y": 300},
            })
            page.locator(".live-toolbar").get_by_role("button", name="Asistencia").click()
            page.wait_for_function("fixture.size().width === 620")
            page.wait_for_function("(x) => fixture.position().x === x", arg=target_origin["x"])
            assert page.evaluate("fixture.position().y + fixture.size().height") <= 530
            previous_y = page.evaluate("fixture.position().y")
            page.get_by_role("button", name="Mover la ventana").press("ArrowUp")
            page.wait_for_function("(y) => fixture.position().y === y - 24", arg=previous_y)
            moves = "fixture.calls.filter(({name}) => name === 'plugin:window|set_position').length"
            previous_moves = page.evaluate(moves)
            compact.click()
            page.wait_for_function("""fixture.calls.filter(({name}) =>
                name === 'plugin:window|set_decorations').at(-1)?.args.value === true""")
            page.wait_for_function(f"(count) => {moves} > count", arg=previous_moves)
            assert page.evaluate("fixture.size()") == full_size
            assert page.evaluate("fixture.position()") == initial_position
            check(results, f"Normal window restores its size and location after moving {initial_scale}× to {target_scale}×", start)
        finally:
            page.close()


def check_delivery_geometry(browser, url, results):
    start = perf_counter()
    meeting_id = "delivery-fixture"
    title = "Entregables de prueba"
    manifest = {"turns": [], "controls": [], "savedMeetings": [
        {"id": meeting_id, "title": title, "profile": "meeting", "language": "es",
         "createdAt": "2026-11-27T14:00:00Z", "endedAt": "2026-11-27T14:55:00Z"},
    ]}
    for width, height in ((1280, 900), (400, 410)):
        page = browser.new_page(locale="es-ES", viewport={"width": width, "height": height})
        try:
            page.add_init_script(f"({MOCK})({json.dumps(manifest, ensure_ascii=False)})")
            page.goto(url, wait_until="networkidle")
            page.evaluate("""(meetingId) => {
              fixture.state.segments[meetingId] = Array.from({length: 50}, (_, i) => {
                const text = "Intervención de prueba " + (i + 1) + ". "
                  + "El equipo revisa el resultado y acuerda seguir con el siguiente punto.";
                return {id: "test-" + i, text, originalText:text, channel:"system",
                  startMs:i*1000, endMs:i*1000+700, status:"unreviewed", reviewed:false};
              });
            }""", meeting_id)
            library_title = page.get_by_role("heading", name="Reuniones", exact=True)
            back = page.get_by_role("button", name="Reuniones", exact=True)
            settings = page.get_by_role("button", name="Ajustes", exact=True)
            expect(library_title).to_be_visible()
            expect(back).not_to_be_visible()
            assert page.locator(".main-area").bounding_box()["width"] == width
            create = page.get_by_role("button", name="Nueva reunión", exact=True).bounding_box()
            settings_box = settings.bounding_box()
            assert settings_box["x"] >= create["x"] + create["width"]
            assert settings_box["y"] == create["y"]

            session = page.get_by_role("navigation", name="Sesiones guardadas").get_by_role("button", name=title)
            session.click()
            expect(back).to_be_visible()
            expect(settings).to_be_visible()
            opener = page.get_by_role("button", name="Revisar y entregar", exact=True)
            opener.click()
            page.get_by_role("button", name="Preparar entrega", exact=True).click()
            dialog = page.get_by_role("dialog", name="Entregables de la reunión")
            toolbar = dialog.locator(".delivery-toolbar")
            footer = dialog.locator("footer")
            preview = dialog.locator(".export-rendered, .export-preview")
            markdown = dialog.get_by_role("button", name="Ver Markdown", exact=True)

            dialog.get_by_role("tab", name="Transcripción", exact=True).click()
            expect(preview).to_be_visible()
            page.evaluate("document.fonts.ready.then(() => null)")
            geometry = [region.bounding_box() for region in (dialog, toolbar, footer, preview)]
            box, _, actions, _ = geometry
            assert box["height"] <= height - 24 and box["y"] >= 0
            assert box["width"] <= width and actions["y"] + actions["height"] <= height

            assert preview.evaluate("(pane) => { pane.scrollTop = pane.scrollHeight; return pane.scrollTop; }") > 0
            assert dialog.evaluate("(panel) => panel.scrollTop") == 0
            assert [region.bounding_box() for region in (dialog, toolbar, footer, preview)] == geometry
            for label in ("Acta", "Tickets", "Brief", "Transcripción"):
                tab = dialog.get_by_role("tab", name=label, exact=True)
                tab.focus()
                tab.press("Space")
                expect(tab).to_be_focused()
                assert preview.evaluate("(pane) => pane.scrollTop") == 0
                assert [region.bounding_box() for region in (dialog, toolbar, footer, preview)] == geometry
                markdown.click()
                expect(dialog.locator(".export-preview")).to_be_visible()
                assert [region.bounding_box() for region in (dialog, toolbar, footer, preview)] == geometry
                markdown.click()
            dialog.get_by_role("button", name="Cerrar", exact=True).click()
            expect(opener).to_be_focused()
            back.click()
            expect(library_title).to_be_focused()
            expect(back).not_to_be_visible()
        finally:
            page.close()
    check(results, "Deliverable previews keep the dialog, tabs and actions stable across viewports", start)

def run(page, manifest, url, artifact_dir, results):
    errors = []
    page.set_default_timeout(8000)
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.add_init_script(f"({MOCK})({json.dumps(manifest, ensure_ascii=False)})")
    page.goto(url, wait_until="networkidle")
    page.get_by_role("heading", name="Reuniones", exact=True).wait_for()
    button = page.get_by_role
    tracks = button("group", name="Pistas de audio")

    def set_auto_answer(enabled):
        options = page.locator(".assistant-options")
        summary = options.locator(":scope > summary")
        if options.get_attribute("open") is None:
            summary.click()
        page.get_by_label("Auto-Answer", exact=True).set_checked(enabled)
        summary.click()

    def expect_model_recommendation(selector, recommended):
        labels = ["Parakeet Ultra", "Whisper Turbo"]
        expect(selector.get_by_role("option")).to_have_text([
            f"{label} · Recomendado" if label == recommended else label for label in labels
        ])

    def expect_live_tracks(remote=True):
        expect(tracks.get_by_role("img", name="Micrófono conectado")).to_be_visible()
        remote_led = tracks.get_by_role("img", name="Audio remoto conectado")
        expect(tracks.get_by_text("Activo", exact=True)).not_to_be_visible()
        if remote:
            expect(remote_led).to_be_visible()
            expect(tracks.get_by_text("Sin señal", exact=True)).not_to_be_visible()
        else:
            expect(remote_led).not_to_be_visible()
            expect(tracks.get_by_text("Sin señal", exact=True)).to_be_visible()

    def capture(name):
        if artifact_dir:
            artifact_dir.mkdir(parents=True, exist_ok=True)
            page.screenshot(path=artifact_dir / name, full_page=True)

    def overlay_viewport():
        # Mirror every native resize, including the shrink after closing View.
        # Otherwise scrollHeight can never be smaller than the stale viewport.
        deadline = perf_counter() + 5
        while True:
            size = page.evaluate("fixture.size()")
            page.set_viewport_size(size)
            remaining = deadline - perf_counter()
            assert remaining > 0, f"Floating window did not settle at {size}"
            page.wait_for_function("""() => {
                const root = document.documentElement;
                const size = fixture.size();
                return innerWidth !== size.width || innerHeight !== size.height ||
                    (root.scrollWidth <= size.width + 1 && root.scrollHeight <= size.height + 1);
            }""", timeout=remaining * 1000)
            if page.evaluate("fixture.size()") == size:
                break
        dimensions = page.evaluate("""() => ({width: document.documentElement.scrollWidth,
            height: document.documentElement.scrollHeight})""")
        assert dimensions["width"] <= size["width"] + 1 and dimensions["height"] <= size["height"] + 1, (size, dimensions)
        return size

    def overlay_capture(name):
        if not artifact_dir:
            return
        desktop = page.add_style_tag(content="""
          :root:has(.workspace.compact-mode)::before {
            content: "";
            position: fixed;
            inset: 0;
            z-index: -1;
            background: linear-gradient(148deg, #ede7df 0 24%, #d2c9bc 24% 62%, #f5efe5 62% 100%);
          }
        """)
        try:
            capture(name)
        finally:
            desktop.evaluate("(element) => element.remove()")

    capture("whisperbuddy-ui-home-simulated.png")
    start = perf_counter()
    button("button", name="Elegir del calendario").click()
    calendar = button("dialog", name="Calendario de macOS")
    calendar.get_by_role("button", name=re.compile(r"Project Aster · requisitos")).click()
    expect(page.get_by_label("Nombre")).to_have_value("Project Aster · requisitos")
    expect(button("radio", name=re.compile("Reunión"))).to_be_checked()
    page.get_by_label("Contexto o preparación").fill("Revisar requisitos, acuerdos y asuntos pendientes.")
    button("button", name="Añadir PDF").click()
    expect(page.get_by_text("requirements.pdf", exact=True)).to_be_visible()
    capture("whisperbuddy-ui-setup-info-simulated.png")
    page.set_viewport_size({"width": 760, "height": 580})
    assert page.locator(".session-setup-steps").evaluate("el => el.scrollWidth <= el.clientWidth + 1")
    capture("whisperbuddy-setup-minimum.png")
    page.set_viewport_size({"width": 600, "height": 600})
    expect(button("button", name="Continuar")).to_be_visible()
    assert page.locator(".setup-modal").evaluate("(el) => el.scrollWidth <= el.clientWidth + 1"), "Setup overflows at 600px"
    page.set_viewport_size({"width": 1280, "height": 900})
    button("button", name="Continuar").click()
    expect(button("heading", name="Configurar la sesión")).to_be_visible()
    language_choice = page.get_by_label("Idioma de transcripción")
    capture_model = page.get_by_label("Transcripción local")
    expect(language_choice.get_by_role("option")).to_have_text(["Español e inglés", "Solo español", "Solo inglés"])
    expect(language_choice).to_have_value("auto")
    expect(capture_model).to_have_value("parakeet-ultra")
    expect_model_recommendation(capture_model, "Parakeet Ultra")
    capture_model.select_option("whisper-turbo")
    for language, recommended in (("es", "Whisper Turbo"), ("en", "Whisper Turbo"), ("auto", "Parakeet Ultra")):
        language_choice.select_option(language)
        expect_model_recommendation(capture_model, recommended)
        expect(capture_model).to_have_value("whisper-turbo")
    capture_model.select_option("parakeet-ultra")
    provider_choice = page.get_by_label("Proveedor de respuestas")
    expect(provider_choice).to_have_value("ollama")
    provider_choice.select_option("gemini_flash")
    setup = page.get_by_role("dialog")
    expect(setup.get_by_text("Envía la pregunta y los extractos autorizados.", exact=True)).not_to_be_attached()
    expect(setup.get_by_text("Sugiere respuestas a preguntas del audio remoto.", exact=True)).not_to_be_attached()
    expect(setup.get_by_role("switch", name="Auto-Answer")).to_be_enabled()
    model_choice = page.get_by_label("Modelo de respuestas")
    expect(page.locator(".response-model-current")).to_contain_text("gemini-3.5-flash-lite")
    page.get_by_text("Editar modelo", exact=True).click()
    expect(model_choice).to_have_attribute("placeholder", "gemini-3.5-flash-lite")
    expect(model_choice).to_have_attribute("list", re.compile(r".+"))
    expect(page.locator('datalist option[value="gemini-3.8-flash"]')).to_have_count(1)
    expect(button("switch", name="Autorizar audio para Gemini Live")).not_to_be_visible()
    page.get_by_text("Editar modelo", exact=True).click()
    capture("whisperbuddy-ui-gemini-flash-simulated.png")
    provider_choice.select_option("gemini_live")
    expect(model_choice).to_have_attribute("placeholder", "gemini-3.8-live")
    expect(button("switch", name="Autorizar audio para Gemini Live")).to_be_visible()
    expect(button("switch", name="Autorizar audio para Gemini Live")).not_to_be_checked()
    provider_choice.select_option("ollama")
    capture("whisperbuddy-ui-setup-settings-simulated.png")
    button("button", name="Crear reunión").click()
    expect(button("heading", name="Project Aster · requisitos")).to_be_visible()
    created = page.evaluate("fixture.calls.find(({name}) => name === 'wb_create_meeting').args")
    assert json.loads(created["calendarEvent"])["id"] == "calendar-1"
    assert created["language"] == "auto"
    # The preparation choices are stored with the meeting, and reopening restores them.
    assert created["options"] == {
        "autoAnswer": False, "retainAudio": False, "audioConsent": False,
        "captureModel": "parakeet-ultra", "provider": "ollama", "readAhead": False,
    }
    check(results, "Calendar selection and meeting creation", start)

    start = perf_counter()
    page.evaluate("fixture.setGlobalShortcut(true)")
    page.evaluate("fixture.setScreenshotShortcut(true)")
    button("button", name="Iniciar captura").click()
    expect_live_tracks()
    assert page.evaluate("fixture.calls.find(({name}) => name === 'wb_start_capture').args.options.model") == "parakeet-ultra"
    # Starting the capture checks the assistant, so the first question does not find it down.
    assert page.evaluate("fixture.calls.find(({name}) => name === 'wb_prepare_provider').args.choice.provider") == "ollama"
    expect(button("button", name="Reuniones", exact=True)).not_to_be_visible()
    expect(button("timer", name="Tiempo transcurrido")).to_be_visible()
    live = page.locator(".live-shell")
    answer_latest = live.get_by_role("button", name="Responder", exact=True)
    answer_keycap = answer_latest.locator("kbd")
    expect(answer_keycap).to_be_visible()
    expect(answer_keycap).to_have_text("⌘↩")
    expect(answer_latest).to_have_attribute("aria-keyshortcuts", "Meta+Enter")
    answer_latest.click()
    expect(page.get_by_role("status").filter(has_text="Aún no hay intervenciones.")).to_be_visible()
    assert page.evaluate("fixture.calls.every(({name}) => name !== 'wb_ask')")
    button("button", name="Descartar aviso").click()
    page.evaluate("fixture.emit({tag:'intro',text:'Good morning, Lu',isFinal:false})")
    expect(page.locator("#segment-turn-01")).to_contain_text("Provisional")
    page.evaluate("fixture.play({from:0,to:1479})")
    expect(page.locator("#segment-turn-01")).to_contain_text("Good morning, Lucía")
    expect(page.locator("#segment-turn-01")).not_to_contain_text("Provisional")
    expect(page.locator("#segment-turn-02")).to_contain_text("ES")
    expect(page.locator("#segment-turn-01")).to_contain_text("EN")
    check(results, "Independent channels and provisional/final bilingual captions", start)

    start = perf_counter()
    before_change = page.evaluate("fixture.captureOptions()")
    meeting_id = page.evaluate("fixture.calls.find(({name}) => name === 'wb_start_capture').args.meetingId")
    started_clock = "(id) => fixture.state.meetings.find((meeting) => meeting.id === id).captureStartedMs"
    capture_started_ms = page.evaluate(started_clock, meeting_id)
    saved_system = "JSON.parse(localStorage.getItem('whisperbuddy.preferences.v2')).capture.systemDevice"
    live.get_by_role("button", name="Ajustes", exact=True).click()
    settings = button("dialog", name="Ajustes")
    settings.get_by_role("tab", name="Transcripción", exact=True).click()
    expect_model_recommendation(settings.get_by_label("Modelo de transcripción"), "Parakeet Ultra")
    settings.get_by_role("tab", name="Audio", exact=True).click()
    apply_sources = settings.get_by_role("button", name="Aplicar cambios de audio")
    expect(apply_sources).not_to_be_attached()
    settings.get_by_label("Micrófono").select_option("Virtual Desktop Mic")
    settings.get_by_label("Fuente remota").select_option("input")
    settings.get_by_label("Dispositivo remoto").select_option("Other Loopback")
    expect(settings.get_by_text("Cambios de audio sin aplicar", exact=True)).to_be_visible()
    overview = settings.get_by_role("tab", name="Esta reunión")
    overview.click()
    session = settings.get_by_role("tabpanel", name="Esta reunión")
    expect(session.get_by_text("MacBook Pro Speakers")).to_be_visible()
    expect(session.get_by_text("Other Loopback")).not_to_be_attached()
    settings.get_by_role("button", name="Cerrar").click()
    live.get_by_role("button", name="Ajustes", exact=True).click()
    expect(settings.get_by_text("Cambios de audio sin aplicar", exact=True)).to_be_visible()
    expect(settings.get_by_label("Dispositivo remoto")).to_have_value("Other Loopback")
    assert page.evaluate("fixture.calls.every(({name}) => name !== 'wb_change_capture_sources')")
    page.evaluate("fixture.failSourceChange(true)")
    apply_sources.click()
    expect(settings.get_by_role("alert")).to_contain_text("No se pudo conectar la fuente simulada")
    assert page.evaluate("fixture.captureOptions()") == before_change
    assert page.evaluate(saved_system) == before_change["systemDevice"]
    expect(settings.get_by_label("Dispositivo remoto")).to_have_value("Other Loopback")
    page.evaluate("fixture.failSourceChange(false)")
    apply_sources.click()
    page.wait_for_function("fixture.captureOptions().systemDevice === 'Other Loopback'")
    page.wait_for_function(f"{saved_system} === 'Other Loopback'")
    expect(settings.get_by_role("alert")).not_to_be_visible()
    changed = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_change_capture_sources').at(-1).args")
    assert changed["meetingId"] == meeting_id
    expected_options = {
        **before_change,
        "micDevice": "Virtual Desktop Mic",
        "systemIsInput": True,
        "systemDevice": "Other Loopback",
    }
    assert changed["options"] == expected_options, (changed["options"], expected_options)
    if settings.is_visible():
        overview.click()
        expect(session.get_by_text("Other Loopback")).to_be_visible()
        expect(session.get_by_text("Virtual Desktop Mic")).to_be_visible()
        settings.get_by_role("button", name="Cerrar").click()
    assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_start_capture').length") == 1
    assert page.evaluate("fixture.calls.every(({name}) => name !== 'wb_pause_capture' && name !== 'wb_end_capture')")
    assert page.evaluate(started_clock, meeting_id) == capture_started_ms
    expect(button("timer", name="Tiempo transcurrido")).to_be_visible()
    expect_live_tracks()
    expect(page.locator("#segment-turn-01")).to_contain_text("Good morning, Lucía")
    check(results, "Audio source changes retry safely and preserve the active meeting without pausing", start)

    start = perf_counter()
    expect(page.get_by_label("Auto-Answer", exact=True)).not_to_be_checked()
    old_mic = page.locator("#segment-turn-04")
    page.evaluate("fixture.outage(true)")
    mic_action = old_mic.get_by_role("button", name="Sugerir respuesta · 03:00", exact=True)
    edit_action = old_mic.get_by_role("button", name="Editar intervención · 03:00", exact=True)
    expect(mic_action.locator("svg.lucide-message-square-reply")).to_be_visible()
    expect(edit_action.locator("svg.lucide-square-pen")).to_be_visible()
    expect(mic_action).to_have_attribute("title", "Sugerir una respuesta a esta intervención")
    expect(edit_action).to_have_attribute("title", "Editar texto, hablante o clasificación")
    mic_action.focus()
    mic_action.press("Enter")
    mic_reply = page.locator(".suggestion").filter(has=button("heading", name=re.compile("We agree to retain")))
    expect(mic_reply.get_by_role("alert")).to_have_text("Proveedor simulado sin conexión")
    original = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_ask').at(-1).args.ask")
    page.evaluate("fixture.outage(false)")
    retry = mic_reply.get_by_role("button", name="Reintentar", exact=True)
    retry.focus()
    retry.press("Enter")
    expect(mic_reply.get_by_text("Sugerencia para responder", exact=False)).to_be_attached()
    expect(mic_reply.get_by_text("Let's keep the 30-day retention period as the baseline while we discuss any changes.", exact=True)).to_be_visible()
    expect(mic_reply).to_have_count(1)
    expect(mic_reply).to_be_focused()
    repeated = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_ask').at(-1).args.ask")
    assert original["requestId"] != repeated["requestId"]
    assert original["focusSegmentId"] == repeated["focusSegmentId"] == "turn-04"
    assert original["meetingId"] == repeated["meetingId"]
    mic_reply.get_by_role("button", name=re.compile("03:00")).click()
    expect(old_mic).to_have_class(re.compile("focused"))

    length_start = perf_counter()
    live.get_by_role("button", name="Ajustes", exact=True).click()
    settings.get_by_role("tab", name="Asistencia", exact=True).click()
    length = settings.get_by_label("Longitud de las respuestas")
    expect(length).to_have_value("standard")
    length.select_option("detailed")
    settings.get_by_role("button", name="Cerrar").click()

    old_remote = page.locator("#segment-turn-02")
    remote_action = old_remote.get_by_role("button", name="Sugerir respuesta · 00:21", exact=True)
    remote_action.click()
    remote_reply = page.locator(".suggestion").filter(has=button("heading", name=re.compile("Buenos días, Daniel")))
    expect(remote_reply.get_by_text("Sugerencia para la intervención seleccionada.", exact=True)).to_be_visible()
    remote_reply.get_by_role("button", name=re.compile("00:21")).click()
    expect(old_remote).to_have_class(re.compile("focused"))
    expect(old_remote).to_be_focused()

    feed = page.locator(".feed")
    read_offset = feed.evaluate("(el) => { el.scrollTop = Math.min(220, (el.scrollHeight - el.clientHeight) / 2); return el.scrollTop; }")
    assert read_offset > 100
    meeting_queries = "fixture.calls.filter(({name}) => name === 'wb_meeting').length"
    before_new_caption = page.evaluate(meeting_queries)
    page.evaluate("""fixture.speech({id:'while-reading', text:'Ya abrí el acta para revisar las citas.',
      channel:'mic', at:1479, isFinal:true})""")
    expect(feed.locator("#segment-while-reading")).to_have_text(re.compile("Ya abrí el acta para revisar las citas"))
    page.evaluate("new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))")
    expect(feed).to_have_js_property("scrollTop", read_offset)
    assert page.evaluate(meeting_queries) == before_new_caption

    requests = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_ask').map(({args}) => args.ask)")
    assert [request["focusSegmentId"] for request in requests[-2:]] == ["turn-04", "turn-02"]
    assert all(request["question"] == "Sugiere qué puedo decir en la reunión a partir de esta intervención y la conversación previa." for request in requests[-2:])
    assert [request["responseLength"] for request in requests[-2:]] == ["standard", "detailed"]
    assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_start_capture').length") == 1
    assert page.evaluate("fixture.calls.every(({name}) => name !== 'wb_pause_capture' && name !== 'wb_end_capture')")
    assert page.evaluate(started_clock, meeting_id) == capture_started_ms
    expect_live_tracks()
    check(results, "Changing response length during capture applies to the next reply without pausing", length_start)
    check(results, "Manual replies target earlier mic or remote turns and cite the selected intervention", start)

    start = perf_counter()
    question_field = page.get_by_label("Pregunta para el asistente")
    question_field.fill("Borrador local que no se debe enviar")
    ask_calls = "fixture.calls.filter(({name}) => name === 'wb_ask')"
    asks_count = f"{ask_calls}.length"
    last_ask = f"{ask_calls}.at(-1).args.ask"
    before = page.evaluate(asks_count)
    question_field.press("Meta+Enter")
    assert page.evaluate(asks_count) == before, "A registered global shortcut must suppress the local action"
    page.evaluate("fixture.answerLatest('otra-reunión')")
    assert page.evaluate(asks_count) == before, "The native event must belong to the active meeting"
    for focused in (mic_action, question_field):
        focused.focus()
        before = page.evaluate(asks_count)
        page.evaluate("fixture.answerLatest()")
        page.wait_for_function(f"{asks_count} === {before + 1}")
        global_reply = page.locator(".suggestion").first
        expect(global_reply.get_by_role("heading", name=re.compile("Propongo ampliar la retención"))).to_be_visible()
        expect(global_reply.get_by_text("Podemos valorar los 90 días como propuesta y mantener por ahora el plazo acordado.", exact=True)).to_be_visible()
        expect(global_reply.get_by_role("button", name=re.compile("22:45"))).to_be_visible()
        assert page.evaluate(asks_count) == before + 1
        assert page.evaluate(f"{last_ask}.focusSegmentId") == "turn-19"
        expect(question_field).to_have_value("Borrador local que no se debe enviar")
    expected_request = page.evaluate(last_ask)
    expected_request.pop("requestId")
    question_field.fill("")
    check(results, "Global answer event targets the latest remote turn without sending a focused draft", start)

    start = perf_counter()
    expect(live.get_by_text(re.compile("Let.s keep that change pending|Propongo ampliar la retención"))).to_be_visible()
    live.get_by_role("button", name="Asistencia", exact=True).click()
    expect(live.get_by_role("button", name="Asistencia", pressed=True)).to_be_visible()
    expect(page.get_by_label("Pregunta para el asistente")).to_be_visible()
    expect(page.get_by_label("Buscar en la reunión")).not_to_be_visible()
    page.keyboard.press("Meta+Shift+J")
    expect(live.get_by_role("button", name="Asistencia", pressed=False)).to_be_visible()
    live.get_by_role("button", name="Transcripción", exact=True).click()
    expect(live.get_by_role("button", name="Transcripción", exact=True, pressed=True)).to_be_visible()
    expect(page.get_by_label("Buscar en la reunión")).to_be_visible()
    expect(page.get_by_label("Pregunta para el asistente")).not_to_be_visible()
    live.get_by_role("button", name="Transcripción", exact=True).click()
    before = page.evaluate(asks_count)
    answer_latest.click()
    page.wait_for_function(f"{asks_count} === {before + 1}")
    full_request = page.evaluate(last_ask)
    full_request.pop("requestId")
    assert full_request == expected_request
    if live.get_by_role("button", name="Asistencia", pressed=True).is_visible():
        live.get_by_role("button", name="Asistencia", pressed=True).click()
    set_auto_answer(True)
    compact = live.get_by_role("button", name="Modo compacto")
    assistant_toggle = live.get_by_role("button", name="Asistencia", exact=True)
    expect(assistant_toggle).to_have_text("Asistencia")
    compact.click()
    expect(live.get_by_role("button", name="Modo compacto", pressed=True)).to_be_visible()
    page.wait_for_function("fixture.calls.some(({name,args}) => name === 'wb_set_overlay_mode' && args.enabled && args.focus === false)")
    page.wait_for_function("fixture.calls.some(({name,args}) => name === 'plugin:window|set_decorations' && args.value === false)")
    page.wait_for_function("fixture.calls.some(({name,args}) => name === 'plugin:window|set_always_on_top' && args.value === true)")
    panels = page.locator(".panes")
    expect(panels).to_have_attribute("data-panel", "split")
    expect(page.get_by_role("button", name="Buscar en la reunión")).to_be_visible()
    expect(page.get_by_role("button", name="Escribir en vista completa")).to_be_visible()
    for width in (510, 650, 690):
        page.set_viewport_size({"width": width, "height": 365})
        sizes = panels.evaluate("""el => ['.transcript', '.assistant-pane'].map(
          selector => el.querySelector(selector).getBoundingClientRect().width)""")
        assert min(sizes) > 0 and abs(sizes[0] - sizes[1]) <= 1, (width, sizes)
        for selector in (".turn p", ".suggestion-copy p"):
            text = panels.locator(selector).first
            expect(text).to_have_css("font-size", "15px")
            expect(text).to_have_css("font-weight", "450")
        # The list is drawn inside the window, so every provider has to fit at its smallest size.
        provider_list = page.locator(".provider-select select")
        provider_list.click()
        options = provider_list.locator("option")
        assert options.count() > 1
        for index in range(options.count()):
            expect(options.nth(index)).to_be_in_viewport(ratio=0.9)
        capture(f"whisperbuddy-floating-provider-{width}.png")
        page.keyboard.press("Escape")
        expect(page.locator("select:open")).to_have_count(0)
        expect(page.locator(".workspace")).to_have_class(re.compile("compact-mode"))
    overlay_viewport()
    expect(live.get_by_role("button", name="Asistencia", pressed=True)).to_be_visible()
    expect(live.get_by_role("button", name="Transcripción", exact=True, pressed=True)).to_be_visible()
    expect(assistant_toggle.locator("svg.lucide-lightbulb")).to_be_visible()
    expect(assistant_toggle).to_have_text("")
    expect(assistant_toggle).to_have_attribute("aria-keyshortcuts", "Meta+Shift+J")
    expect(live.get_by_role("button", name="Transcripción").locator("svg.lucide-captions")).to_be_visible()
    expect(tracks.get_by_text("Micrófono", exact=True)).not_to_be_visible()
    expect(tracks.get_by_text("Audio remoto", exact=True)).not_to_be_visible()
    expect_live_tracks()
    page.wait_for_function("fixture.size().width === 690 && fixture.size().height >= 365")
    overlay_viewport()
    latest = page.locator(".turn:not(.provisional)").last
    latest.scroll_into_view_if_needed()
    expect(latest.get_by_role("button", name=re.compile("Sugerir respuesta"))).to_be_in_viewport()
    expect(latest.get_by_role("button", name=re.compile("Editar intervención"))).to_be_in_viewport()
    overlay_capture("whisperbuddy-ui-floating-turn-actions-simulated.png")
    live.get_by_role("button", name="Asistencia", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "transcript")
    live.get_by_role("button", name="Transcripción", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "none")
    expect(panels).not_to_be_visible()
    page.wait_for_function("fixture.size().width === 690 && fixture.size().height < 160")
    with_caption = overlay_viewport()
    assert page.evaluate("getComputedStyle(document.documentElement).backgroundColor") == "rgba(0, 0, 0, 0)"
    assert page.evaluate("getComputedStyle(document.body).backgroundColor") == "rgba(0, 0, 0, 0)"
    toolbar_style = page.locator(".live-toolbar").evaluate(
        "(element) => { const css = getComputedStyle(element); return [css.backgroundColor, css.backdropFilter]; }"
    )
    assert re.fullmatch(r"rgba\(\d+, \d+, \d+, 0\.\d+\)", toolbar_style[0]), toolbar_style
    assert "blur(" in toolbar_style[1], toolbar_style

    drag_calls = "fixture.calls.filter(({name}) => name === 'plugin:window|start_dragging').length"
    drags = page.evaluate(drag_calls)
    live.get_by_role("timer", name="Tiempo transcurrido").click()
    page.wait_for_function(f"{drag_calls} === {drags + 1}")
    live.locator(".live-toolbar").click(position={"x": 3, "y": 20})
    page.wait_for_function(f"{drag_calls} === {drags + 2}")
    live.get_by_role("button", name="Asistencia", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "assistant")
    assert page.evaluate(drag_calls) == drags + 2, "Clicking a toolbar button must not drag the overlay"
    page.wait_for_function("fixture.size().height >= 365")
    overlay_viewport()
    resize_calls = "fixture.calls.filter(({name}) => name === 'wb_start_overlay_resize').map(({args}) => args)"
    upper_resize = page.locator(".overlay-resize-top")
    lower_resize = page.locator(".overlay-resize-bottom")
    expect(upper_resize).to_have_css("cursor", "nwse-resize")
    expect(lower_resize).to_have_css("cursor", "nesw-resize")
    # The handle is an L. Its bounding-box center is outside the clip path in WebKit.
    upper_resize.click(position={"x": 12, "y": 4})
    lower_resize.click(position={"x": 12, "y": 20})
    assert page.evaluate(resize_calls) == [{"upper": True, "minimumHeight": 365}, {"upper": False, "minimumHeight": 365}]
    live.get_by_role("button", name="Asistencia", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "none")
    page.wait_for_function("fixture.size().height < 160")
    overlay_viewport()
    expect(upper_resize).to_have_css("cursor", "ew-resize")
    expect(lower_resize).to_have_css("cursor", "ew-resize")
    lower_resize.click(position={"x": 12, "y": 20})
    assert page.evaluate(f"{resize_calls}.at(-1)") == {"upper": False}

    view = live.get_by_role("button", name="Vista", exact=True)
    caption_toggle = live.get_by_role("button", name="Franja de transcripción")
    view.click()
    caption_toggle.click()
    view.click()
    expect(page.locator(".live-excerpt")).not_to_be_visible()
    expect(live.get_by_role("button", name="Auto-Answer activo")).to_be_visible()
    page.wait_for_function(f"fixture.size().height < {with_caption['height']}")
    bar_size = overlay_viewport()
    assert bar_size["height"] < 100, bar_size
    overlay_capture("whisperbuddy-ui-live-overlay-toolbar-simulated.png")
    page.evaluate("fixture.emit({tag:'q1',isFinal:true})")
    activity = live.get_by_role("img", name="Actividad nueva en Asistencia")
    expect(activity).to_be_visible()
    drag = live.get_by_role("button", name="Mover la ventana")
    drag.click()
    page.wait_for_function("fixture.calls.some(({name}) => name === 'plugin:window|start_dragging')")
    original_position = page.evaluate("fixture.position()")
    drag.press("ArrowRight")
    page.wait_for_function("(x) => fixture.position().x === x + 24", arg=original_position["x"])
    view.click()
    pin = live.get_by_role("button", name="Mantener encima")
    pin.click()
    expect(live.get_by_role("button", name="Mantener encima", pressed=False)).to_be_visible()
    page.wait_for_function("fixture.calls.filter(({name}) => name === 'plugin:window|set_always_on_top').at(-1)?.args.value === false")
    pin.click()
    expect(live.get_by_role("button", name="Mantener encima", pressed=True)).to_be_visible()
    view.click()
    page.wait_for_function("fixture.calls.filter(({name}) => name === 'plugin:window|set_always_on_top').at(-1)?.args.value === true")
    page.keyboard.press("Meta+Shift+J")
    expect(panels).to_have_attribute("data-panel", "assistant")
    expect(activity).not_to_be_visible()
    page.wait_for_function("fixture.size().height >= 365")
    overlay_viewport()
    set_auto_answer(False)
    live.get_by_role("button", name="Transcripción", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "split")
    expect(page.get_by_role("button", name="Buscar en la reunión")).to_be_visible()
    expect(page.get_by_role("button", name="Escribir en vista completa")).to_be_visible()
    live.get_by_role("button", name="Asistencia", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "transcript")
    page.get_by_role("button", name="Cerrar panel de transcripción").click()
    expect(panels).to_have_attribute("data-panel", "none")
    expect(live.get_by_role("button", name="Transcripción", exact=True)).to_be_focused()
    page.wait_for_function("fixture.size().height < 100")
    overlay_viewport()
    view.click()
    caption_toggle.click()
    view.click()
    expect(page.locator(".live-excerpt")).to_be_visible()
    page.wait_for_function(f"fixture.size().height > {bar_size['height']}")
    overlay_viewport()
    live.get_by_role("button", name="Asistencia", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "assistant")
    page.wait_for_function("fixture.size().height >= 365")
    default_overlay_size = overlay_viewport()
    assert live.evaluate("(el) => el.scrollWidth <= el.clientWidth + 1"), "Compact toolbar overflows"
    toolbar_buttons = live.locator(".live-actions > button")
    def toolbar_geometry():
        return toolbar_buttons.evaluate_all("""buttons => buttons.map(button => {
          const {x, y, width, height} = button.getBoundingClientRect();
          return [x, y, width, height];
        })""")

    regular_controls = toolbar_geometry()
    for width in (510, 650, 690):
        page.set_viewport_size({"width": width, "height": 365})
        assert live.evaluate("(el) => el.scrollWidth <= el.clientWidth + 1"), f"Toolbar overflow at {width} px"
        assert len({round(y) for _, y, _, _ in toolbar_geometry()}) == 1, f"Controls wrap at {width} px"
        expect(live.locator(".live-route")).to_be_visible()
        overlay_capture(f"whisperbuddy-floating-{width}.png")
    minimum_overlay_size = {"width": 510, "height": 330}
    page.set_viewport_size(minimum_overlay_size)
    expect(answer_keycap).to_be_visible()
    expect(assistant_toggle.locator("svg.lucide-lightbulb")).to_be_visible()
    expect(assistant_toggle).to_have_text("")
    expect(live.get_by_role("button", name="Capturar pantalla").locator("kbd")).to_have_text("⌘⇧↩")
    expect(live.get_by_role("button", name="Capturar pantalla").locator("kbd")).to_be_visible()
    assert live.evaluate("(el) => el.scrollWidth <= el.clientWidth + 1"), "Toolbar overflows at native minimum"
    page.wait_for_function("document.documentElement.scrollWidth <= innerWidth + 1")
    assert page.locator(".suggestions").evaluate("element => element.clientHeight") >= 70
    narrow_controls = toolbar_geometry()
    live.get_by_role("button", name="Terminar").click()
    confirmation = live.get_by_role("button", name="Confirmar fin")
    expect(confirmation.locator(".live-finish-label")).to_be_visible()
    assert toolbar_geometry() == narrow_controls, "Confirming moved a control at the native minimum"
    page.set_viewport_size(default_overlay_size)
    assert toolbar_geometry() == regular_controls, "Confirming moved a control at the default width"
    page.set_viewport_size(minimum_overlay_size)
    confirmation.hover()
    page.wait_for_function("""() => {
      const {color, backgroundColor} = getComputedStyle(document.querySelector('.live-finish.armed'));
      const sample = document.createElement('canvas').getContext('2d');
      const luminance = (...layers) => {
        sample.clearRect(0, 0, 1, 1);
        for (const layer of layers) {
          sample.fillStyle = layer;
          sample.fillRect(0, 0, 1, 1);
        }
        return [...sample.getImageData(0, 0, 1, 1).data].slice(0, 3).map(channel => channel / 255)
          .map(channel => channel <= .04045 ? channel / 12.92 : ((channel + .055) / 1.055) ** 2.4)
          .reduce((sum, channel, index) => sum + channel * [.2126, .7152, .0722][index], 0);
      };
      const toolbarColor = getComputedStyle(document.querySelector('.live-toolbar')).backgroundColor;
      const [bright, dark] = [luminance(color), luminance('#ffffff', toolbarColor, backgroundColor)].sort((a, b) => b - a);
      return (bright + .05) / (dark + .05) >= 4.5;
    }""")
    overlay_capture("whisperbuddy-ui-live-minimum-simulated.png")
    before = page.evaluate(asks_count)
    answer_keycap.click()
    page.wait_for_function(f"{asks_count} === {before + 1}")
    compact_request = page.evaluate(last_ask)
    compact_request.pop("requestId")
    assert compact_request == expected_request
    compact.click()
    expect(live.get_by_role("button", name="Modo compacto", pressed=False)).to_be_visible()
    page.wait_for_function("""fixture.calls.filter(({name}) => name === 'wb_set_overlay_mode').at(-1)?.args.enabled === false
        && fixture.calls.filter(({name}) => name === 'wb_set_overlay_mode').at(-1).args.focus === true""")
    page.wait_for_function("fixture.calls.filter(({name}) => name === 'plugin:window|set_decorations').at(-1)?.args.value === true")
    page.wait_for_function("fixture.size().width === 1280 && fixture.size().height === 900")
    overlay_viewport()
    expect(panels).to_have_attribute("data-panel", "split")
    expect(page.get_by_label("Pregunta para el asistente")).to_be_visible()
    expect(page.get_by_label("Buscar en la reunión")).to_be_visible()
    check(results, "Visible answer shortcut, matching toolbar and global requests, and floating window controls", start)

    start = perf_counter()
    page.get_by_label("Pregunta para el asistente").fill("Pregunta conservada")
    compact.click()
    expect(panels).to_have_attribute("data-panel", "assistant")
    live.get_by_role("button", name="Transcripción", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "split")
    page.get_by_role("button", name="Escribir en vista completa").click()
    composer = page.get_by_label("Pregunta para el asistente")
    expect(composer).to_be_focused()
    expect(composer).to_have_value("Pregunta conservada")
    composer.fill("")
    compact.click()
    expect(panels).to_have_attribute("data-panel", "split")
    page.get_by_role("button", name="Buscar en la reunión").click()
    search_input = page.get_by_role("searchbox", name="Buscar en la reunión")
    expect(search_input).to_be_focused()
    expect(panels).to_have_attribute("data-panel", "split")
    check(results, "Floating text controls open the correct full panel, focus the field and keep the draft", start)

    start = perf_counter()
    assistant_panel = page.get_by_role("region", name="Asistencia")
    provider = assistant_panel.get_by_role("combobox")
    provider.select_option("gemini_flash")
    options = assistant_panel.locator(".assistant-options")
    options_button = options.locator("summary")
    if not options.evaluate("node => node.open"):
        options_button.click()
    expect(assistant_panel.get_by_role("checkbox", name="Auto-Answer")).to_be_visible()
    expect(assistant_panel.get_by_text("Envía la pregunta y los extractos autorizados.", exact=True)).to_have_count(0)
    provider.select_option("gemini_live")
    expect(page.get_by_label("Enviar hasta 12 s de audio reciente")).not_to_be_checked()
    composer.fill("¿Qué acordamos para facturación?")
    before = page.evaluate(asks_count)
    composer.press("Enter")
    expect(page.get_by_role("alert").filter(has_text="Para usar Gemini Live, autoriza el audio o cambia de proveedor.")).to_be_visible()
    expect(composer).to_have_value("¿Qué acordamos para facturación?")
    assert page.evaluate(asks_count) == before
    composer.fill("")
    provider.select_option("ollama")
    expect(page.get_by_label("Enviar hasta 12 s de audio reciente")).not_to_be_visible()
    if options.evaluate("node => node.open"):
        options_button.click()
    expect(page.get_by_role("alert").filter(has_text="Para usar Gemini Live, autoriza el audio o cambia de proveedor.")).not_to_be_visible()
    check(results, "Provider options omit repeated Flash copy and enforce Live audio consent", start)

    start = perf_counter()
    toolbar = page.locator(".live-toolbar")
    toolbar_color = toolbar.evaluate("(element) => getComputedStyle(element).backgroundColor")
    compact.click()
    expect(live.get_by_role("button", name="Modo compacto", pressed=True)).to_be_visible()
    expect(panels).to_have_attribute("data-panel", "split")
    view.click()
    live.get_by_role("button", name="Ajustes", exact=True).click()
    settings = button("dialog", name="Ajustes")
    settings.get_by_role("tab", name="Ventana e idioma", exact=True).click()
    opacity = settings.get_by_role("slider", name="Opacidad del fondo flotante")
    expect(opacity).to_have_value("82")
    opacity.press("Home")
    expect(opacity).to_have_value("32")
    expect(settings.get_by_text("32%", exact=True)).to_be_visible()
    surfaces = (toolbar, page.locator(".live-excerpt"), page.locator(".transcript"), page.locator(".assistant-pane"))
    for surface in surfaces:
        expect(surface).to_have_css("background-color", re.compile(r"^rgba\(\d+, \d+, \d+, 0\.32\)$"))
        expect(surface).to_have_css("opacity", "1")
    expect(live.get_by_role("button", name="Responder", exact=True)).to_have_css("opacity", "1")
    expect(page.locator("#segment-turn-01 p")).to_have_css("opacity", "1")
    expect(page.locator(".suggestion:first-child h3")).to_have_css("opacity", "1")
    for selector in (".live-clock", ".live-tracks", ".live-excerpt-text", ".transcript .pane-header",
                     "#segment-turn-01", ".suggestion:first-child", ".assistant-footer"):
        expect(page.locator(selector)).to_have_css("background-color", "rgba(0, 0, 0, 0)")
    page.wait_for_function("""() => {
      const sample = document.createElement('canvas').getContext('2d');
      return ['.live-answer', '.overlay-drag', '.assistant-pane select', '.floating-compose button'].every(selector => {
        sample.clearRect(0, 0, 1, 1);
        sample.fillStyle = getComputedStyle(document.querySelector(selector)).backgroundColor;
        sample.fillRect(0, 0, 1, 1);
        const alpha = sample.getImageData(0, 0, 1, 1).data[3] / 255;
        return alpha >= .31 && alpha <= .33;
      });
    }""")
    opacity.press("End")
    expect(opacity).to_have_value("100")
    for surface in surfaces:
        expect(surface).to_have_css("background-color", re.compile(r"^rgb\(\d+, \d+, \d+\)$"))
    opacity.press("Home")
    settings.get_by_role("button", name="Cerrar").click()
    page.wait_for_function("fixture.size().width === 690 && fixture.size().height >= 365")
    overlay_viewport()
    overlay_capture("whisperbuddy-ui-live-opacity-32-simulated.png")
    compact.click()
    expect(toolbar).to_have_css("background-color", toolbar_color)
    page.wait_for_function("fixture.size().width === 1280 && fixture.size().height === 900")
    overlay_viewport()
    check(results, "Overlay opacity applies to panels and control backgrounds while text stays opaque", start)

    def ask(text):
        page.get_by_label("Pregunta para el asistente").fill(text)
        button("button", name="Enviar pregunta").click()

    start = perf_counter()
    page.evaluate("fixture.outage(true)")
    ask("What is available during the outage?")
    expect(button("alert").filter(has_text="Proveedor simulado sin conexión")).to_be_visible()
    page.evaluate("fixture.play({from:1480,to:1815})")
    expect(page.locator(".feed").get_by_text(re.compile("El informe de auditoría contiene veintisiete"))).to_be_visible()
    expect_live_tracks()
    page.evaluate("fixture.outage(false)")
    page.evaluate("fixture.gap(true)")
    expect(page.get_by_text("30:28 · Audio remoto · Dispositivo remoto desconectado", exact=True)).to_be_visible()
    expect_live_tracks(remote=False)
    page.evaluate("fixture.play({from:1828,to:1855})")
    expect(page.get_by_text(re.compile("He perdido la entrada remota"))).to_be_visible()
    page.evaluate("fixture.gap(false)")
    expect(page.get_by_text("30:28–30:55 · Audio remoto · Dispositivo remoto desconectado", exact=True)).to_be_visible()
    expect_live_tracks()
    page.evaluate("fixture.play({from:1856,to:3000})")
    expect(page.get_by_text(re.compile("Gracias, Lucía"))).to_be_visible()
    expect(page.locator("article.turn")).to_have_count(len(manifest["turns"]) + 1)
    check(results, "Provider outage, independent capture gap and 50-minute transcript replay", start)

    start = perf_counter()
    for moment, status, summary in (
        ("03:00", "agreed", "Retención de 30 días aprobada"),
        ("22:45", "proposed", "Retención de 90 días pendiente"),
    ):
        edit_action = button("button", name=f"Editar intervención · {moment}")
        edit_action.focus()
        edit_action.press("Enter")
        page.get_by_text("Detalles del acta", exact=False).first.click()
        page.get_by_label("Clasificación").select_option(status)
        page.get_by_label("Resumen para el acta").fill(summary)
        if status == "agreed":
            page.get_by_label("Hablante").fill("Daniel (revisado)")
            page.get_by_role("checkbox", name="Incluir en tickets y en el brief al confirmar").check()
        button("button", name="Confirmar clasificación").click()
        expect(button("heading", name=re.compile("Revisar intervención"))).not_to_be_visible()
        expect(edit_action).to_be_focused()
    check(results, "Review confirmed agreement separately from proposal", start)

    start = perf_counter()
    question_input = page.get_by_label("Pregunta para el asistente")
    question_input.fill("What did we agree on about data retention?")
    question_input.press("Enter")
    answer = page.locator(".suggestion").filter(has=button("heading", name="What did we agree on about data retention?"))
    expect(answer.get_by_text("Se acordaron 30 días. La propuesta de 90 días sigue pendiente.")).to_be_visible()
    answer.get_by_role("button", name=re.compile(r"03:00")).click()
    expect(page.locator("#segment-turn-04")).to_have_class(re.compile("focused"))
    expect(page.locator("#segment-turn-04")).to_contain_text("Daniel (revisado)")
    answer.get_by_role("button", name=re.compile(r"22:45")).click()
    expect(page.locator("#segment-turn-19")).to_have_class(re.compile("focused"))
    check(results, "Late question cites minute 03:00 and distinguishes the 90-day proposal", start)
    if artifact_dir:
        page.evaluate("fixture.time(2860)")
        expect(live.get_by_role("timer")).to_contain_text(re.compile(r"47:4\d"))
        capture("whisperbuddy-ui-live-simulated.png")
        compact.click()
        expect(live.get_by_role("button", name="Modo compacto", pressed=True)).to_be_visible()
        live.get_by_role("button", name="Transcripción", exact=True).click()
        expect(panels).to_have_attribute("data-panel", "assistant")
        page.wait_for_function("fixture.size().width === 690 && fixture.size().height >= 365")
        overlay_viewport()
        overlay_capture("whisperbuddy-ui-live-compact-simulated.png")
        live.get_by_role("button", name="Transcripción", exact=True).click()
        expect(panels).to_have_attribute("data-panel", "split")
        overlay_capture("whisperbuddy-ui-live-overlay-both-simulated.png")
        compact.click()
        expect(live.get_by_role("button", name="Modo compacto", pressed=False)).to_be_visible()
        page.wait_for_function("fixture.size().width === 1280 && fixture.size().height === 900")
        overlay_viewport()

    start = perf_counter()
    page.get_by_label("Buscar en la reunión").fill("confirmed requirement")
    button("button", name=re.compile(r"03:00")).filter(has_text="confirmed requirement").click()
    expect(page.locator("#segment-turn-04")).to_have_class(re.compile("focused"))
    check(results, "Search and stable transcript citation", start)

    start = perf_counter()
    attachments = page.locator(".documents > summary").filter(has_text="Fuentes y adjuntos")
    attachments.click()
    expect(page.get_by_text("requirements.pdf", exact=False).last).to_contain_text("0 OCR")
    expect(attachments.locator("span")).to_have_text("1")
    button("button", name="PDF para el perfil").click()
    expect(page.get_by_text("scan.pdf", exact=False).last).to_contain_text("2 OCR")
    expect(attachments.locator("span")).to_have_text("2")
    ask("¿Qué clave tiene el documento escaneado?")
    button("button", name="scan.pdf · p. 2").click()
    expect(button("heading", name="scan.pdf · p. 2")).to_be_visible()
    expect(page.get_by_text("La clave escaneada es OCR-74.", exact=True)).to_be_visible()
    button("button", name="Cerrar").click()
    check(results, "Text and OCR document authorization, scope and PDF page citation", start)

    start = perf_counter()
    capture_button = live.get_by_role("button", name="Capturar pantalla")
    expect(capture_button.locator("kbd")).to_have_text("⌘⇧↩")
    expect(capture_button).to_have_attribute("aria-keyshortcuts", "Meta+Shift+Enter")
    picker_count = "fixture.calls.filter(({name}) => name === 'wb_screenshot_preview').length"
    attached_count = "fixture.calls.filter(({name}) => name === 'wb_attach_screenshot').length"
    picker_before = page.evaluate(picker_count)
    question_field.press("Meta+Shift+Enter")
    page.evaluate("fixture.screenshotShortcut('otra-reunión')")
    assert page.evaluate(picker_count) == picker_before, "Global registration and active meeting must gate capture"
    page.evaluate("fixture.setScreenshotMode('hold')")
    page.evaluate("() => { fixture.screenshotShortcut(); fixture.screenshotShortcut(); }")
    page.wait_for_function(f"{picker_count} === {picker_before + 1}")
    expect(capture_button).to_be_disabled()
    assert page.evaluate(picker_count) == picker_before + 1
    page.evaluate("fixture.completeScreenshot()")
    screenshot_preview = button("img", name="Vista previa de la pantalla seleccionada")
    expect(screenshot_preview).to_be_visible()
    page.evaluate("fixture.screenshotShortcut()")
    assert page.evaluate(picker_count) == picker_before + 1, "An unconfirmed preview must not be replaced"
    assert page.evaluate(attached_count) == 0
    button("button", name="Descartar", exact=True).click()
    expect(button("button", name="Ver captura adjunta")).not_to_be_visible()
    check(results, "Visible capture shortcut opens one picker for the active meeting without attaching", start)

    start = perf_counter()
    compact.click()
    expect(compact).to_have_attribute("aria-pressed", "true")
    live.get_by_role("button", name="Asistencia", exact=True).click()
    live.get_by_role("button", name="Transcripción", exact=True).click()
    expect(panels).to_have_attribute("data-panel", "none")
    page.wait_for_function("fixture.size().width === 690 && fixture.size().height < 160")
    overlay_viewport()
    page.evaluate("fixture.setScreenshotMode('cancel')")
    picker_before = page.evaluate(picker_count)
    page.evaluate("fixture.screenshotShortcut()")
    page.wait_for_function(f"{picker_count} === {picker_before + 1}")
    expect(capture_button).to_be_enabled()
    expect(screenshot_preview).not_to_be_visible()
    expect(compact).to_have_attribute("aria-pressed", "true")
    assert page.evaluate(attached_count) == 0
    page.evaluate("fixture.setScreenshotMode('image')")
    page.evaluate("fixture.screenshotShortcut()")
    page.wait_for_function("fixture.size().height >= 365")
    overlay_viewport()
    expect(screenshot_preview).to_be_visible()
    button("button", name="Descartar", exact=True).click()
    page.wait_for_function("fixture.size().height < 160")
    overlay_viewport()
    expect(screenshot_preview).not_to_be_visible()
    expect(compact).to_have_attribute("aria-pressed", "true")
    expect(panels).to_have_attribute("data-panel", "none")
    compact.click()
    page.wait_for_function("fixture.size().width === 1280 && fixture.size().height === 900")
    overlay_viewport()
    check(results, "Cancel and discard leave the floating toolbar and attachment unchanged", start)

    start = perf_counter()
    picker_before = page.evaluate(picker_count)
    capture_button.click()
    expect(screenshot_preview).to_be_visible()
    assert page.evaluate(picker_count) == picker_before + 1
    button("button", name="Adjuntar a esta reunión").click()
    expect(button("button", name="Ver captura adjunta")).to_be_visible()
    expect(attachments.locator("span")).to_have_text("3")
    assert page.evaluate(attached_count) == 1
    check(results, "Capture button attaches context only after explicit confirmation", start)

    start = perf_counter()
    set_auto_answer(True)
    live.get_by_role("button", name="Auto-Answer activo").click()
    expect(live.get_by_role("button", name="Auto-Answer silenciado")).to_be_visible()
    calls_before = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_ask').length")
    page.evaluate("fixture.emit({tag:'q1',isFinal:true})")
    page.wait_for_timeout(1150)
    assert page.evaluate("fixture.calls.filter(({name}) => name === 'wb_ask').length") == calls_before
    live.get_by_role("button", name="Auto-Answer silenciado").click()
    expect(live.get_by_role("button", name="Auto-Answer activo")).to_be_visible()
    page.evaluate("fixture.delay('How should we export',true)")
    page.evaluate("fixture.emit({tag:'q5-start',isFinal:true})")
    button("button", name="Cancelar consulta").wait_for()
    page.evaluate("fixture.delay('How should we export',false)")
    page.evaluate("fixture.emit({tag:'q5-continuation',isFinal:false})")
    expect(button("heading", name="How should we export the billing record?")).not_to_be_visible()
    page.evaluate("fixture.emit({tag:'q5-continuation',isFinal:true})")
    corrected = page.locator(".suggestion").filter(has=button("heading", name=re.compile("Actually, I mean")))
    expect(corrected.get_by_text("Respuesta de la reunión ficticia.")).to_be_visible(timeout=5000)
    expect(corrected.locator(".citations button")).to_have_count(1)
    assert page.evaluate("fixture.calls.some(({name}) => name === 'wb_cancel')")
    check(results, "Auto-Answer mute and cancellation after continued speech", start)

    start = perf_counter()
    before = page.evaluate(asks_count)
    false_start = "Oh, qué bueno. ¿Vas a compartir el informe de..."
    page.evaluate("(text) => fixture.speech({id:'false-start',text,isFinal:true})", false_start)
    expect(page.locator("#segment-false-start")).to_contain_text(false_start)
    page.wait_for_timeout(1150)
    assert page.evaluate(asks_count) == before

    ignored = "¿Cómo se calculó el presupuesto de este año?"
    page.evaluate("(text) => { fixture.automaticOutcome(text, 'ignored'); fixture.speech({id:'ignored',text,isFinal:true}); }", ignored)
    page.wait_for_function(f"{asks_count} === {before + 1}")
    ignored_card = page.locator(".suggestion").filter(has=button("heading", name=ignored, exact=True))
    expect(ignored_card.get_by_role("button", name="Cancelar consulta")).not_to_be_visible()
    expect(ignored_card).not_to_be_visible()
    expect(page.get_by_text("Borrador automático sin verificar", exact=True)).not_to_be_visible()
    page.evaluate("fixture.forgetSpeech('false-start'); fixture.forgetSpeech('ignored')")
    check(results, "Auto-Answer ignores false starts and removes deliberately ignored consultations", start)

    start = perf_counter()
    unanswered = "¿Por qué están pidiendo eso?"
    page.evaluate("""(question) => {
      fixture.automaticOutcome(question, 'unanswered');
      fixture.speech({id:'unanswered', text:`Una iteración del pipeline. ${question} Sí, antes.`, isFinal:true});
    }""", unanswered)
    unanswered_card = page.locator(".suggestion").filter(has=button("heading", name=unanswered, exact=True))
    expect(unanswered_card.get_by_text("Sin respuesta.", exact=True)).to_be_visible(timeout=5000)
    expect(unanswered_card.get_by_text("Búsqueda local incompleta.", exact=True)).to_be_visible()
    unanswered_card.get_by_text("Detalles", exact=True).click()
    expect(unanswered_card.get_by_text("Contexto enviado · 5 turnos · 1 fragmento de nota · 3 fragmentos de repositorios", exact=True)).to_be_visible()
    unanswered_card.get_by_text("Detalles", exact=True).click()
    expect(unanswered_card.get_by_role("button", name="Reintentar", exact=True)).to_be_visible()
    expect(unanswered_card.get_by_role("button", name="Cancelar consulta")).not_to_be_visible()
    expect(page.get_by_text("Borrador automático sin verificar", exact=True)).not_to_be_visible()
    attempt = page.evaluate(last_ask)
    assert attempt["automatic"] is True
    assert attempt["focusSegmentId"] == "unanswered"
    assert attempt["question"] == unanswered
    unanswered_card = page.locator(f"#suggestion-{attempt['requestId']}")
    check(results, "A genuine automatic question without an answer remains in Asistencia", start)

    start = perf_counter()
    proposal_question = "Dame un ejemplo de deduplicación de webhooks con SQL."
    ask(proposal_question)
    proposal = page.locator(".suggestion").filter(has=button("heading", name=proposal_question, exact=True))
    expect(proposal.get_by_text("Idea para responder", exact=True)).to_be_visible()
    expect(proposal.locator("pre code")).to_have_text("CREATE UNIQUE INDEX once_per_event ON events(event_id);")
    expect(proposal.get_by_text("Así la base rechaza el duplicado aunque entren dos eventos a la vez.", exact=True)).to_be_visible()
    expect(proposal.locator(".citations")).to_have_count(0)
    first_proposal = page.evaluate(last_ask)
    assert "previousReplyId" not in first_proposal and "previousReply" not in first_proposal
    assert first_proposal["responseLength"] == "detailed"
    capture("whisperbuddy-ui-technical-proposal-simulated.png")
    refinement_question = "Sí, PostgreSQL. ¿Cómo evito repetir el efecto en el consumidor?"
    page.evaluate("fixture.outage(true)")
    ask(refinement_question)
    refinement = page.locator(".suggestion").filter(has=button("heading", name=refinement_question, exact=True))
    expect(refinement.get_by_role("alert")).to_have_text("Proveedor simulado sin conexión")
    original_followup = page.evaluate(last_ask)
    page.evaluate("fixture.outage(false)")
    refinement.get_by_role("button", name="Reintentar", exact=True).click()
    expect(refinement.get_by_text("Usa INSERT ON CONFLICT DO NOTHING y registra el efecto en la misma transacción.")).to_be_visible()
    expect(refinement).to_have_count(1)
    followup = page.evaluate(last_ask)
    assert followup["meetingId"] == meeting_id
    assert original_followup["question"] == followup["question"] == refinement_question
    assert original_followup["previousReplyId"] == followup["previousReplyId"] == first_proposal["requestId"]
    assert "previousReply" not in followup
    check(results, "Technical proposal without sources renders a code block and passes the earlier reply to a follow-up", start)

    start = perf_counter()
    auto_proposal_question = "¿Cómo implementarías reintentos de un webhook sin duplicar efectos?"
    page.evaluate("(text) => fixture.speech({id:'auto-proposal',text,isFinal:true})", auto_proposal_question)
    auto_proposal = page.locator(".suggestion").filter(has=button("heading", name=auto_proposal_question, exact=True))
    expect(auto_proposal.get_by_text("Idea para responder", exact=True)).to_be_visible()
    expect(auto_proposal.get_by_text("Reintenta con el mismo identificador y deduplica en una transacción.")).to_be_visible()
    expect(auto_proposal.locator(".citations")).to_have_count(0)
    auto_request = page.evaluate(last_ask)
    assert auto_request["automatic"] is True
    assert auto_request["responseLength"] == "detailed"
    assert "previousReplyId" not in auto_request and "previousReply" not in auto_request
    page.evaluate("fixture.forgetSpeech('auto-proposal')")
    check(results, "Auto-Answer publishes a marked technical proposal without citing it as a meeting fact", start)

    start = perf_counter()
    set_auto_answer(False)
    button("button", name="Pausar").click()
    button("button", name="Reanudar").click()
    button("button", name="Terminar").click()
    button("button", name="Confirmar fin").click()
    expect(button("button", name="Terminar")).not_to_be_visible()
    before = page.evaluate(asks_count)
    page.evaluate("fixture.answerLatest()")
    assert page.evaluate(asks_count) == before, "The native event must be ignored after capture ends"
    page.reload(wait_until="networkidle")
    button("button", name="Ajustes", exact=True).click()
    settings = button("dialog", name="Ajustes")
    settings.get_by_role("tab", name="Ventana e idioma", exact=True).click()
    expect(settings.get_by_role("slider", name="Opacidad del fondo flotante")).to_have_value("32")
    settings.get_by_role("button", name="Cerrar").click()
    page.get_by_role("navigation").get_by_role("button", name=re.compile("Project Aster")).click()
    expect(page.locator("article.turn")).to_have_count(len(manifest["turns"]) + 2)
    expect(page.locator("#segment-turn-04")).to_contain_text("Daniel (revisado)")
    expect(page.locator(".suggestion").filter(has=button("heading", name=proposal_question, exact=True))).to_have_count(1)
    expect(mic_reply.get_by_role("button", name=re.compile("03:00"))).to_be_visible()
    mic_reply.get_by_role("button", name=re.compile("03:00")).click()
    expect(page.locator("#segment-turn-04")).to_have_class(re.compile("focused"))
    assert page.evaluate(asks_count) == 0, "Restoring saved answers must not query the provider"
    check(results, "Saved responses restore once with working citations after reload", start)

    start = perf_counter()
    expect(unanswered_card.get_by_text("Sin respuesta.", exact=True)).to_be_visible()
    expect(ignored_card).to_have_count(0)
    ask(unanswered)
    expect(page.get_by_text("Respuesta a la pregunta nueva sin anclaje.", exact=True)).to_be_visible()
    expect(unanswered_card.get_by_text("Sin respuesta.", exact=True)).to_be_visible()

    page.evaluate("fixture.outage(true)")
    unanswered_card.get_by_role("button", name="Reintentar", exact=True).press("Enter")
    failed_retry = page.locator(f"#suggestion-{page.evaluate(last_ask)['requestId']}")
    expect(failed_retry.get_by_role("alert")).to_have_text("Proveedor simulado sin conexión")
    expect(unanswered_card.get_by_text("Sin respuesta.", exact=True)).to_be_visible()

    page.evaluate("fixture.outage(false)")
    failed_retry.get_by_role("button", name="Reintentar", exact=True).press("Enter")
    retry = page.evaluate(last_ask)
    retry_card = page.locator(f"#suggestion-{retry['requestId']}")
    expect(retry_card.get_by_text("Sugerencia para la intervención seleccionada.")).to_be_visible()
    assert retry["question"] == attempt["question"]
    assert retry["focusSegmentId"] == attempt["focusSegmentId"]
    assert retry["focusedQuestion"] is True and "automatic" not in retry
    assert retry["retryOf"] == attempt["requestId"]
    expect(unanswered_card.get_by_text("Respondida en reintento.", exact=True)).to_be_visible()
    expect(unanswered_card.get_by_role("button", name="Reintentar")).not_to_be_visible()
    unanswered_card.get_by_role("button", name="Ver respuesta", exact=True).click()
    expect(retry_card).to_be_focused()
    check(results, "A retry resolves only its original automatic attempt and opens the answering card", start)

    start = perf_counter()
    page.reload(wait_until="networkidle")
    page.get_by_role("navigation").get_by_role("button", name=re.compile("Project Aster")).click()
    expect(unanswered_card.get_by_text("Respondida en reintento.", exact=True)).to_be_visible()
    unanswered_card.get_by_role("button", name="Ver respuesta", exact=True).click()
    expect(retry_card).to_be_focused()
    assert page.evaluate(asks_count) == 0
    check(results, "Reopening preserves the addressed automatic attempt and retry link", start)

    start = perf_counter()
    button("button", name="Revisar y entregar", exact=True).click()
    button("button", name="Preparar entrega", exact=True).click()
    expect(page.locator(".export-rendered")).to_be_visible()
    button("button", name="Ver Markdown", exact=True).click()
    for label, sample in (
        ("Transcripción", '<a id="segment-turn-04">'),
        ("Acta", "Retención de 90 días pendiente [Fuente](transcripcion.md#segment-turn-19)"),
        ("Tickets", "### Acceptance criteria"),
        ("Brief", "Retención de 30 días aprobada [Fuente](transcripcion.md#segment-turn-04)"),
    ):
        page.get_by_role("dialog", name="Entregables de la reunión").get_by_role("tab", name=label, exact=True).click()
        expect(page.locator(".export-preview")).to_contain_text(sample)
    button("button", name="Guardar los cuatro").click()
    expect(page.get_by_text("Se guardaron 4 archivos.", exact=True)).to_be_visible()
    button("button", name="Mostrar en Finder").click()
    page.get_by_role("dialog", name="Entregables de la reunión").get_by_role("button", name="Cerrar", exact=True).click()
    check(results, "History reopening and four export previews/save", start)

    start = perf_counter()
    button("button", name="Reuniones", exact=True).click()
    button("button", name="Nueva reunión").click()
    page.get_by_label("Nombre").fill("Entrevista ficticia")
    button("radio", name=re.compile("Entrevista")).check()
    page.evaluate("fixture.setSetupPdf('/tmp/empty.pdf')")
    button("button", name="Añadir PDF").click()
    expect(page.get_by_text("empty.pdf", exact=True)).to_be_visible()
    button("button", name="Continuar").click()
    button("button", name="Crear reunión").click()
    expect(button("dialog").get_by_role("alert")).to_have_text("El PDF «empty.pdf» no contiene texto que se pueda indexar.")
    assert page.evaluate("fixture.calls.every(({name}) => name !== 'wb_create_meeting')")
    expect(page.get_by_label("Nombre")).to_have_value("Entrevista ficticia")
    button("button", name="Retirar empty.pdf").click()
    check(results, "Empty PDF returns to setup and keeps meeting uncreated", start)
    start = perf_counter()
    button("button", name="Continuar").click()
    button("button", name="Crear reunión").click()
    expect(button("heading", name="Entrevista ficticia")).to_be_visible()
    page.get_by_label("Buscar en la reunión").fill("OCR-74")
    expect(page.get_by_text("Sin resultados para esta búsqueda.")).to_be_visible()
    page.wait_for_function("fixture.calls.some(({name,args}) => name === 'wb_search' && args.meetingId === 'meeting-2')")
    expect(page.get_by_text("Sin resultados para esta búsqueda.")).to_be_visible()
    check(results, "Different profile cannot see authorized meeting documents", start)
    capture("whisperbuddy-ui.png")

    for language, label in (("es", "Solo español"), ("en", "Solo inglés")):
        start = perf_counter()
        title = f"Sesión de prueba · {label}"
        button("button", name="Reuniones", exact=True).click()
        button("button", name="Nueva reunión").click()
        page.get_by_label("Nombre").fill(title)
        button("button", name="Continuar").click()
        expect(language_choice).to_have_value("auto")
        expect(capture_model).to_have_value("parakeet-ultra")
        language_choice.select_option(language)
        expect(capture_model).to_have_value("whisper-turbo")
        expect(capture_model).to_be_enabled()
        expect_model_recommendation(capture_model, "Whisper Turbo")
        capture_model.select_option("parakeet-ultra")
        expect(page.get_by_text("Parakeet Ultra detectará el idioma automáticamente.", exact=True)).to_be_visible()
        expect(page.get_by_text("Disponible sin conexión", exact=True)).not_to_be_attached()
        expect(button("button", name="Descargar modelo", exact=True)).not_to_be_visible()
        capture(f"whisperbuddy-ui-setup-language-{language}-simulated.png")
        button("button", name="Crear reunión").click()
        expect(button("heading", name=title)).to_be_visible()
        created = page.evaluate("fixture.calls.filter(({name}) => name === 'wb_create_meeting').at(-1).args")
        assert created["title"] == title and created["language"] == language

        page.reload(wait_until="networkidle")
        page.get_by_role("navigation", name="Sesiones guardadas").get_by_role("button", name=re.compile(title)).click()
        expect(page.get_by_text("Parakeet Ultra · Español e inglés", exact=True)).to_be_visible()
        button("button", name="Ajustes", exact=True).click()
        settings = button("dialog", name="Ajustes")
        settings.get_by_role("tab", name="Transcripción", exact=True).click()
        expect_model_recommendation(settings.get_by_label("Modelo de transcripción"), "Whisper Turbo")
        expect(settings.get_by_label("Modelo de transcripción")).to_have_value("parakeet-ultra")
        settings.get_by_role("button", name="Cerrar").click()
        button("button", name="Iniciar captura").click()
        expect_live_tracks()
        started = page.evaluate("fixture.calls.find(({name}) => name === 'wb_start_capture').args")
        assert started["options"]["model"] == "parakeet-ultra"
        stored_language = page.evaluate(
            "(id) => fixture.state.meetings.find((meeting) => meeting.id === id).language",
            started["meetingId"],
        )
        assert stored_language == language
        check(results, f"{label}: recommends Whisper Turbo and preserves Parakeet Ultra after reload", start)
        if language == "en":
            question_field = page.get_by_label("Pregunta para el asistente")
            page.evaluate("fixture.emit({tag:'intro',isFinal:true})")
            expect(page.locator("#segment-turn-01")).to_contain_text("Good morning, Lucía")
            question_field.fill("Pregunta de teclado sin atajo global")
            before = page.evaluate(asks_count)
            question_field.press("Meta+Enter")
            expect(page.get_by_role("status").filter(has_text="Aún no hay intervenciones remotas.")).to_be_visible()
            assert page.evaluate(asks_count) == before
            page.locator("#segment-turn-01 .turn-action").first.click()
            page.wait_for_function(f"{asks_count} === {before + 1}")
            assert page.evaluate(f"{last_ask}.focusSegmentId") == "turn-01"
            page.evaluate("fixture.play({from:21,to:21})")
            expect(page.locator("#segment-turn-02")).to_contain_text("Buenos días")
            question_field.press("Meta+Enter")
            page.wait_for_function(f"{asks_count} === {before + 2}")
            assert page.evaluate(f"{last_ask}.focusSegmentId") == "turn-02"
            expect(question_field).to_have_value("Pregunta de teclado sin atajo global")
            begin = perf_counter()
            picker_before = page.evaluate(picker_count)
            question_field.press("Meta+Shift+Enter")
            expect(screenshot_preview).to_be_visible()
            assert page.evaluate(picker_count) == picker_before + 1
            assert page.evaluate(attached_count) == 0
            button("button", name="Descartar", exact=True).click()
            expect(question_field).to_have_value("Pregunta de teclado sin atajo global")
            check(results, "Local capture shortcut remains available when global registration fails", begin)
        button("button", name="Terminar").click()
        button("button", name="Confirmar fin").click()
        expect(button("button", name="Terminar")).not_to_be_visible()
        picker_before = page.evaluate(picker_count)
        page.evaluate("fixture.screenshotShortcut()")
        assert page.evaluate(picker_count) == picker_before, "Ended meetings must ignore a delayed native event"

    for choice, label, engine, model_id in (
        ("whisper-turbo", "Whisper Turbo", "whisper_cpp", "large-v3-turbo-q5_0"),
        ("parakeet-ultra", "Parakeet Ultra", "parakeet_tdt", "parakeet-ultra-int8"),
    ):
        start = perf_counter()
        title = f"Sesión de prueba · {label}"
        page.evaluate("modelId => fixture.setModelDownloaded(modelId, false)", model_id)
        page.reload(wait_until="networkidle")
        button("button", name="Nueva reunión").click()
        page.get_by_label("Nombre").fill(title)
        button("button", name="Continuar").click()
        language_choice.select_option("es")
        capture_model.select_option(choice)
        expect(button("button", name="Descargar modelo", exact=True)).to_be_visible()
        expect(page.locator(".setup-language-warning")).to_have_count(1 if choice == "parakeet-ultra" else 0)
        button("button", name="Descargar modelo", exact=True).click()
        expect(page.get_by_text("Disponible sin conexión", exact=True)).not_to_be_attached()
        expect(button("button", name="Descargar modelo", exact=True)).not_to_be_visible()
        model_request = page.evaluate("fixture.calls.find(({name}) => name === 'download_local_stt_model').args")
        assert model_request == {"engine": engine, "modelId": model_id}
        button("button", name="Crear reunión").click()
        effective = "Solo español" if choice == "whisper-turbo" else "Español e inglés"
        expect(page.get_by_text(f"{label} · {effective}", exact=True)).to_be_visible()
        page.reload(wait_until="networkidle")
        page.get_by_role("navigation", name="Sesiones guardadas").get_by_role("button", name=re.compile(title)).click()
        button("button", name="Iniciar captura").click()
        expect_live_tracks()
        assert page.evaluate("fixture.calls.find(({name}) => name === 'wb_start_capture').args.options.model") == choice
        button("button", name="Terminar").click()
        button("button", name="Confirmar fin").click()
        expect(button("button", name="Terminar")).not_to_be_visible()
        check(results, f"Explicit {label} survives reload, downloads and opens both tracks", start)

    assert not errors, errors


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("schedule", type=Path, help="schedule.json from whisperbuddy-call-fixture.py")
    parser.add_argument("--url", default="http://127.0.0.1:5173")
    parser.add_argument("--artifacts", type=Path)
    args = parser.parse_args()
    manifest = json.loads(args.schedule.read_text())
    assert 45 * 60 <= manifest["duration_seconds"] <= 60 * 60
    results = []
    started = perf_counter()
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="chrome", headless=True)
        try:
            check_whisperdev_credit(browser, args.url, args.artifacts, results)
            check_mac_window_and_recovery(browser, args.url, args.artifacts, results)
            check_ui_languages(browser, manifest, args.url, args.artifacts, results)
            check_live_capture_context(browser, manifest, args.url, args.artifacts, results)
            check_audio_preferences(browser, manifest, args.url, results)
            check_retired_model_preferences(browser, manifest, args.url, results)
            check_response_length_preferences(browser, manifest, args.url, results)
            check_gemini_permission(browser, manifest, args.url, results)
            check_default_and_library(browser, args.url, results)
            check_private_notes(browser, args.url, args.artifacts, results)
            check_notes_model(browser, args.url, args.artifacts, results)
            check_meeting_provider_policy(browser, manifest, args.url, results)
            check_local_gemini_storage(browser, manifest, args.url, results)
            check_calendar_permissions(browser, manifest, args.url, results)
            check_mixed_scale_window(browser, args.url, results)
            check_delivery_geometry(browser, args.url, results)
            run(browser.new_page(locale="es-ES", viewport={"width": 1280, "height": 900}), manifest, args.url, args.artifacts, results)
        finally:
            browser.close()
    check(results, "Simulated Tauri / real Chromium UI", started)
    if args.artifacts:
        evidence = {
            "environment": "real Chromium / simulated Tauri IPC",
            "virtual_duration_seconds": manifest["duration_seconds"],
            "turns": len(manifest["turns"]),
            "results": results,
        }
        (args.artifacts / "whisperbuddy-ui.json").write_text(
            json.dumps(evidence, indent=2) + "\n", encoding="utf-8"
        )
