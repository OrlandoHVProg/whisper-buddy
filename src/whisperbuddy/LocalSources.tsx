import { useEffect, useId, useRef, useState, type Ref } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { FileText, FolderOpen, GitBranch, RotateCw, X } from "lucide-react";
import { commands, type LocalSource, type LocalSourceKind, type Profile, type Provider, type UndecidedSource } from "./api";
import { Modal } from "./Dialog";
import { useI18n, type Translate } from "./i18n";
import { withSelection } from "./setupPolicy";

export interface DraftLocalSource {
  kind: LocalSourceKind;
  path: string;
  scope: "meeting" | "profile";
  allowGemini: boolean;
  wholeFiles: boolean;
  /** What the previous session allowed. It is applied only if the person asks for it. */
  previously?: CloudAccess;
}

export type CloudAccess = Pick<LocalSource, "allowGemini" | "wholeFiles">;
export const localOnly: CloudAccess = { allowGemini: false, wholeFiles: false };

type IndexStatus = Partial<Pick<LocalSource, "files" | "updatedAt" | "indexing" | "error">>;
type SourceAccess = Pick<LocalSource, "kind" | "path" | "allowGemini"> & IndexStatus;

const awaitingIndex = (source: IndexStatus) => source.indexing || (!source.files && !source.updatedAt && !source.error);

export function countLocalSources(sources: readonly SourceAccess[]) {
  return new Set(sources.map(({ kind, path }) => `${kind}:${path}`)).size;
}

export function localSourceAvailability(sources: readonly SourceAccess[] | undefined, provider: Provider, { preparing = false, error = false } = {}, t: Translate = (es) => es) {
  if (error) return t("Estado de fuentes locales no disponible", "Local source status unavailable");
  if (!sources) return t("Consultando fuentes locales…", "Checking local sources…");
  if (!sources.length) return t("Sin fuentes locales", "No local sources");

  const cloud = provider === "gemini_flash" || provider === "gemini_live";
  const name = cloud ? "Gemini" : provider === "ollama" ? "Ollama" : t("el simulador", "the simulator");
  const linked = countLocalSources(sources);
  const eligible = countLocalSources(sources.filter((source) => (!cloud || source.allowGemini) && (preparing || Boolean(source.files))));
  const permission = preparing && cloud ? t("con permiso", "authorized") : t(eligible === 1 ? "disponible" : "disponibles", "available");
  const indexing = !preparing && sources.some(awaitingIndex) ? t(" · Indexando…", " · Indexing…") : "";
  const linkedLabel = linked === 1 ? t("fuente enlazada", "linked source") : t("fuentes enlazadas", "linked sources");
  return t(`${linked} ${linkedLabel} · ${eligible} ${permission} para ${name}${indexing}`,
    `${linked} ${linkedLabel} · ${eligible} ${permission} for ${name}${indexing}`);
}

type RepoHint = { path: string; label: string };
const sourceChoices = [
  { kind: "obsidian", directory: false, title: ["Añadir nota Markdown", "Add Markdown note"], icon: FileText },
  { kind: "obsidian", directory: true, title: ["Añadir carpeta de notas Markdown", "Add Markdown folder"], icon: FolderOpen },
  { kind: "git", directory: true, title: ["Añadir repositorio Git", "Add Git repository"], icon: GitBranch },
] as const;

export const localSourceName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;
const errorText = (error: unknown) => error instanceof Error ? error.message : String(error);

