import { Check as CheckIcon, Copy, ExternalLink, Globe, Lock } from "lucide-react";
import { Fragment, useState } from "react";
import { useTranslation } from "react-i18next";
import { errorMessage } from "../../errorMessage";
import { openTab, type BrowserWindow, type Tab } from "../../api";
import { Check } from "./Check";
import { groupsOf, spaceName } from "./groups";

/** Un onglet affiché, avec sa clé unique dans toute la liste (elle sert à le cocher). */
export type ShownTab = Tab & { key: string };

export interface Selection {
  keys: Set<string>;
  /** Coche tout l'ensemble, ou le décoche s'il l'était déjà entièrement. */
  toggle: (tabs: ShownTab[]) => void;
}

export const checkedCount = (tabs: ShownTab[], keys: Set<string>) => tabs.filter((tab) => keys.has(tab.key)).length;

interface Props {
  browserId: string;
  window: BrowserWindow;
  tabs: ShownTab[];
  selection: Selection;
  /** Icônes par URL. */
  icons: Record<string, string>;
  onError: (message: string) => void;
}

function TabRow({ browserId, tab, selection, icons, onError }: Omit<Props, "window" | "tabs"> & { tab: ShownTab }) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState(false);
  const web = /^https?:\/\//i.test(tab.url);
  const icon = icons[tab.url];

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(tab.url);
      setCopied(true);
      setTimeout(() => setCopied(false), 1200);
    } catch (e) {
      onError(errorMessage(e, t));
    }
  };

  return (
    <div className="row">
      {/* La case et le texte forment l'étiquette ; les boutons restent en dehors. */}
      <label className="row-main">
        <input type="checkbox" checked={selection.keys.has(tab.key)} onChange={() => selection.toggle([tab])} />
        <span className={tab.active ? "dot active" : "dot"} title={tab.active ? t("ferry.active") : undefined} />
        {icon ? <img className="favicon" src={icon} alt="" /> : <Globe className="favicon muted" size={16} />}
        <div className="row-text">
          <div>{tab.title || tab.url}</div>
          <div className="muted small">{tab.url}</div>
        </div>
      </label>
      {!tab.canClose && (
        <span className="lock" role="img" aria-label={t("ferry.cannotClose")} title={t("ferry.cannotClose")}>
          <Lock size={13} />
        </span>
      )}
      <div className="row-actions">
        {web && (
          <button
            className="icon-button"
            onClick={() => openTab(browserId, tab.url).catch((e) => onError(errorMessage(e, t)))}
            aria-label={t("ferry.open")}
            title={t("ferry.open")}
          >
            <ExternalLink size={14} />
          </button>
        )}
        <button className="icon-button" onClick={copy} aria-label={t("ferry.copy")} title={t("ferry.copy")}>
          {copied ? <CheckIcon size={14} /> : <Copy size={14} />}
        </button>
      </div>
    </div>
  );
}

/** Les onglets d'une fenêtre, groupés par espace de travail quand le navigateur en a. */
export function TabList({ window: w, tabs, ...row }: Props) {
  const { t } = useTranslation();
  const { selection } = row;

  return (
    <>
      {groupsOf(w, tabs).map((group) => (
        <Fragment key={group.space?.id ?? "-"}>
          {w.workspaces.length > 0 && (
            <div className="space-title">
              <Check
                checked={checkedCount(group.tabs, selection.keys)}
                total={group.tabs.length}
                label={t("ferry.select", { name: spaceName(group.space, t) })}
                onChange={() => selection.toggle(group.tabs)}
              />
              {group.space?.emoji && <span aria-hidden="true">{group.space.emoji}</span>}
              {spaceName(group.space, t)}
              {group.space?.id === w.activeWorkspaceId && <span className="chip">{t("ferry.shown")}</span>}
              <span className="count">{t("ferry.tabs", { count: group.tabs.length })}</span>
            </div>
          )}
          {group.tabs.map((tab) => (
            <TabRow key={tab.key} tab={tab} {...row} />
          ))}
        </Fragment>
      ))}
    </>
  );
}
