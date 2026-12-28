import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { errorMessage } from "../../errorMessage";
import { ChevronDown, ChevronRight, FileDown } from "lucide-react";
import { openAutomationSettings, readFavicons, readTabs, saveReport, type BrowserTabs } from "../../api";
import { Check } from "./Check";
import { report } from "./report";
import { checkedCount, TabList, type Selection, type ShownTab } from "./TabList";
import { TransferBar } from "./TransferBar";

interface Props {
  /** Boutons communs à toute l'application, à droite de l'en-tête. */
  headerExtra: ReactNode;
  onCount: (count: number) => void;
}

export function FerryView({ headerExtra, onCount }: Props) {
  const { t, i18n } = useTranslation();
  const [browsers, setBrowsers] = useState<BrowserTabs[] | null>(null);
  const [reading, setReading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [showPrivate, setShowPrivate] = useState(false);
  const [keys, setKeys] = useState(new Set<string>());
  const [collapsed, setCollapsed] = useState(new Set<string>());
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [readAt, setReadAt] = useState<Date | null>(null);

  const refresh = async () => {
    setReading(true);
    setError(null);
    try {
      const result = await readTabs();
      setBrowsers(result);
      setReadAt(new Date());
      // Les onglets ont pu changer : on ne garde pas des cases qui désigneraient autre chose.
      setKeys(new Set());
    } catch (e) {
      setError(errorMessage(e, t));
    } finally {
      setReading(false);
    }
  };

  // Les icônes arrivent après les onglets, navigateur par navigateur, sans bloquer l'affichage.
  useEffect(() => {
    let stale = false;
    for (const browser of browsers ?? []) {
      const urls = browser.windows.flatMap((w) => w.tabs.map((tab) => tab.url));
      // Une icône manquante n'est pas une erreur : la ligne garde le globe.
      readFavicons(browser.id, urls).then(
        (found) => !stale && setIcons((current) => ({ ...current, ...found })),
        () => {},
      );
    }
    return () => {
      stale = true;
    };
  }, [browsers]);

  // Toutes les fenêtres visibles (mode privé pris en compte), chaque onglet avec sa clé.
  const all = useMemo(
    () =>
      (browsers ?? []).map((browser) => ({
        ...browser,
        windows: browser.windows
          .map((w, index) => ({
            window: w,
            number: index + 1,
            tabs: w.tabs.map((tab, i): ShownTab => ({ ...tab, key: `${browser.id}/${w.id}/${tab.id ?? i}` })),
          }))
          .filter((w) => showPrivate || !w.window.isPrivate),
      })),
    [browsers, showPrivate],
  );

  // La recherche filtre l'affichage, mais ne décoche rien.
  const shown = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return all.map((browser) => ({
      ...browser,
      windows: browser.windows
        .map((w) => ({
          ...w,
          tabs: w.tabs.filter((tab) => !needle || `${tab.title} ${tab.url}`.toLowerCase().includes(needle)),
        }))
        .filter((w) => w.tabs.length > 0),
    }));
  }, [all, query]);

  // Ce qui partirait : les onglets cochés, fenêtre par fenêtre.
  const sources = useMemo(
    () =>
      all.flatMap((browser) =>
        browser.windows
          .map((w) => ({
            browserId: browser.id,
            window: { ...w.window, tabs: w.tabs.filter((tab) => keys.has(tab.key)) },
          }))
          .filter((source) => source.window.tabs.length > 0),
      ),
    [all, keys],
  );
  const sourceNames = all.filter((b) => sources.some((s) => s.browserId === b.id)).map((b) => b.name);

  const visible = shown.flatMap((b) => b.windows.flatMap((w) => w.tabs));
  const selection: Selection = {
    keys,
    toggle: (tabs) => {
      const next = new Set(keys);
      const remove = checkedCount(tabs, keys) === tabs.length;
      for (const tab of tabs) {
        if (remove) next.delete(tab.key);
        else next.add(tab.key);
      }
      setKeys(next);
    },
  };

  const windowKeys = shown.flatMap((b) => b.windows.map((w) => `${b.id}/${w.window.id}`));
  const toggleWindow = (key: string) => {
    const next = new Set(collapsed);
    if (!next.delete(key)) next.add(key);
    setCollapsed(next);
  };

  const exportReport = () => {
    const date = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long", timeStyle: "short" }).format(new Date());
    saveReport(t("report.file"), report(browsers ?? [], showPrivate, t, date)).catch((e) => setError(errorMessage(e, t)));
  };

  // La barre latérale compte tous les onglets : une recherche ne change pas ce nombre.
  const total = all.reduce((n, b) => n + b.windows.reduce((m, w) => m + w.tabs.length, 0), 0);
  useEffect(() => onCount(total), [total, onCount]);
  const failures = shown.filter((b) => b.status !== "ok");

  return (
    <main className="main">
      <header className="header" data-tauri-drag-region>
        <h1>Ferry</h1>
        <span className="muted">{t("ferry.subtitle")}</span>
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
        {headerExtra}
      </header>

      <div className="content">
        {browsers && (
          <p className="ferry-count muted small">
            {t("ferry.tabs", { count: visible.length })}
            {readAt && ` · ${t("ferry.readAt", { time: readAt.toLocaleTimeString(i18n.language, { timeStyle: "short" }) })}`}
          </p>
        )}
        {error && <p className="notice">{error}</p>}
        {!browsers && !error && <p className="empty">{t("ferry.start")}</p>}
        {browsers?.length === 0 && <p className="empty">{t("ferry.none")}</p>}
        {visible.length === 0 && !!browsers?.length && failures.length === 0 && (
          <p className="empty">{t("ferry.noMatch")}</p>
        )}
        {visible.length > 0 && (
          <div className="toolbar">
            <button className="button" onClick={() => setKeys(new Set([...keys, ...visible.map((x) => x.key)]))}>
              {t("ferry.checkAll")}
            </button>
            <button className="button" onClick={() => setKeys(new Set())} disabled={keys.size === 0}>
              {t("ferry.uncheckAll")}
            </button>
            <div className="spacer" />
            <button className="button" onClick={() => setCollapsed(new Set())}>
              {t("ferry.expandAll")}
            </button>
            <button className="button" onClick={() => setCollapsed(new Set(windowKeys))}>
              {t("ferry.collapseAll")}
            </button>
            <button className="button with-icon" onClick={exportReport}>
              <FileDown size={14} />
              {t("ferry.export")}
            </button>
          </div>
        )}

        {shown.map((browser) =>
          browser.status === "ok" && browser.windows.length === 0 ? null : (
            <section key={browser.id}>
              <h2>
                {browser.name}
                <span className="muted small">
                  {browser.status === "ok" &&
                    `${t("ferry.windows", { count: browser.windows.length })} · ${t("ferry.time", { ms: browser.ms })}`}
                </span>
              </h2>
              {browser.status !== "ok" && (
                <div className="notice" title={browser.detail ?? undefined}>
                  {t(`ferry.${browser.status}`)}
                  {browser.status === "failed" && browser.detail && <span className="detail">{browser.detail}</span>}
                  {browser.status === "permissionDenied" && (
                    <button
                      className="button"
                      onClick={() => openAutomationSettings().catch((e) => setError(errorMessage(e, t)))}
                    >
                      {t("ferry.openSettings")}
                    </button>
                  )}
                </div>
              )}
              {browser.windows.map((w) => {
                const key = `${browser.id}/${w.window.id}`;
                // Pendant une recherche, tout est déplié pour montrer les résultats.
                const open = !!query.trim() || !collapsed.has(key);
                const active = w.tabs.find((tab) => tab.active);
                return (
                  <div className="card" key={key}>
                    <div className="card-title">
                      <Check
                        checked={checkedCount(w.tabs, keys)}
                        total={w.tabs.length}
                        label={t("ferry.select", { name: t("ferry.window", { number: w.number }) })}
                        onChange={() => selection.toggle(w.tabs)}
                      />
                      <button className="disclosure" onClick={() => toggleWindow(key)} aria-expanded={open}>
                        {open ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                        {t("ferry.window", { number: w.number })}
                      </button>
                      {w.window.profileName && <span className="chip">{w.window.profileName}</span>}
                      {w.window.isPrivate && <span className="chip">{t("ferry.private")}</span>}
                      {!open && active && <span className="peek muted small">{active.title || active.url}</span>}
                      <span className="count">{t("ferry.tabs", { count: w.tabs.length })}</span>
                    </div>
                    {open && (
                      <TabList
                        browserId={browser.id}
                        window={w.window}
                        tabs={w.tabs}
                        selection={selection}
                        icons={icons}
                        onError={setError}
                      />
                    )}
                  </div>
                );
              })}
            </section>
          ),
        )}
      </div>

      <TransferBar sources={sources} sourceNames={sourceNames} onDone={refresh} />
    </main>
  );
}