function SourcePicker({ disabled, onPick }: { disabled: boolean; onPick: (kind: LocalSourceKind, path: string) => Promise<void> }) {
  const { t } = useI18n();
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const trigger = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (!disabled && !working && trigger.current) {
      trigger.current.focus({ preventScroll: true });
      trigger.current = null;
    }
  }, [disabled, working]);

  async function pick(choice: typeof sourceChoices[number], button: HTMLButtonElement) {
    trigger.current = button;
    setWorking(true);
    setError("");
    try {
      const path = await open({ title: t(choice.title[0], choice.title[1]), directory: choice.directory,
        filters: choice.directory ? undefined : [{ name: "Markdown", extensions: ["md"] }] });
      // The setup may have been closed or switched to a different profile.
      if (typeof path === "string" && button.isConnected) await onPick(choice.kind, path);
    } catch (error) {
      setError(errorText(error));
    } finally {
      setWorking(false);
    }
  }

  return <>
    <div className="local-source-actions source-picker-actions">{sourceChoices.map((choice) => <button key={`${choice.kind}:${choice.directory}`} type="button" disabled={disabled || working} onClick={(event) => void pick(choice, event.currentTarget)}>
      <choice.icon size={15} aria-hidden="true" /> {t(choice.title[0], choice.title[1])}
    </button>)}</div>
    {error && <p className="warning" role="alert">{error}</p>}
  </>;
}

function ScopeSelect({ label, value, change }: { label: string; value: DraftLocalSource["scope"]; change: (value: DraftLocalSource["scope"]) => void }) {
  const { t } = useI18n();
  return <select aria-label={label} value={value} onChange={(event) => change(event.target.value === "profile" ? "profile" : "meeting")}>
    <option value="meeting">{t("Solo esta reunión", "This meeting only")}</option>
    <option value="profile">{t("Guardar en el perfil", "Save to this profile")}</option>
  </select>;
}

/** Two steps, so that nobody shares whole files by allowing excerpts. The notes of an interview
 * never go whole with a question: they have their own reading, which sets apart what is private. */
function CloudAccessChoice({ name, kind, profile, access, disabled, change }: { name: string; kind: LocalSourceKind; profile: Profile; access: CloudAccess; disabled?: boolean; change: (access: CloudAccess) => void }) {
  const { t } = useI18n();
  const detail = useId();
  const canSendFiles = kind === "git" || profile !== "interview";
  return <div className="local-source-access">
    <label className="local-source-consent">
      <input type="checkbox" aria-label={t(`Permitir el envío a la nube para ${name}`, `Allow cloud access for ${name}`)} aria-describedby={detail}
        checked={access.allowGemini} disabled={disabled} onChange={(event) => change({ allowGemini: event.target.checked, wholeFiles: false })} />
      {t("Permitir el envío a la nube", "Allow sending to the cloud")}
    </label>
    {access.allowGemini && canSendFiles && <label className="local-source-consent">
      <input type="checkbox" aria-label={t(`Enviar archivos completos de ${name}`, `Send whole files from ${name}`)} aria-describedby={detail}
        checked={access.wholeFiles} disabled={disabled} onChange={(event) => change({ allowGemini: true, wholeFiles: event.target.checked })} />
      {t("Archivos completos", "Whole files")}
    </label>}
    <small id={detail}>{!access.allowGemini ? t("No sale de este Mac.", "It does not leave this Mac.")
      : access.wholeFiles ? t("Gemini puede recibir archivos enteros de esta fuente en cada pregunta, aunque no los menciones.",
        "Gemini may receive entire files from this source with each question, even if you don't mention them.")
      : <>{t("Gemini recibe extractos relacionados con cada pregunta. Un archivo corto puede ir entero.",
        "Gemini gets excerpts related to each question. A short file may go in full.")}
        {canSendFiles && t(" Con «Archivos completos» suele responder mejor y puede recibir archivos enteros de esta fuente en cada pregunta, aunque no los menciones.",
          " With “Whole files” it usually answers better, and it may receive entire files from this source with each question, even if you don't mention them.")}</>}</small>
  </div>;
}

/** Two sources can share files: one folder inside another, or the same one as notes and as a repository. */
const shares = (one: UndecidedSource, other: UndecidedSource) => one.id !== other.id
  && (one.path === other.path || one.path.startsWith(`${other.path}/`) || other.path.startsWith(`${one.path}/`));

