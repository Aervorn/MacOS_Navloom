import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { readTabs, type BrowserTabs } from "../../api";
import { Check } from "./Check";
import { checkedCount, TabList, type Selection, type ShownTab } from "./TabList";
import { TransferBar } from "./TransferBar";

interface Props {
  /** Boutons communs à toute l'application, à droite de l'en-tête. */
  headerExtra: ReactNode;
  onCount: (count: number) => void;
}

export function FerryView({ headerExtra, onCount }: Props) {
  const { t } = useTranslation();
  const [browsers, setBrowsers] = useState<BrowserTabs[] | null>(null);
  const [reading, setReading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [showPrivate, setShowPrivate] = useState(false);
  const [keys, setKeys] = useState(new Set<string>());

  const refresh = async () => {
    setReading(true);
    setError(null);
    try {
      setBrowsers(await readTabs());
      // Les onglets ont pu changer : on ne garde pas des cases qui désigneraient autre chose.
      setKeys(new Set());
    } catch (e) {
      setError(String(e));
    } finally {
      setReading(false);
    }
  };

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

  useEffect(() => onCount(visible.length), [visible.length, onCount]);
  const failures = shown.filter((b) => b.status !== "ok");

  return (
    <main className="main">
      <header className="header" data-tauri-drag-region>
        <h1>Ferry</h1>
        {browsers && <span className="muted">{t("ferry.tabs", { count: visible.length })}</span>}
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
                <p className="notice" title={browser.detail ?? undefined}>
                  {t(`ferry.${browser.status}`)}
                  {browser.status === "failed" && browser.detail && <span className="detail">{browser.detail}</span>}
                </p>
              )}
              {browser.windows.map((w) => (
                <div className="card" key={w.window.id}>
                  <div className="card-title">
                    <Check
                      checked={checkedCount(w.tabs, keys)}
                      total={w.tabs.length}
                      label={t("ferry.select", { name: t("ferry.window", { number: w.number }) })}
                      onChange={() => selection.toggle(w.tabs)}
                    />
                    {t("ferry.window", { number: w.number })}
                    {w.window.profileName && <span className="chip">{w.window.profileName}</span>}
                    {w.window.isPrivate && <span className="chip">{t("ferry.private")}</span>}
                    <span className="count">{t("ferry.tabs", { count: w.tabs.length })}</span>
                  </div>
                  <TabList window={w.window} tabs={w.tabs} selection={selection} />
                </div>
              ))}
            </section>
          ),
        )}
      </div>

      <TransferBar sources={sources} sourceNames={sourceNames} onDone={refresh} />
    </main>
  );
}
