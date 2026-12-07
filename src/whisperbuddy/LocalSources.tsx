import { useEffect, useRef, useState, type Ref } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { FileText, FolderOpen, GitBranch, RotateCw, X } from "lucide-react";
import { commands, type LocalSource, type LocalSourceKind, type Profile, type Provider } from "./api";
import { Modal } from "./Dialog";

export interface DraftLocalSource {
  kind: LocalSourceKind;
  path: string;
  scope: "meeting" | "profile";
  allowGemini: boolean;
  previouslyAllowedGemini?: boolean;
}

type IndexStatus = Partial<Pick<LocalSource, "files" | "updatedAt" | "indexing" | "error">>;
type SourceAccess = Pick<LocalSource, "kind" | "path" | "allowGemini"> & IndexStatus;

const awaitingIndex = (source: IndexStatus) => source.indexing || (!source.files && !source.updatedAt && !source.error);

export function countLocalSources(sources: readonly SourceAccess[]) {
  return new Set(sources.map(({ kind, path }) => `${kind}:${path}`)).size;
}

export function localSourceAvailability(sources: readonly SourceAccess[] | undefined, provider: Provider, { preparing = false, error = false } = {}) {
  if (error) return "Estado de fuentes locales no disponible";
  if (!sources) return "Consultando fuentes locales…";
  if (!sources.length) return "Sin fuentes locales";

  const cloud = provider === "gemini_flash" || provider === "gemini_live";
  const name = cloud ? "Gemini" : provider === "ollama" ? "Ollama" : "el simulador";
  const linked = countLocalSources(sources);
  const eligible = countLocalSources(sources.filter((source) => (!cloud || source.allowGemini) && (preparing || Boolean(source.files))));
  const permission = preparing && cloud ? "con permiso" : eligible === 1 ? "disponible" : "disponibles";
  const indexing = !preparing && sources.some(awaitingIndex) ? " · Indexando…" : "";
  return `${linked} ${linked === 1 ? "fuente enlazada" : "fuentes enlazadas"} · ${eligible} ${permission} para ${name}${indexing}`;
}

type RepoHint = { path: string; label: string };
const sourceChoices = [
  { kind: "obsidian", directory: false, title: "Añadir nota Markdown", icon: FileText },
  { kind: "obsidian", directory: true, title: "Añadir carpeta de notas Markdown", icon: FolderOpen },
  { kind: "git", directory: true, title: "Añadir repositorio Git", icon: GitBranch },
] as const;

export const localSourceName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;
const errorText = (error: unknown) => error instanceof Error ? error.message : String(error);

function SourcePicker({ disabled, onPick }: { disabled: boolean; onPick: (kind: LocalSourceKind, path: string) => Promise<void> }) {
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
      const path = await open({ title: choice.title, directory: choice.directory,
        filters: choice.directory ? undefined : [{ name: "Markdown", extensions: ["md"] }] });
      if (typeof path === "string") await onPick(choice.kind, path);
    } catch (error) {
      setError(errorText(error));
    } finally {
      setWorking(false);
    }
  }

  return <>
    <div className="local-source-actions source-picker-actions">{sourceChoices.map((choice) => <button key={choice.title} type="button" disabled={disabled || working} onClick={(event) => void pick(choice, event.currentTarget)}>
      <choice.icon size={15} aria-hidden="true" /> {choice.title}
    </button>)}</div>
    {error && <p className="warning" role="alert">{error}</p>}
  </>;
}

function ScopeSelect({ label, value, change }: { label: string; value: DraftLocalSource["scope"]; change: (value: DraftLocalSource["scope"]) => void }) {
  return <select aria-label={label} value={value} onChange={(event) => change(event.target.value === "profile" ? "profile" : "meeting")}>
    <option value="meeting">Solo esta reunión</option>
    <option value="profile">Todas las sesiones del perfil</option>
  </select>;
}

function CloudToggle({ name, allowed, disabled, change }: { name: string; allowed: boolean; disabled?: boolean; change: (value: boolean) => void }) {
  return <label className="local-source-consent" title="El proveedor en la nube puede recibir extractos de esta fuente.">
    <input type="checkbox" aria-label={`Permitir el envío a la nube para ${name}`}
      aria-description="El proveedor en la nube puede recibir extractos de esta fuente."
      checked={allowed} disabled={disabled} onChange={(event) => change(event.target.checked)} />
    Permitir el envío a la nube
  </label>;
}