/** Asked once about the folders that were linked before whole files had their own permission. */
export function WholeFilesRequest({ sources, close }: { sources: UndecidedSource[]; close: () => void }) {
  const { t } = useI18n();
  const detail = useId();
  const [allowed, setAllowed] = useState<string[]>([]);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const every = allowed.length === sources.length;

  async function save() {
    setError("");
    setSaving(true);
    try {
      await commands.decideWholeFiles(sources.map(({ id }) => ({ id, wholeFiles: allowed.includes(id) })));
      close();
    } catch (error) {
      setError(errorText(error));
      setSaving(false);
    }
  }

  return <Modal title={t("¿Enviar archivos completos a Gemini?", "Send whole files to Gemini?")} className="whole-files-modal" close={close} closeDisabled={saving}>
    <div className="whole-files-detail" id={detail}>
      <p>{t("Gemini recibe hoy extractos de estas fuentes. Con archivos completos, Gemini Flash suele responder mejor sobre tu código y tus notas.",
        "Gemini now gets excerpts from these sources. With whole files, Gemini Flash usually answers better about your code and notes.")}</p>
      <p>{t("Marca solo las que pueda recibir enteras: en cada pregunta pueden salir de este Mac archivos que no menciones. Vale para todas las reuniones en las que ya permitías enviarlas.",
        "Select only the ones it may receive in full: each question can send files from this Mac that you don't mention. It applies to every meeting where you already allowed them.")}</p>
    </div>
    <fieldset className="whole-files-choice" disabled={saving} aria-describedby={detail}
      aria-label={t("Fuentes que pueden enviar archivos completos", "Sources that may send whole files")}>
      {sources.length > 1 && <label className="whole-files-row whole-files-all">
        <input type="checkbox" checked={every} ref={(input) => { if (input) input.indeterminate = allowed.length > 0 && !every; }}
          onChange={() => setAllowed(every ? [] : sources.map(({ id }) => id))} />
        {t("Todas", "All")} ({sources.length})
      </label>}
      <ul>{sources.map((source) => {
        const { id, kind, label, path } = source;
        const KindIcon = kind === "git" ? GitBranch : FileText;
        const open = allowed.includes(id) ? undefined : sources.find((other) => allowed.includes(other.id) && shares(source, other));
        return <li key={id}><label className="whole-files-row">
          <input type="checkbox" checked={allowed.includes(id)} onChange={(event) => setAllowed(withSelection(allowed, id, event.target.checked))} />
          <span><strong><KindIcon size={16} aria-hidden="true" />{label}</strong>
            <small>{kind === "git" ? "Git" : "Markdown"} · {path}</small>
            {open && <small className="warning">{t(`Comparte archivos con «${open.label}», que sí has marcado. Esos podrán ir enteros.`,
              `It shares files with “${open.label}”, which you selected. Those may go in full.`)}</small>}</span>
        </label></li>;
      })}</ul>
    </fieldset>
    <p className="whole-files-detail">{t("Las que no marques siguen como hasta ahora: extractos, y un archivo corto puede ir entero. Podrás cambiarlo en «Fuentes locales», dentro de una reunión.",
      "The ones you leave out stay as they are: excerpts, and a short file may go in full. You can change this in “Local sources”, inside a meeting.")}</p>
    {error && <p className="warning local-source-error" role="alert">{error}</p>}
    <footer className="modal-actions">
      <button type="button" data-dialog-focus disabled={saving} onClick={close}>{t("Decidir más tarde", "Decide later")}</button>
      <button type="button" className="primary" disabled={saving} onClick={() => void save()}>{t("Guardar", "Save")}</button>
    </footer>
  </Modal>;
}

function SourceDetails({ source, index, error }: { source: Pick<LocalSource, "label" | "kind" | "path">; index: string; error?: string | null }) {
  const { t } = useI18n();
  return <details className="local-source-details">
    <summary aria-label={t(`Detalles de ${source.label}`, `Details for ${source.label}`)}>{error ? t("Detalles · error de indexación", "Details · indexing error") : t("Detalles", "Details")}</summary>
    <small>{source.kind === "git" ? "Git" : "Markdown"} · {source.path}</small>
    <small>{index}</small>
    {error && <small className="warning">{error}</small>}
  </details>;
}

