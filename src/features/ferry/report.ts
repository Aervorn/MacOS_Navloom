import type { TFunction } from "i18next";
import type { BrowserTabs } from "../../api";
import { groupsOf, spaceName } from "./groups";

/** Rapport texte, navigateur par navigateur puis fenêtre par fenêtre. */
export function report(browsers: BrowserTabs[], includePrivate: boolean, t: TFunction, date: string) {
  const lines = [t("report.title"), date];
  if (!includePrivate) lines.push(t("report.noPrivate"));

  for (const browser of browsers) {
    lines.push("");
    if (browser.status !== "ok") {
      lines.push(`${browser.name} — ${t(`ferry.${browser.status}`)}`);
      continue;
    }
    const windows = browser.windows
      .map((w, index) => ({ ...w, number: index + 1 }))
      .filter((w) => includePrivate || !w.isPrivate);
    const count = windows.reduce((n, w) => n + w.tabs.length, 0);
    lines.push(
      `${browser.name} — ${t("ferry.windows", { count: windows.length })}, ${t("ferry.tabs", { count })}`,
    );

    for (const w of windows) {
      let title = t("ferry.window", { number: w.number });
      if (w.isPrivate) title += ` · ${t("ferry.private")}`;
      if (w.profileName) title += ` · ${w.profileName}`;
      lines.push("", `  ${title} (${t("ferry.tabs", { count: w.tabs.length })})`);
      for (const group of groupsOf(w, w.tabs)) {
        let indent = "    ";
        if (w.workspaces.length) {
          const shown = group.space?.id === w.activeWorkspaceId ? `, ${t("ferry.shown")}` : "";
          lines.push(`    ${spaceName(group.space, t)} (${t("ferry.tabs", { count: group.tabs.length })}${shown})`);
          indent = "      ";
        }
        for (const tab of group.tabs) lines.push(`${indent}• ${tab.title || tab.url}`, `${indent}  ${tab.url}`);
      }
    }
  }
  return lines.join("\n") + "\n";
}
