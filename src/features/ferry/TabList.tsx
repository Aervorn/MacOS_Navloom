import { Lock } from "lucide-react";
import { Fragment } from "react";
import { useTranslation } from "react-i18next";
import type { BrowserWindow, Tab, Workspace } from "../../api";
import { Check } from "./Check";

/** Un onglet affiché, avec sa clé unique dans toute la liste (elle sert à le cocher). */
export type ShownTab = Tab & { key: string };

export interface Selection {
  keys: Set<string>;
  /** Coche tout l'ensemble, ou le décoche s'il l'était déjà entièrement. */
  toggle: (tabs: ShownTab[]) => void;
}

export const checkedCount = (tabs: ShownTab[], keys: Set<string>) => tabs.filter((tab) => keys.has(tab.key)).length;

/** Les onglets d'une fenêtre, groupés par espace de travail quand le navigateur en a. */
export function TabList(props: { window: BrowserWindow; tabs: ShownTab[]; selection: Selection }) {
  const { t } = useTranslation();
  const { window: w, tabs, selection } = props;
  const known = new Set(w.workspaces.map((s) => s.id));
  const groups = w.workspaces.length
    ? [
        ...w.workspaces.map((space) => ({ space, tabs: tabs.filter((tab) => tab.workspaceId === space.id) })),
        { space: null, tabs: tabs.filter((tab) => !tab.workspaceId || !known.has(tab.workspaceId)) },
      ].filter((g) => g.tabs.length > 0)
    : [{ space: null, tabs }];

  const name = (space: Workspace | null) => {
    if (!space) return t("ferry.otherTabs");
    if (space.id === "vivaldi-default") return t("ferry.defaultWorkspace");
    return space.name ?? t("ferry.workspace", { position: space.position });
  };

  return (
    <>
      {groups.map((group) => (
        <Fragment key={group.space?.id ?? "-"}>
          {w.workspaces.length > 0 && (
            <div className="space-title">
              <Check
                checked={checkedCount(group.tabs, selection.keys)}
                total={group.tabs.length}
                label={t("ferry.select", { name: name(group.space) })}
                onChange={() => selection.toggle(group.tabs)}
              />
              {group.space?.emoji && <span aria-hidden="true">{group.space.emoji}</span>}
              {name(group.space)}
              {group.space?.id === w.activeWorkspaceId && <span className="chip">{t("ferry.shown")}</span>}
              <span className="count">{t("ferry.tabs", { count: group.tabs.length })}</span>
            </div>
          )}
          {group.tabs.map((tab) => (
            <label className="row" key={tab.key}>
              <input type="checkbox" checked={selection.keys.has(tab.key)} onChange={() => selection.toggle([tab])} />
              <span className={tab.active ? "dot active" : "dot"} title={tab.active ? t("ferry.active") : undefined} />
              <div className="row-text">
                <div>{tab.title || tab.url}</div>
                <div className="muted small">{tab.url}</div>
              </div>
              {!tab.canClose && (
                <span className="lock" role="img" aria-label={t("ferry.cannotClose")} title={t("ferry.cannotClose")}>
                  <Lock size={13} />
                </span>
              )}
            </label>
          ))}
        </Fragment>
      ))}
    </>
  );
}