function LinkedSource({ source, showPermission = false }: { source: LocalSource; showPermission?: boolean }) {
  const { t } = useI18n();
  const KindIcon = source.kind === "git" ? GitBranch : FileText;
  const scope = source.scope.kind === "profile" ? t("Perfil", "Profile") : source.scope.kind === "project" ? t("Proyecto", "Project") : t("Esta reunión", "This meeting");
  const index = source.indexing ? t("Indexando…", "Indexing…") : source.error ? t("Error de indexación", "Indexing error") : source.updatedAt
    ? `${source.files} ${source.files === 1 ? t("archivo", "file") : t("archivos", "files")}` : t("Pendiente de indexar", "Waiting to be indexed");
  return <div className="local-source-name">
    <strong><KindIcon size={16} aria-hidden="true" />{source.label}</strong>
    <div className="local-source-status">
      <small>{scope}</small>
      {showPermission && <small>{source.wholeFiles ? t("Envío de archivos completos permitido", "Whole files allowed in the cloud")
        : source.allowGemini ? t("Envío a la nube permitido", "Cloud access allowed") : t("Solo local", "Local only")}</small>}
    </div>
    <SourceDetails source={source} index={index} error={source.error} />
  </div>;
}

function RepoSuggestion({ hint, disabled, onAdd }: { hint?: RepoHint; disabled?: boolean; onAdd: (hint: RepoHint) => void }) {
  const { t } = useI18n();
  if (!hint) return null;
  return <div className="local-source-hint"><span>{t("Repositorio indicado en la nota", "Repository referenced in the note")} <strong title={hint.path}>{hint.label}</strong></span>
    <button type="button" disabled={disabled} onClick={() => onAdd(hint)}><GitBranch size={15} aria-hidden="true" /> {t("Autorizar repositorio", "Authorize repository")}</button>
  </div>;
}

async function relatedRepo(kind: LocalSourceKind, path: string) {
  if (kind !== "obsidian" || !path.toLowerCase().endsWith(".md")) return undefined;
  return (await commands.suggestRepo(path).catch(() => null)) ?? undefined;
}

export function useProfileLocalSources(profile: Profile) {
  const [snapshot, setSnapshot] = useState<{ profile: Profile; sources?: LocalSource[]; error?: string }>();
  const [profileRetry, setProfileRetry] = useState(0);

  useEffect(() => {
    let current = true;
    let timer: number | undefined;

    async function load() {
      try {
        const sources = await commands.localSources({ profile });
        if (!current) return;
        setSnapshot({ profile, sources });
        if (sources.some(awaitingIndex)) timer = window.setTimeout(() => void load(), 900);
      } catch (error) {
        if (current) setSnapshot({ profile, error: errorText(error) });
      }
    }

    void load();
    return () => { current = false; window.clearTimeout(timer); };
  }, [profile, profileRetry]);

  const result = snapshot?.profile === profile ? snapshot : undefined;
  return { inherited: result?.sources, profileError: result?.error, retryProfile: () => {
    setSnapshot(undefined);
    setProfileRetry((previous) => previous + 1);
  } };
}

