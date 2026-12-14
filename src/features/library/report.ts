import type { TFunction } from "i18next";
import type { Finding } from "../../api";
import type { Row } from "./LibraryView";

export const reasonText = (finding: Finding, t: TFunction) =>
  t(`reason.${finding.reason.code}`, { value: finding.reason.value ?? "" });

/** Rapport texte des liens : morts, à vérifier, redirigés, rangés par raison. */
export function linkReport(rows: Row[], findings: Map<string, Finding>, profile: string, t: TFunction, date: string) {
  const lines = [t("links.reportTitle"), date, profile];
  for (const category of ["dead", "uncertain", "moved"] as const) {
    const found = rows.filter((r) => findings.get(r.url)?.category === category);
    lines.push("", `${t(`links.${category}`)} : ${found.length}`);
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
