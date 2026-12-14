import type { TFunction } from "i18next";
import type { BrowserWindow, Tab, Workspace } from "../../api";

/** Les onglets d'une fenêtre, groupés par espace dans l'ordre du navigateur (les espaces vides sont omis). */
export function groupsOf<T extends Tab>(w: BrowserWindow, tabs: T[]): { space: Workspace | null; tabs: T[] }[] {
  if (!w.workspaces.length) return [{ space: null, tabs }];
  const known = new Set(w.workspaces.map((s) => s.id));
  return [
    ...w.workspaces.map((space) => ({ space, tabs: tabs.filter((tab) => tab.workspaceId === space.id) })),
    { space: null, tabs: tabs.filter((tab) => !tab.workspaceId || !known.has(tab.workspaceId)) },
  ].filter((group) => group.tabs.length > 0);
}

export function spaceName(space: Workspace | null, t: TFunction) {
  if (!space) return t("ferry.otherTabs");
  if (space.id === "vivaldi-default") return t("ferry.defaultWorkspace");
  return space.name ?? t("ferry.workspace", { position: space.position });
}