export function SetupLocalSources({ profile, sources, inherited, profileError, retryProfile, availability, expanded, onExpand, summaryRef, onChange, included, onInclude }: {
  profile: Profile;
  sources: DraftLocalSource[];
  inherited?: LocalSource[];
  included?: string[];
  onInclude: (ids: string[]) => void;
  profileError?: string;
  retryProfile: () => void;
  availability: string;
  expanded: boolean;
  onExpand: (expanded: boolean) => void;
  summaryRef: Ref<HTMLElement>;
  onChange: (sources: DraftLocalSource[]) => void;
}) {
  const { t } = useI18n();
  const [hint, setHint] = useState<RepoHint>();

  const add = (kind: LocalSourceKind, path: string) => {
    if (!sources.some((source) => source.kind === kind && source.path === path)) {
      onChange([...sources, { kind, path, scope: "meeting", ...localOnly }]);
    }
  };
  const change = (target: DraftLocalSource, update: Partial<DraftLocalSource>) => onChange(sources.map((source) => source === target ? { ...source, ...update } : source));

  const count = countLocalSources([...sources, ...(inherited ?? []).filter(source => included?.includes(source.id))]);
  const previousPermissions = sources.filter(({ previously, scope }) => previously?.allowGemini && scope === "meeting");
  const restored = ({ allowGemini, wholeFiles, previously }: DraftLocalSource) =>
    allowGemini && (wholeFiles || !previously?.wholeFiles);
  return <details className="local-sources-setup" open={expanded} onToggle={(event) => onExpand(event.currentTarget.open)}>
    <summary ref={summaryRef}>{t("Fuentes locales", "Local sources")} {count > 0 && <span>{count}</span>}</summary>
    <div className="local-sources-body">
      {!profileError && <p className="muted-text" role="status">{availability}</p>}
      {profileError && <div className="local-source-feedback">
        <p className="warning" role="alert">{t("No se pudieron consultar las fuentes del perfil.", "Could not load profile sources.")} {profileError}</p>
        <button type="button" onClick={retryProfile}>{t("Reintentar", "Retry")}</button>
      </div>}
      {!!inherited?.length && <ul className="local-source-list" aria-label={t("Fuentes del perfil", "Profile sources")}>
        {inherited.map((source) => <li className="local-source local-source-inherited" key={source.id}>
          <LinkedSource source={source} showPermission={included?.includes(source.id)} />
          <label className="local-source-consent">
            <input type="checkbox" checked={!!included?.includes(source.id)}
              aria-label={t(`Incluir ${source.label} en esta sesión`, `Include ${source.label} in this session`)}
              onChange={event => onInclude(withSelection(included, source.id, event.target.checked))} />
            {t("Incluir en esta sesión", "Include in this session")}
          </label>
        </li>)}
      </ul>}
      {previousPermissions.length > 0 && <div className="local-source-actions">
        <button type="button" disabled={previousPermissions.every(restored)} onClick={() => onChange(sources.map((source) => previousPermissions.includes(source)
          ? { ...source, ...source.previously } : source))}>{t("Aplicar permisos de la sesión anterior", "Apply permissions from the previous session")}</button>
      </div>}
      <SourcePicker disabled={false} onPick={async (kind, path) => {
        add(kind, path);
        setHint(await relatedRepo(kind, path));
      }} />
      <RepoSuggestion hint={hint} onAdd={({ path }) => { add("git", path); setHint(undefined); }} />
      {!!sources.length && <ul className="local-source-list">{sources.map((source) => {
        const name = localSourceName(source.path);
        const Icon = source.kind === "git" ? GitBranch : FileText;
        return <li className="local-source" key={`${source.kind}:${source.path}`}>
          <div className="local-source-name"><strong><Icon size={16} aria-hidden="true" />{name}</strong>
            {source.previously?.allowGemini && source.scope === "meeting" && <small>{source.previously.wholeFiles
              ? t("Envío de archivos completos permitido en la sesión anterior", "Whole files allowed in the cloud in the previous session")
              : t("Envío a la nube permitido en la sesión anterior", "Cloud access allowed in the previous session")}</small>}
            <SourceDetails source={{ ...source, label: name }} index={t("Se indexará al crear la reunión", "Indexed when the meeting is created")} />
          </div>
          <div className="local-source-actions">
            <ScopeSelect label={t(`Alcance de ${name}`, `Scope for ${name}`)} value={source.scope} change={(scope) => change(source, { scope, ...localOnly })} />
            <CloudAccessChoice name={name} kind={source.kind} profile={profile} access={source} change={(access) => change(source, access)} />
            <button className="icon-button" type="button" aria-label={t(`Retirar ${name}`, `Remove ${name}`)} onClick={() => onChange(sources.filter((item) => item !== source))}><X size={16} aria-hidden="true" /></button>
          </div>
          {source.scope === "profile" && <small className="muted-text">{source.allowGemini
            ? t("Se incluirá en esta sesión, también para Gemini. En las nuevas del perfil podrás elegirla.", "This session will include it, also for Gemini. You can choose it in new ones with this profile.")
            : t("Se incluirá en esta sesión. En las nuevas del perfil podrás elegirla.", "This session will include it. You can choose it in new ones with this profile.")}</small>}
        </li>;
      })}</ul>}
    </div>
  </details>;
}