function SourceDetails({ source, index, error }: { source: Pick<LocalSource, "label" | "kind" | "path">; index: string; error?: string | null }) {
  return <details className="local-source-details">
    <summary aria-label={`Detalles de ${source.label}`}>{error ? "Detalles · error de indexación" : "Detalles"}</summary>
    <small>{source.kind === "git" ? "Git" : "Markdown"} · {source.path}</small>
    <small>{index}</small>
    {error && <small className="warning">{error}</small>}
  </details>;
}

function LinkedSource({ source, showPermission = false }: { source: LocalSource; showPermission?: boolean }) {
  const KindIcon = source.kind === "git" ? GitBranch : FileText;
  const scope = source.scope.kind === "profile" ? "Perfil" : source.scope.kind === "project" ? "Proyecto" : "Esta reunión";
  const index = source.indexing ? "Indexando…" : source.error ? "Error de indexación" : source.updatedAt
    ? `${source.files} ${source.files === 1 ? "archivo" : "archivos"}` : "Pendiente de indexar";
  return <div className="local-source-name">
    <strong><KindIcon size={16} aria-hidden="true" />{source.label}</strong>
    <div className="local-source-status">
      <small>{scope}</small>
      {showPermission && <small>{source.allowGemini ? "Envío a la nube permitido" : "Solo local"}</small>}
    </div>
    <SourceDetails source={source} index={index} error={source.error} />
  </div>;
}

