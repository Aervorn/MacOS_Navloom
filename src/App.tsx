import { Fragment, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Archive, Copy, ImageOff, Library, Link2Off, Lock, Moon, Radio, Settings, Ship, Sun, Wrench } from "lucide-react";
import { readTabs, type BrowserTabs, type BrowserWindow, type Workspace } from "./api";

type Appearance = "light" | "dark";

function initialAppearance(): Appearance {
  const saved = localStorage.getItem("appearance");
  const value =
    saved === "light" || saved === "dark"
      ? saved
      : window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light";
  if (saved) document.documentElement.dataset.appearance = value;
  return value;
}

/** Entrées pas encore portées : visibles pour montrer l'organisation, mais inactives. */
function Soon({ icon: Icon, label }: { icon: typeof Library; label: string }) {
  const { t } = useTranslation();
  return (
    <div className="nav disabled" aria-disabled="true">
      <Icon size={15} />
      {label}
      <span className="count">{t("nav.soon")}</span>
    </div>
  );
}

/** Les onglets d'une fenêtre, groupés par espace de travail quand le navigateur en a. */
function TabList({ window: w }: { window: BrowserWindow }) {
  const { t } = useTranslation();
  const known = new Set(w.workspaces.map((s) => s.id));
  const groups = w.workspaces.length
    ? [
        ...w.workspaces.map((space) => ({ space, tabs: w.tabs.filter((tab) => tab.workspaceId === space.id) })),
        { space: null, tabs: w.tabs.filter((tab) => !tab.workspaceId || !known.has(tab.workspaceId)) },
      ].filter((g) => g.tabs.length > 0)
    : [{ space: null, tabs: w.tabs }];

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
              {group.space?.emoji && <span aria-hidden="true">{group.space.emoji}</span>}
              {name(group.space)}
              {group.space?.id === w.activeWorkspaceId && <span className="chip">{t("ferry.shown")}</span>}
              <span className="count">{t("ferry.tabs", { count: group.tabs.length })}</span>
            </div>
          )}
          {group.tabs.map((tab, index) => (
            <div className="row" key={tab.id ?? index}>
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
            </div>
          ))}
        </Fragment>
      ))}
    </>
  );
}

export default function App() {
  const { t } = useTranslation();
  const [browsers, setBrowsers] = useState<BrowserTabs[] | null>(null);
  const [reading, setReading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [showPrivate, setShowPrivate] = useState(false);
  const [appearance, setAppearance] = useState(initialAppearance);

  const toggleAppearance = () => {
    const next = appearance === "dark" ? "light" : "dark";
    setAppearance(next);
    document.documentElement.dataset.appearance = next;
    localStorage.setItem("appearance", next);
    void getCurrentWindow().setTheme(next);
  };

  const refresh = async () => {
    setReading(true);
    setError(null);
    try {
      setBrowsers(await readTabs());
    } catch (e) {
      setError(String(e));
    } finally {
      setReading(false);
    }
  };

  // Filtre d'affichage : fenêtres privées et recherche. La numérotation des fenêtres ne change pas.
  const shown = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return (browsers ?? []).map((browser) => ({
      ...browser,
      windows: browser.windows
        .map((w, index) => ({
          ...w,
          number: index + 1,
          tabs: w.tabs.filter((tab) => !needle || `${tab.title} ${tab.url}`.toLowerCase().includes(needle)),
        }))
        .filter((w) => (showPrivate || !w.isPrivate) && w.tabs.length > 0),
    }));
  }, [browsers, query, showPrivate]);

  const tabCount = shown.reduce((sum, b) => sum + b.windows.reduce((n, w) => n + w.tabs.length, 0), 0);
  const failures = shown.filter((b) => b.status !== "ok");

  return (
    <div className="shell">
      <nav className="sidebar">
        <div className="titlebar-space" data-tauri-drag-region />
        <div className="label">{t("nav.bookmarks")}</div>
        <Soon icon={Library} label={t("nav.all")} />
        <Soon icon={Wrench} label={t("nav.fix")} />
        <Soon icon={ImageOff} label={t("nav.noIcon")} />
        <Soon icon={Copy} label={t("nav.duplicates")} />
        <Soon icon={Link2Off} label={t("nav.dead")} />
        <div className="label">{t("nav.between")}</div>
        <Soon icon={Radio} label="Echo" />
        <div className="nav selected" aria-current="page">
          <Ship size={15} color="#818cf8" />
          Ferry
          {browsers && <span className="count">{tabCount}</span>}
        </div>
        <div className="spacer" />
        <Soon icon={Archive} label={t("nav.backups")} />
        <Soon icon={Settings} label={t("nav.settings")} />
        <div className="app-card">
          <span className="monogram">Nv</span>
          <div>
            <strong>Navloom</strong>
            <div className="muted small">{t("nav.preview")}</div>
          </div>
        </div>
      </nav>

      <main className="main">
        <header className="header" data-tauri-drag-region>
          <h1>Ferry</h1>
          {browsers && <span className="muted">{t("ferry.tabs", { count: tabCount })}</span>}
          <div className="spacer" data-tauri-drag-region />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("ferry.search")}
            aria-label={t("ferry.search")}
          />
          <label className="check">
            <input type="checkbox" checked={showPrivate} onChange={(e) => setShowPrivate(e.target.checked)} />
            {t("ferry.showPrivate")}
          </label>
          <button className="button primary" onClick={refresh} disabled={reading}>
            {reading ? t("ferry.reading") : t("ferry.refresh")}
          </button>
          <button className="icon-button" onClick={toggleAppearance} aria-label={t("theme")} title={t("theme")}>
            {appearance === "dark" ? <Sun size={16} /> : <Moon size={16} />}
          </button>
        </header>

        <div className="content">
          {error && <p className="notice">{error}</p>}
          {!browsers && !error && <p className="empty">{t("ferry.start")}</p>}
          {browsers?.length === 0 && <p className="empty">{t("ferry.none")}</p>}
          {tabCount === 0 && !!browsers?.length && failures.length === 0 && <p className="empty">{t("ferry.noMatch")}</p>}

          {shown.map((browser) =>
            browser.status === "ok" && browser.windows.length === 0 ? null : (
              <section key={browser.id}>
                <h2>
                  {browser.name}
                  <span className="muted small">
                    {browser.status === "ok" && `${t("ferry.windows", { count: browser.windows.length })} · ${t("ferry.time", { ms: browser.ms })}`}
                  </span>
                </h2>
                {browser.status !== "ok" && (
                  <p className="notice" title={browser.detail ?? undefined}>
                    {t(`ferry.${browser.status}`)}
                    {browser.status === "failed" && browser.detail && <span className="detail">{browser.detail}</span>}
                  </p>
                )}
                {browser.windows.map((w) => (
                  <div className="card" key={w.id}>
                    <div className="card-title">
                      {t("ferry.window", { number: w.number })}
                      {w.profileName && <span className="chip">{w.profileName}</span>}
                      {w.isPrivate && <span className="chip">{t("ferry.private")}</span>}
                      <span className="count">{t("ferry.tabs", { count: w.tabs.length })}</span>
                    </div>
                    <TabList window={w} />
                  </div>
                ))}
              </section>
            ),
          )}
        </div>
      </main>
    </div>
  );
}