export function useMeetingLocalSources(meetingId: string | undefined, revision: number, watch: boolean) {
  const [snapshot, setSnapshot] = useState<{ meetingId: string; sources?: LocalSource[]; listError?: string }>();

  useEffect(() => {
    if (!meetingId) return;
    const scope = { meetingId };
    let current = true;
    let timer: number | undefined;
    let indexing = false;

    async function load() {
      let delay = 3000;
      try {
        const sources = await commands.localSources(scope);
        if (!current) return;
        setSnapshot({ ...scope, sources });
        indexing = sources.some(awaitingIndex);
        if (indexing) delay = 900;
      } catch (error) {
        if (!current) return;
        setSnapshot((previous) => ({
          ...scope,
          sources: previous?.meetingId === scope.meetingId ? previous.sources : undefined,
          listError: errorText(error),
        }));
      }
      if (watch || indexing) timer = window.setTimeout(() => void load(), delay);
    }

    void load();
    return () => { current = false; window.clearTimeout(timer); };
  }, [meetingId, revision, watch]);

  const result = snapshot?.meetingId === meetingId ? snapshot : undefined;
  return { sources: result?.sources, listError: result?.listError };
}

export function MeetingLocalSources({ meetingId, profile, provider, sources, listError, onChange, onRetry }: {
  meetingId: string;
  profile: Profile;
  provider: Provider;
  sources?: LocalSource[];
  listError?: string;
  onChange: () => void;
  onRetry: () => void;
}) {
  const { t } = useI18n();
  const [scope, setScope] = useState<DraftLocalSource["scope"]>("meeting");
  const [pending, setPending] = useState("");
  const [error, setError] = useState("");
  const [hint, setHint] = useState<RepoHint>();
  /** A profile source that this session had left out, back with the permissions of the profile. */
  const [returned, setReturned] = useState<LocalSource>();
  const [unlinkTarget, setUnlinkTarget] = useState<LocalSource>();
  const unlinkTrigger = useRef<HTMLButtonElement | null>(null);
  const controls = useRef<HTMLFieldSetElement>(null);
  const focusControlsAfterUnlink = useRef(false);

  useEffect(() => {
    if (!pending && focusControlsAfterUnlink.current) {
      focusControlsAfterUnlink.current = false;
      controls.current?.querySelector("select")?.focus({ preventScroll: true });
    }
  }, [pending]);

  async function mutate(message: string, action: () => Promise<unknown>) {
    setError("");
    setReturned(undefined);
    setPending(message);
    try {
      await action();
      onChange();
    } catch (error) {
      setError(errorText(error));
    } finally {
      setPending("");
    }
  }

  async function add(kind: LocalSourceKind, path: string) {
    await mutate(t("Vinculando fuente…", "Linking source…"), async () => {
      const linked = await commands.linkLocalSource({ kind, path, ...localOnly, ...(scope === "meeting" ? { meetingId } : { profile, currentMeetingId: meetingId }) });
      if (linked.allowGemini) setReturned(linked);
      setHint(await relatedRepo(kind, path));
    });
  }

  function unlink(source: LocalSource) {
    setUnlinkTarget(undefined);
    void mutate(t("Retirando fuente…", "Removing source…"), async () => {
      await commands.unlinkLocalSource(source.id);
      focusControlsAfterUnlink.current = true;
    });
  }

  return <div className="local-sources-body">
    {sources && !listError && <p className="muted-text" role="status">{localSourceAvailability(sources, provider, {}, t)}</p>}
    <fieldset ref={controls} className="local-sources-controls" disabled={Boolean(pending)}>
      <label>{t("Alcance", "Scope")}<ScopeSelect label={t("Alcance de las nuevas fuentes", "Scope for new sources")} value={scope} change={setScope} /></label>
      <SourcePicker disabled={Boolean(pending)} onPick={add} />
      <RepoSuggestion hint={hint} disabled={Boolean(pending)} onAdd={({ path }) => void add("git", path)} />
    </fieldset>
    {pending && <p className="muted-text" role="status">{pending}</p>}
    {returned && <p className="muted-text" role="status">{returned.wholeFiles
      ? t(`«${returned.label}» ya estaba en el perfil y conserva sus permisos: Gemini puede recibir archivos completos.`,
        `“${returned.label}” was already in the profile and keeps its permissions: Gemini may receive whole files.`)
      : t(`«${returned.label}» ya estaba en el perfil y conserva sus permisos: Gemini puede recibir extractos.`,
        `“${returned.label}” was already in the profile and keeps its permissions: Gemini may receive excerpts.`)}</p>}
    {error && <p className="warning local-source-error" role="alert">{error}</p>}
    {listError && <div className="local-source-feedback">
      <p className="warning" role="alert">{t("No se pudieron consultar las fuentes.", "Could not load sources.")} {listError}</p>
      <button type="button" disabled={Boolean(pending)} onClick={onRetry}>{t("Reintentar", "Retry")}</button>
    </div>}
    {sources === undefined ? !listError && <p className="muted-text" role="status">{t("Consultando fuentes…", "Checking sources…")}</p> : !!sources.length &&
      <ul className="local-source-list">{sources.map((source) => <li className="local-source" key={source.id}>
        <LinkedSource source={source} />
        <div className="local-source-actions">
          <CloudAccessChoice name={source.label} kind={source.kind} profile={profile} access={source} disabled={Boolean(pending)} change={(access) => void mutate(t("Guardando permiso…", "Saving permission…"), () => commands.setLocalSourceAccess(source.id, access))} />
          <button type="button" className="icon-button" title={t("Reindexar", "Reindex")} aria-label={t(`Reindexar ${source.label}`, `Reindex ${source.label}`)} disabled={Boolean(pending) || source.indexing} onClick={() => void mutate(t("Reindexando…", "Reindexing…"), () => commands.reindexLocalSource(source.id))}><RotateCw size={16} aria-hidden="true" /></button>
          <button type="button" className="icon-button" title={t("Retirar fuente", "Remove source")} aria-label={t(`Retirar ${source.label}`, `Remove ${source.label}`)} disabled={Boolean(pending)} onClick={(event) => {
            if (source.scope.kind === "meeting") unlink(source);
            else { unlinkTrigger.current = event.currentTarget; setUnlinkTarget(source); }
          }}><X size={16} aria-hidden="true" /></button>
        </div>
      </li>)}</ul>}
    {unlinkTarget && <Modal title={t("Retirar fuente compartida", "Remove shared source")} close={() => setUnlinkTarget(undefined)} restoreFocusTo={unlinkTrigger.current}>
      <p className="muted-text">{t(
        `«${unlinkTarget.label}» dejará de estar disponible en las sesiones del ${unlinkTarget.scope.kind === "profile" ? "perfil" : "proyecto"}.`,
        `“${unlinkTarget.label}” will no longer be available in sessions for this ${unlinkTarget.scope.kind === "profile" ? "profile" : "project"}.`,
      )}</p>
      <footer className="modal-actions">
        <button type="button" data-dialog-focus onClick={() => setUnlinkTarget(undefined)}>{t("Cancelar", "Cancel")}</button>
        <button type="button" className="danger" onClick={() => unlink(unlinkTarget)}>{t("Retirar fuente", "Remove source")}</button>
      </footer>
    </Modal>}
  </div>;
}
