import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { FileText, Plus, X } from "lucide-react";
import { commands, type Document, type Profile } from "./api";
import { useI18n } from "./i18n";
import { toggleDraftDocument, type DraftDocument, type SessionDraft } from "./setupPolicy";

export function useProfileDocuments(profile: Profile) {
  const [snapshot, setSnapshot] = useState<{ profile: Profile; files?: Document[]; error?: string }>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let active = true;
    commands.profileDocuments(profile).then(files => {
      if (active) setSnapshot({ profile, files });
    }).catch(error => {
      if (active) setSnapshot({ profile, error: String(error) });
    });
    return () => { active = false; };
  }, [profile, attempt]);
  // Never render another profile's documents, even for one frame during a slow lookup.
  return {
    ...(snapshot?.profile === profile ? snapshot : undefined),
    retry: () => { setSnapshot(undefined); setAttempt(value => value + 1); },
  };
}

export function SetupDocuments({ draft, documents, onChange, onChoosePdf, busy, loading, error, retry }: {
  draft: SessionDraft;
  documents: DraftDocument[];
  onChange: (draft: SessionDraft) => void;
  onChoosePdf: () => void;
  busy: boolean;
  loading: boolean;
  error?: string;
  retry: () => void;
}) {
  const { t } = useI18n();
  const addPdf = useRef<HTMLButtonElement>(null);
  const lastRow = useRef<HTMLLIElement>(null);
  const filesBeforePicker = useRef<number>();
  const included = documents.filter(doc => doc.included);
  const grants = included.filter(doc => doc.allowed).length;
  const counts = new Map<string, number>();
  for (const { name } of documents) {
    const key = name.normalize();
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  // Distinguish same-name documents without exposing their directories. Keys still identify grants.
  const seen = new Map<string, number>();
  const labels = documents.map(({ name }) => {
    const key = name.normalize();
    const total = counts.get(key) ?? 1;
    if (total === 1) return name;
    const position = (seen.get(key) ?? 0) + 1;
    seen.set(key, position);
    return t(`${name} (${position} de ${total})`, `${name} (${position} of ${total})`);
  });
  useLayoutEffect(() => {
    if (busy || filesBeforePicker.current === undefined) return;
    const added = draft.pdfPaths.length > filesBeforePicker.current;
    filesBeforePicker.current = undefined;
    const button = addPdf.current;
    const row = lastRow.current;
    if (added && row) {
      row.scrollIntoView({ block: "nearest" });
      // Long lists can put the opener above the viewport. Keep keyboard focus in sight.
      const viewport = row.closest(".session-setup-scroll");
      if (button && viewport && button.getBoundingClientRect().top < viewport.getBoundingClientRect().top) {
        row.focus({ preventScroll: true });
        return;
      }
    }
    button?.focus({ preventScroll: true });
  }, [busy, draft.pdfPaths]);
  return <section className="session-documents" aria-labelledby="session-pdf-label">
    <div className="setup-document-header">
      <h3 id="session-pdf-label">{t("Documentos PDF", "PDF documents")}</h3>
      <button className="session-add-pdf" disabled={busy} ref={addPdf} type="button" onClick={() => { filesBeforePicker.current = draft.pdfPaths.length; onChoosePdf(); }}>
        <Plus size={16} aria-hidden="true" /> {t("Añadir PDF", "Add PDF")}
      </button>
    </div>
    {loading && <p className="muted-text" role="status">{t("Consultando PDF del perfil…", "Checking profile PDFs…")}</p>}
    {error && <div className="local-source-feedback">
      <p className="warning" role="alert">{t("No se pudieron consultar los PDF del perfil.", "Could not load profile PDFs.")} {error}</p>
      <button type="button" onClick={retry}>{t("Reintentar", "Retry")}</button>
    </div>}
    {documents.length > 0 && <>
      <p className="setup-pdf-status" role="status" aria-atomic="true">
        {!included.length ? t("Ningún PDF incluido", "No PDFs included") : grants
          ? t(`Gemini tiene permiso para ${grants} de ${included.length} PDF`, `PDFs authorized for Gemini · ${grants} of ${included.length}`)
          : t("Sin permiso para Gemini", "No Gemini access")}
      </p>
      <p id="setup-pdf-scope" className="setup-pdf-scope">
        {t("El permiso dura esta sesión. Gemini puede recibir extractos, el nombre del archivo y el número de página.",
          "If you allow it, Gemini can receive excerpts, the file name and the page number for this session only.")}
      </p>
    </>}
    {documents.length > 0 && <ul className="session-document-list">
      {documents.map((doc, index) => <li key={`${doc.kind}:${doc.key}`} ref={index === documents.length - 1 ? lastRow : undefined}
        className="setup-document" data-included={doc.included} tabIndex={-1}>
        <div className="setup-document-name">
          <FileText aria-hidden="true" size={16} />
          <span>{labels[index]}</span>
          <small>{doc.kind === "profile" ? t("Del perfil", "From profile") : doc.kind === "copy"
            ? t("Copia anterior", "Previous copy") : t("Esta sesión", "This session")}</small>
          {doc.kind !== "profile" && <button className="icon-button" type="button" aria-label={t(`Retirar ${labels[index]}`, `Remove ${labels[index]}`)}
            onClick={() => { addPdf.current?.focus(); onChange(toggleDraftDocument(draft, doc, "include", false)); }}>
            <X size={15} aria-hidden="true" />
          </button>}
        </div>
        <div className="setup-document-permissions">
          {doc.kind === "profile" && <label className="local-source-consent">
            <input type="checkbox" checked={doc.included} aria-label={t(`Incluir ${labels[index]} en esta sesión`, `Include ${labels[index]} in this session`)}
              onChange={event => onChange(toggleDraftDocument(draft, doc, "include", event.target.checked))} />
            {t("Incluir en la sesión", "Include in session")}
          </label>}
          {doc.included && <label className="local-source-consent">
            <input type="checkbox" checked={doc.allowed} aria-describedby="setup-pdf-scope"
              aria-label={t(`Permitir extractos de ${labels[index]} para Gemini en esta sesión`, `Allow Gemini to use excerpts from ${labels[index]} in this session`)}
              onChange={event => onChange(toggleDraftDocument(draft, doc, "allow", event.target.checked))} />
            {t("Permitir extractos a Gemini", "Allow excerpts for Gemini")}
          </label>}
        </div>
      </li>)}
    </ul>}
  </section>;
}
