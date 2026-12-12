import { useEffect, useRef, useState } from "react";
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
  const restore = useRef(false);
  useEffect(() => {
    if (!busy && restore.current) {
      restore.current = false;
      addPdf.current?.focus({ preventScroll: true });
    }
  }, [busy]);
  return <section className="session-documents" aria-labelledby="session-pdf-label">
    <div className="setup-document-header">
      <h3 id="session-pdf-label">{t("Documentos PDF", "PDF documents")}</h3>
      <button className="session-add-pdf" ref={addPdf} type="button" onClick={() => { restore.current = true; onChoosePdf(); }}>
        <Plus size={16} aria-hidden="true" /> {t("Añadir PDF", "Add PDF")}
      </button>
    </div>
    {loading && <p className="muted-text" role="status">{t("Consultando PDF del perfil…", "Checking profile PDFs…")}</p>}
    {error && <div className="local-source-feedback">
      <p className="warning" role="alert">{t("No se pudieron consultar los PDF del perfil.", "Could not load profile PDFs.")} {error}</p>
      <button type="button" onClick={retry}>{t("Reintentar", "Retry")}</button>
    </div>}
    {documents.length > 0 && <ul className="session-document-list">
      {documents.map(doc => <li key={`${doc.kind}:${doc.key}`} className="setup-document">
        <div className="setup-document-name">
          <FileText aria-hidden="true" size={16} />
          <span title={doc.kind === "file" ? doc.key : undefined}>{doc.name}</span>
          <small>{doc.kind === "profile" ? t("Del perfil", "From profile") : doc.kind === "copy"
            ? t("Copia anterior", "Previous copy") : t("Esta sesión", "This session")}</small>
          {doc.kind !== "profile" && <button className="icon-button" type="button" aria-label={t(`Retirar ${doc.name}`, `Remove ${doc.name}`)}
            onClick={() => { addPdf.current?.focus(); onChange(toggleDraftDocument(draft, doc, "include", false)); }}>
            <X size={15} aria-hidden="true" />
          </button>}
        </div>
        <div className="setup-document-permissions">
          {doc.kind === "profile" && <label className="local-source-consent">
            <input type="checkbox" checked={doc.included} aria-label={t(`Incluir ${doc.name} en esta sesión`, `Include ${doc.name} in this session`)}
              onChange={event => onChange(toggleDraftDocument(draft, doc, "include", event.target.checked))} />
            {t("Incluir en esta sesión", "Include in this session")}
          </label>}
          {doc.included && <label className="local-source-consent">
            <input type="checkbox" checked={doc.allowed}
              aria-label={t(`Permitir extractos de ${doc.name} para Gemini en esta sesión`, `Allow Gemini to use excerpts from ${doc.name} in this session`)}
              onChange={event => onChange(toggleDraftDocument(draft, doc, "allow", event.target.checked))} />
            {t("Permitir extractos a Gemini en esta sesión", "Allow Gemini excerpts in this session")}
          </label>}
        </div>
      </li>)}
    </ul>}
  </section>;
}
