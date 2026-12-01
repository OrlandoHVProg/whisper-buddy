import { useId, useRef, useState, type FormEvent } from "react";
import type { LocalGeminiStatus } from "./api";

interface Props {
  status: LocalGeminiStatus;
  canImport: boolean;
  hasKeyDraft: boolean;
  configuring: boolean;
  setConfiguring: (show: boolean) => void;
  busy: boolean;
  onConfigure: (passphrase: string, importExisting: boolean) => void;
  onUnlock: (passphrase: string) => void;
  onLock: () => void;
}

export function GeminiLocalStorageSetting({ status, canImport, hasKeyDraft, configuring, setConfiguring, busy, onConfigure, onUnlock, onLock }: Props) {
  const panelId = useId();
  const passphraseInput = useRef<HTMLInputElement>(null);
  const reveal = useRef<HTMLButtonElement>(null);
  const [mismatch, setMismatch] = useState(false);
  const [importExisting, setImportExisting] = useState(false);
  const setup = !status.enabled && configuring;

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const password = passphraseInput.current;
    if (!password || busy || (setup && !hasKeyDraft && !importExisting)) return;
    const passphrase = password.value;
    const confirmation = event.currentTarget.elements.namedItem("confirmation");
    if (confirmation instanceof HTMLInputElement) {
      if (passphrase !== confirmation.value) {
        setMismatch(true);
        confirmation.focus();
        return;
      }
      confirmation.value = "";
    }
    password.value = "";
    setMismatch(false);
    if (setup) onConfigure(passphrase, importExisting);
    else onUnlock(passphrase);
  }

  if (status.enabled && status.unlocked) {
    return <div className="row"><button type="button" disabled={busy} onClick={onLock}>Bloquear clave</button></div>;
  }
  if (!status.enabled && !configuring) {
    return <div className="row"><button ref={reveal} type="button" aria-expanded={false} disabled={busy}
      onClick={() => {
        setConfiguring(true);
        if (canImport || hasKeyDraft) requestAnimationFrame(() => passphraseInput.current?.focus());
      }}>Activar almacenamiento local cifrado</button></div>;
  }
  return <form id={panelId} className="gemini-local-storage" onSubmit={submit} onChange={() => { if (mismatch) setMismatch(false); }}>
    {setup && <p className="muted-text">Necesitarás esta contraseña al volver a abrir WhisperBuddy.</p>}
    <div className="secret-row">
      <label>Contraseña local<input ref={passphraseInput} type="password" name="passphrase" autoComplete="off"
        required minLength={setup ? 12 : undefined} /></label>
      {setup && <label>Confirmar contraseña<input type="password" name="confirmation" autoComplete="off" required
        aria-invalid={mismatch || undefined} aria-describedby={mismatch ? `${panelId}-confirmation` : undefined} /></label>}
    </div>
    {mismatch && <p id={`${panelId}-confirmation`} role="alert" className="warning">Las contraseñas no coinciden.</p>}
    {setup && canImport && <label className="check"><input type="checkbox" checked={importExisting}
      onChange={(event) => setImportExisting(event.target.checked)} /> Copiar clave del Llavero</label>}
    {setup && !importExisting && !hasKeyDraft && <p className="muted-text">{canImport ? "Escribe una clave nueva o copia la del Llavero."
      : "Introduce una clave de Gemini para activar el almacenamiento local."}</p>}
    <div className="row">
      <button type="submit" className="primary" disabled={busy || (setup && !hasKeyDraft && !importExisting)}>{setup ? "Activar" : "Desbloquear clave"}</button>
      {setup && <button type="button" disabled={busy} onClick={() => {
        setConfiguring(false); setImportExisting(false); setMismatch(false);
        requestAnimationFrame(() => reveal.current?.focus());
      }}>Cancelar</button>}
    </div>
  </form>;
}
