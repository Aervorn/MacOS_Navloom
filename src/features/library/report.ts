import type { TFunction } from "i18next";
import type { Finding, IconResult, Reason } from "../../api";
import type { Row } from "./LibraryView";

export const reasonText = (of: { reason: Reason | null }, t: TFunction) =>
  of.reason ? t(`reason.${of.reason.code}`, { value: of.reason.value ?? "" }) : "";

/** Rapport texte des liens : morts, à vérifier, redirigés, rangés par raison. */
export function linkReport(rows: Row[], findings: Map<string, Finding>, profile: string, t: TFunction, date: string) {
  const lines = [t("links.reportTitle"), date, profile];
  for (const category of ["dead", "uncertain", "moved"] as const) {
    const found = rows.filter((r) => findings.get(r.url)?.category === category);
    lines.push("", t("labelled", { label: t(`links.${category}`), value: found.length }));
    const groups = new Map<string, Row[]>();
    for (const row of found) {
      const reason = reasonText(findings.get(row.url)!, t);
      groups.set(reason, [...(groups.get(reason) ?? []), row]);
    }
    for (const reason of [...groups.keys()].sort()) {
      lines.push("", `  [${reason}]`);
      for (const row of groups.get(reason)!) {
        const account = row.source === "account" ? ` (${t("library.accountReadOnly")})` : "";
        lines.push(`    - ${row.name || row.url} (${row.url})`, `      ${row.folder || t("library.noFolder")}${account}`);
      }
    }
  }
  return lines.join("\n") + "\n";
}

/** Rapport texte de la recherche d'icônes : les sites sans icône et les échecs. */
export function iconReport(rows: Row[], results: Map<string, IconResult>, profile: string, t: TFunction, date: string) {
  const lines = [t("icons.reportTitle"), date, profile];
  lines.push("", t("labelled", { label: t("icons.found"), value: rows.filter((r) => results.get(r.url)?.status === "found").length }));
  for (const status of ["none", "failed"] as const) {
    const found = rows.filter((r) => results.get(r.url)?.status === status);
    lines.push("", t("labelled", { label: t(`icons.${status}`), value: found.length }));
    for (const row of found) {
      lines.push(`  - ${row.name || row.url} (${row.url})`, `    ${reasonText(results.get(row.url)!, t)}`);
    }
  }
  return lines.join("\n") + "\n";
}
