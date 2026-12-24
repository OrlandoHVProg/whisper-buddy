import { FileText, GitBranch, X } from "lucide-react";
import type { ConsultedFile, FileFocus, LocalSource } from "./api";
import { eligibleSource, fileKey, maxFocusedFiles, type FocusOption } from "./fileFocus";
import { useI18n } from "./i18n";

interface FileControls {
  choices: FileFocus[];
  sources?: LocalSource[];
  onChange: (file: Pick<FileFocus, "sourceId" | "path">, option: FocusOption) => void;
}

export function ConsultedFiles({ files, choices, sources, onChange, editable }: FileControls & {
  files: ConsultedFile[]; editable: boolean;
}) {
  const { t } = useI18n();
  const shown = files.flatMap((file) => {
    const source = eligibleSource(file, sources);
    return source && file.kind === source.kind ? [{ file, source }] : [];
  }).sort((a, b) => Number(b.file.cited) - Number(a.file.cited));
  if (!shown.length) return null;
  const atLimit = choices.length >= maxFocusedFiles;
  return <section className="consulted-files">
    <strong>{t("Archivos consultados", "Files consulted")} · {shown.length}</strong>
    {editable && <div>{atLimit
      ? t("Límite de ocho archivos. Elige Normal en uno para añadir otro.", "Eight-file limit. Set one to Normal to add another.")
      : t("Para la próxima pregunta escrita puedes priorizar o excluir archivos de los resultados.", "Prioritize or exclude matching files for your next typed question.")}</div>}
    <ul>{shown.map(({ file, source }) => {
      const current = choices.find((entry) => fileKey(entry) === fileKey(file))?.action ?? "normal";
      const Origin = file.kind === "git" ? GitBranch : FileText;
      const name = `${source.label} · ${file.path}`;
      return <li key={fileKey(file)}>
        <div>
          <div className="consulted-origin">
            <Origin size={13} aria-hidden="true" />
            <span>{source.label}</span>
            <span className={file.cited ? "consulted-cited" : undefined}>{file.cited ? t("Citado", "Cited") : t("Sin citar", "Uncited")}</span>
          </div>
          <bdi>{file.path}</bdi>
        </div>
        {editable && <select aria-label={t(`Próxima pregunta · ${name}`, `Next question · ${name}`)}
          value={current} disabled={atLimit && current === "normal"}
          onChange={(event) => onChange(file, event.target.value as FocusOption)}>
          <option value="normal">{t("Normal", "Normal")}</option>
          <option value="prefer">{t("Priorizar", "Prioritize")}</option>
          <option value="exclude">{t("Excluir", "Exclude")}</option>
        </select>}
      </li>;
    })}</ul>
  </section>;
}

export function NextQuestionFiles({ choices, sources, onChange, blocked, onClear }: FileControls & {
  blocked: boolean; onClear: () => void;
}) {
  const { t } = useI18n();
  if (!choices.length) return null;
  return <div className="next-question-files">
    <div>
      <span role="status">{blocked ? t("Revisa los permisos o borra la selección.", "Review permissions or clear the selection.")
        : t(`Próxima pregunta · ${choices.length} de ${maxFocusedFiles} · Sin usar la respuesta anterior`, `Next question · ${choices.length} of ${maxFocusedFiles} · Without the previous answer`)}</span>
      <button type="button" onClick={onClear}>{t("Quitar todo", "Clear all")}</button>
    </div>
    {!blocked && <ul>{choices.map((choice) => {
      const action = choice.action === "prefer" ? t("Priorizar", "Prioritize") : t("Excluir", "Exclude");
      const source = eligibleSource(choice, sources);
      const full = `${action} · ${source?.label} · ${choice.path}`;
      return <li key={fileKey(choice)}>
        <button type="button" aria-label={t(`Quitar · ${full}`, `Remove · ${full}`)} title={full}
          onClick={() => onChange(choice, "normal")}>
          <span>{action} · <bdi>{choice.path.split("/").pop()}</bdi></span><X size={12} aria-hidden="true" />
        </button>
      </li>;
    })}</ul>}
  </div>;
}