function RepoSuggestion({ hint, disabled, onAdd }: { hint?: RepoHint; disabled?: boolean; onAdd: (hint: RepoHint) => void }) {
  if (!hint) return null;
  return <div className="local-source-hint"><span>Repositorio indicado en la nota <strong title={hint.path}>{hint.label}</strong></span>
    <button type="button" disabled={disabled} onClick={() => onAdd(hint)}><GitBranch size={15} aria-hidden="true" /> Autorizar repositorio</button>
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

export function SetupLocalSources({ sources, inherited, profileError, retryProfile, availability, expanded, onExpand, summaryRef, onChange }: {
  sources: DraftLocalSource[];
  inherited?: LocalSource[];
  profileError?: string;
  retryProfile: () => void;
  availability: string;
  expanded: boolean;
  onExpand: (expanded: boolean) => void;
  summaryRef: Ref<HTMLElement>;
  onChange: (sources: DraftLocalSource[]) => void;
}) {
  const [hint, setHint] = useState<RepoHint>();

  const add = (kind: LocalSourceKind, path: string) => {
    if (!sources.some((source) => source.kind === kind && source.path === path)) {
      onChange([...sources, { kind, path, scope: "meeting", allowGemini: false }]);
    }
  };
  const change = (target: DraftLocalSource, update: Partial<DraftLocalSource>) => onChange(sources.map((source) => source === target ? { ...source, ...update } : source));

  const count = countLocalSources([...sources, ...(inherited ?? [])]);
  const previousPermissions = sources.filter(({ previouslyAllowedGemini, scope }) => previouslyAllowedGemini && scope === "meeting");
  return <details className="local-sources-setup" open={expanded} onToggle={(event) => onExpand(event.currentTarget.open)}>
    <summary ref={summaryRef}>Fuentes locales {count > 0 && <span>{count}</span>}</summary>
    <div className="local-sources-body">
      {!profileError && <p className="muted-text" role="status">{availability}</p>}
      {profileError && <div className="local-source-feedback">
        <p className="warning" role="alert">No se pudieron consultar las fuentes del perfil. {profileError}</p>
        <button type="button" onClick={retryProfile}>Reintentar</button>
      </div>}
      {!!inherited?.length && <ul className="local-source-list" aria-label="Fuentes del perfil">
        {inherited.map((source) => <li className="local-source" key={source.id}><LinkedSource source={source} showPermission /></li>)}
      </ul>}
      {previousPermissions.length > 0 && <div className="local-source-actions">
        <button type="button" disabled={previousPermissions.every((source) => source.allowGemini)} onClick={() => onChange(sources.map((source) => previousPermissions.includes(source)
          ? { ...source, allowGemini: true } : source))}>Aplicar permisos de la sesión anterior</button>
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
            {source.previouslyAllowedGemini && source.scope === "meeting" && <small>Envío a la nube permitido en la sesión anterior</small>}
            <SourceDetails source={{ ...source, label: name }} index="Se indexará al crear la reunión" />
          </div>
          <div className="local-source-actions">
            <ScopeSelect label={`Alcance de ${name}`} value={source.scope} change={(scope) => change(source, { scope, allowGemini: false })} />
            <CloudToggle name={name} allowed={source.allowGemini} change={(allowGemini) => change(source, { allowGemini })} />
            <button className="icon-button" type="button" aria-label={`Retirar ${name}`} onClick={() => onChange(sources.filter((item) => item !== source))}><X size={16} aria-hidden="true" /></button>
          </div>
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
  const [scope, setScope] = useState<DraftLocalSource["scope"]>("meeting");
  const [pending, setPending] = useState("");
  const [error, setError] = useState("");
  const [hint, setHint] = useState<RepoHint>();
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
    await mutate("Vinculando fuente…", async () => {
      await commands.linkLocalSource({ kind, path, allowGemini: false, ...(scope === "meeting" ? { meetingId } : { profile }) });
      setHint(await relatedRepo(kind, path));
    });
  }

  function unlink(source: LocalSource) {
    setUnlinkTarget(undefined);
    void mutate("Retirando fuente…", async () => {
      await commands.unlinkLocalSource(source.id);
      focusControlsAfterUnlink.current = true;
    });
  }

  return <div className="local-sources-body">
    {sources && !listError && <p className="muted-text" role="status">{localSourceAvailability(sources, provider)}</p>}
    <fieldset ref={controls} className="local-sources-controls" disabled={Boolean(pending)}>
      <label>Alcance<ScopeSelect label="Alcance de las nuevas fuentes" value={scope} change={setScope} /></label>
      <SourcePicker disabled={Boolean(pending)} onPick={add} />
      <RepoSuggestion hint={hint} disabled={Boolean(pending)} onAdd={({ path }) => void add("git", path)} />
    </fieldset>
    {pending && <p className="muted-text" role="status">{pending}</p>}
    {error && <p className="warning local-source-error" role="alert">{error}</p>}
    {listError && <div className="local-source-feedback">
      <p className="warning" role="alert">No se pudieron consultar las fuentes. {listError}</p>
      <button type="button" disabled={Boolean(pending)} onClick={onRetry}>Reintentar</button>
    </div>}
    {sources === undefined ? !listError && <p className="muted-text" role="status">Consultando fuentes…</p> : !!sources.length &&
      <ul className="local-source-list">{sources.map((source) => <li className="local-source" key={source.id}>
        <LinkedSource source={source} />
        <div className="local-source-actions">
          <CloudToggle name={source.label} allowed={source.allowGemini} disabled={Boolean(pending)} change={(allowed) => void mutate("Guardando permiso…", () => commands.allowGeminiForSource(source.id, allowed))} />
          <button type="button" className="icon-button" title="Reindexar" aria-label={`Reindexar ${source.label}`} disabled={Boolean(pending) || source.indexing} onClick={() => void mutate("Reindexando…", () => commands.reindexLocalSource(source.id))}><RotateCw size={16} aria-hidden="true" /></button>
          <button type="button" className="icon-button" title="Retirar fuente" aria-label={`Retirar ${source.label}`} disabled={Boolean(pending)} onClick={(event) => {
            if (source.scope.kind === "meeting") unlink(source);
            else { unlinkTrigger.current = event.currentTarget; setUnlinkTarget(source); }
          }}><X size={16} aria-hidden="true" /></button>
        </div>
      </li>)}</ul>}
    {unlinkTarget && <Modal title="Retirar fuente compartida" close={() => setUnlinkTarget(undefined)} restoreFocusTo={unlinkTrigger.current}>
      <p className="muted-text">«{unlinkTarget.label}» dejará de estar disponible en las sesiones del {unlinkTarget.scope.kind === "profile" ? "perfil" : "proyecto"}.</p>
      <footer className="modal-actions">
        <button type="button" data-dialog-focus onClick={() => setUnlinkTarget(undefined)}>Cancelar</button>
        <button type="button" className="danger" onClick={() => unlink(unlinkTarget)}>Retirar fuente</button>
      </footer>
    </Modal>}
  </div>;
}
