import { Globe } from "lucide-react";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  openDiskAccessSettings,
  readFavicons,
  readLibrary,
  readSources,
  relaunch,
  type Entry,
  type Library,
  type ProfileRef,
} from "../../api";
import { Inspector } from "./Inspector";
import { VirtualList } from "./VirtualList";

export type Filter = "all" | "fix" | "noIcon" | "duplicates";
export type Counts = Record<Filter, number>;
export type Row = Entry & { key: string };

const matches: Record<Filter, (e: Entry) => boolean> = {
  all: () => true,
  fix: (e) => e.hasIcon === false || e.copies > 1,
  noIcon: (e) => e.hasIcon === false,
  duplicates: (e) => e.copies > 1,
};

interface Props {
  filter: Filter;
  onFilter: (filter: Filter) => void;
  onCounts: (counts: Counts | null) => void;
  headerExtra: ReactNode;
}

export function LibraryView({ filter, onFilter, onCounts, headerExtra }: Props) {
  const { t } = useTranslation();
  const [profiles, setProfiles] = useState<ProfileRef[] | null>(null);
  const [blocked, setBlocked] = useState<string[]>([]);
  const [profileId, setProfileId] = useState(() => localStorage.getItem("profile") ?? "");
  const [library, setLibrary] = useState<Library | null>(null);
  const [icons, setIcons] = useState<Record<string, string>>({});
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  /** Augmente à chaque « Actualiser ». */
  const [round, setRound] = useState(0);

  const profile = profiles?.find((p) => p.id === profileId);

  useEffect(() => {
    let stale = false;
    readSources().then(
      (sources) => {
        if (stale) return;
        setProfiles(sources.profiles);
        setBlocked(sources.blocked);
        setProfileId((current) =>
          sources.profiles.some((p) => p.id === current) ? current : (sources.profiles[0]?.id ?? ""),
        );
      },
      (e) => !stale && setError(String(e)),
    );
    return () => {
      stale = true;
    };
  }, [round]);

  useEffect(() => {
    if (!profile) return;
    let stale = false;
    setError(null);
    setLibrary(null);
    setSelected(null);
    localStorage.setItem("profile", profile.id);
    readLibrary(profile.id).then(
      (result) => {
        if (stale) return;
        setLibrary(result);
        const urls = result.entries.filter((e) => e.hasIcon).map((e) => e.url);
        // Sans icônes, la liste reste lisible : on garde le globe.
        readFavicons(profile.browserId, urls).then(
          (found) => !stale && setIcons(found),
          () => {},
        );
      },
      (e) => !stale && setError(String(e)),
    );
    return () => {
      stale = true;
    };
    // `profile` est recréé à chaque lecture des sources : « Actualiser » relit donc aussi les favoris.
  }, [profile]);

  const rows = useMemo<Row[]>(
    () => (library?.entries ?? []).map((e, i) => ({ ...e, key: `${e.source}/${e.nodeId}/${i}` })),
    [library],
  );
  const counts = useMemo<Counts | null>(
    () =>
      library && {
        all: rows.length,
        fix: rows.filter(matches.fix).length,
        noIcon: rows.filter(matches.noIcon).length,
        duplicates: rows.filter(matches.duplicates).length,
      },
    [library, rows],
  );
  useEffect(() => onCounts(counts), [counts, onCounts]);

  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const found = rows.filter(
      (r) => matches[filter](r) && (!needle || `${r.name} ${r.url} ${r.folder}`.toLowerCase().includes(needle)),
    );
    // Les doublons se lisent mieux côte à côte.
    return filter === "duplicates" ? found.sort((a, b) => b.copies - a.copies || a.url.localeCompare(b.url)) : found;
  }, [rows, filter, query]);

  const current = rows.find((r) => r.key === selected);
  const clearError = useCallback((message: string) => setError(message), []);

  return (
    <main className="main">
      <header className="header" data-tauri-drag-region>
        <h1>{t(`nav.${filter}`)}</h1>
        {counts && <span className="muted">{t("library.count", { count: visible.length })}</span>}
        <div className="spacer" data-tauri-drag-region />
        <input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t("library.search")}
          aria-label={t("library.search")}
        />
        {!!profiles?.length && (
          <select value={profileId} onChange={(e) => setProfileId(e.target.value)} aria-label={t("library.profile")}>
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.browserName} — {p.profileName}
              </option>
            ))}
          </select>
        )}
        <button className="button primary" onClick={() => setRound(round + 1)}>
          {t("library.refresh")}
        </button>
        {headerExtra}
      </header>

      {blocked.length > 0 && (
        <div className="banner notice">
          <span>{t("library.blocked", { names: blocked.join(", ") })}</span>
          <button className="button" onClick={() => openDiskAccessSettings().catch((e) => setError(String(e)))}>
            {t("ferry.openSettings")}
          </button>
          <button className="button" onClick={() => relaunch()}>
            {t("library.relaunch")}
          </button>
        </div>
      )}
      {error && <p className="banner notice">{error}</p>}

      {counts && library && (
        <div className="health">
          {(["all", "fix", "noIcon", "duplicates"] as const).map((key) => (
            <button key={key} className={filter === key ? "stat selected" : "stat"} onClick={() => onFilter(key)}>
              <strong>{counts[key]}</strong>
              <span className="muted small">{t(`nav.${key}`)}</span>
            </button>
          ))}
          <div className="health-notes muted small">
            {library.sync === "enabled" && <span className="chip">{t("library.syncOn")}</span>}
            {library.accountHidden && <span>{t("library.accountHidden")}</span>}
          </div>
        </div>
      )}

      <div className="library">
        {!library && !error && (
          <p className="empty">{profiles?.length === 0 ? t("library.noProfile") : t("ferry.reading")}</p>
        )}
        {library && visible.length === 0 && (
          <p className="empty">{query ? t("library.noMatch") : t("library.empty")}</p>
        )}
        {library && (
          <VirtualList
            items={visible}
            rowHeight={48}
            resetKey={`${profileId}/${filter}/${query}`}
            render={(r) => (
              <button
                key={r.key}
                className={r.key === selected ? "bookmark selected" : "bookmark"}
                onClick={() => setSelected(r.key)}
              >
                {r.hasIcon && icons[r.url] ? (
                  <img className="favicon" src={icons[r.url]} alt="" />
                ) : (
                  <Globe className="favicon muted" size={16} />
                )}
                <span className="row-text">
                  <span>{r.name || r.url}</span>
                  <span className="muted small">{r.url}</span>
                </span>
                {r.hasIcon === false && <span className="chip warning">{t("library.noIconChip")}</span>}
                {r.copies > 1 && <span className="chip warning">×{r.copies}</span>}
                {r.source === "account" && <span className="chip">{t("library.account")}</span>}
                <span className="folder muted small">{r.folder}</span>
              </button>
            )}
          />
        )}
        {current && profile && (
          <Inspector
            row={current}
            copies={rows.filter((r) => r.url === current.url && r.key !== current.key)}
            browserId={profile.browserId}
            icon={current.hasIcon ? icons[current.url] : undefined}
            onClose={() => setSelected(null)}
            onError={clearError}
          />
        )}
      </div>
    </main>
  );
}
