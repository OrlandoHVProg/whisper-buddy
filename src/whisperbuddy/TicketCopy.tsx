import { useMemo, useState } from "react";
import { Clipboard } from "lucide-react";
import { useI18n } from "./i18n";
import type { ExportSnapshot, MeetingRecord } from "./api";
import { copyableTickets } from "./review";

export function TicketCopy({ snapshot, record, disabled }: { snapshot: ExportSnapshot; record: MeetingRecord; disabled: boolean }) {
  const { t } = useI18n();
  const tickets = useMemo(() => copyableTickets(snapshot, record), [snapshot, record]);
  const [index, setIndex] = useState(0);
  const [copied, setCopied] = useState<boolean>();
  const ticket = tickets[index] ?? tickets[0];
  if (!ticket) return null;
  return <div className="review-ticket-copy">
    <select value={index} aria-label={t("Ticket para copiar", "Ticket to copy")} disabled={disabled}
      onChange={event => { setCopied(undefined); setIndex(Number(event.target.value)); }}>
      {tickets.map(({ title }, i) => <option value={i} key={i}>{title}</option>)}
    </select>
    <button type="button" disabled={disabled} onClick={async () => {
      try { await navigator.clipboard.writeText(ticket.markdown); setCopied(true); }
      catch { setCopied(false); }
    }}><Clipboard size={15} aria-hidden="true" />{t("Copiar ticket con citas", "Copy ticket with citations")}</button>
    {copied !== undefined && <small role={copied ? "status" : "alert"}>{copied ? t("Copiado", "Copied") : t("No se pudo copiar", "Copy failed")}</small>}
  </div>;
}
