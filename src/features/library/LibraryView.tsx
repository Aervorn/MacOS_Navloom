import { showToast } from "aervorn-ui";
import { BrowserSelect } from "../../BrowserSelect";
import { FileDown, Globe, TriangleAlert } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useState, type CSSProperties, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import { errorMessage } from "../../errorMessage";
import {
  openDiskAccessSettings,
  readFavicons,
  readLibrary,
  readSources,
  relaunch,
  saveReport,
  type Entry,
  type Finding,
  type IconResult,
  type Library,
  type ProfileRef,
} from "../../api";
import { filterColors } from "../../filterColors";
import { BasketBar } from "./BasketBar";
import { extraCopies, reasonFor, setMarkedCount } from "./basket";
import { IconBar } from "./IconBar";
import { Inspector } from "./Inspector";
import { linkReport, reasonText } from "./report";
import { ScanProgress } from "./ScanProgress";
import { useIconSearch } from "./useIconSearch";
import { useLinkCheck } from "./useLinkCheck";
import { VirtualList } from "./VirtualList";

export type Filter = "all" | "fix" | "noIcon" | "duplicates" | "dead";
/** `null` : pas encore vérifié. */
export type Counts = Record<Filter, number | null>;
export type Row = Entry & { key: string; finding?: Finding; search?: IconResult };
type Category = Finding["category"];

const matches: Record<Filter, (e: Row) => boolean> = {
  all: () => true,
  fix: (e) => e.hasIcon === false || e.copies > 1 || e.finding?.category === "dead",
  noIcon: (e) => e.hasIcon === false,
  duplicates: (e) => e.copies > 1,
  dead: (e) => !!e.finding,
};

interface Props {
  filter: Filter;
  onFilter: (filter: Filter) => void;
  onCounts: (counts: Counts | null) => void;
  headerExtra: ReactNode;
  /** Change quand un autre écran a modifié les fichiers. */
  revision: number;
  /** La place de la liste des navigateurs dans la barre latérale. */
  profileSlot: HTMLElement | null;
  /** Faux sous un autre écran : la liste est grisée. */
  active: boolean;
  /** Ouvre la page qui explique la synchro des favoris. */
  onSyncHelp: () => void;
}

export function LibraryView({ filter, onFilter, onCounts, headerExtra, revision, profileSlot, active, onSyncHelp }: Props) {
  const { t, i18n } = useTranslation();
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
  const [category, setCategory] = useState<Category>("dead");
  const clearError = useCallback((message: string) => setError(message), []);
  const links = useLinkCheck(profileId, clearError);
  const checkLinks = () => {
    setError(null); // « Pas de connexion » ne doit pas rester après une vérification réussie
    void links.start();
  };
  const search = useIconSearch(profileId, clearError);
  const checking = links.progress !== null || search.progress !== null;
  const findings = links.result?.findings;
  const [marked, setMarked] = useState<Set<string>>(new Set());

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
      (e) => !stale && setError(errorMessage(e, t)),
    );
    return () => {
      stale = true;
    };
  }, [round, revision]);

  useEffect(() => {
    if (!profile) return;
    let stale = false;
    setError(null);
    setLibrary(null);
    setSelected(null);
    // Les favoris sont relus : ce qui était marqué n'est peut-être plus vrai.
    setMarked(new Set());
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
      (e) => !stale && setError(errorMessage(e, t)),
    );
    return () => {
      stale = true;
    };
    // `profile` est recréé à chaque lecture des sources : « Actualiser » relit donc aussi les favoris.
  }, [profile]);

  const rows = useMemo<Row[]>(
    () =>
      (library?.entries ?? []).map((e, i) => ({
        ...e,
        key: `${e.source}/${e.nodeId}/${i}`,
        finding: findings?.get(e.url),
        search: e.hasIcon === false ? search.icons?.get(e.url) : undefined,
      })),
    [library, findings, search.icons],
  );
  // Un lien revérifié peut répondre à nouveau : il n'y a plus de raison de le supprimer.
  const basket = useMemo(
    () => new Set(rows.filter((r) => marked.has(r.key) && reasonFor(r)).map((r) => r.key)),
    [rows, marked],
  );
  useEffect(() => setMarkedCount(basket.size), [basket]);
  const counts = useMemo<Counts | null>(
    () =>
      library && {
        all: rows.length,
        fix: rows.filter(matches.fix).length,
        noIcon: rows.filter(matches.noIcon).length,
        duplicates: rows.filter(matches.duplicates).length,
        // La tuile et la barre latérale comptent les morts, pas les « à vérifier ».
        dead: findings ? rows.filter((r) => r.finding?.category === "dead").length : null,
      },
    [library, rows, findings],
  );
  useEffect(() => onCounts(counts), [counts, onCounts]);

  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const found = rows.filter(
      (r) =>
        matches[filter](r) &&
        (filter !== "dead" || r.finding?.category === category) &&
        (!needle || `${r.name} ${r.url} ${r.folder}`.toLowerCase().includes(needle)),
    );
    // Les doublons se lisent mieux côte à côte.
    return filter === "duplicates" ? found.sort((a, b) => b.copies - a.copies || a.url.localeCompare(b.url)) : found;
  }, [rows, filter, query, category]);

  // Largeur de la colonne des dossiers : celle du plus long, sans dépasser la moitié de la ligne.
  const folderWidth = useMemo(() => `${Math.min(56, Math.max(12, ...visible.map((r) => r.folder.length))) + 1}ch`, [visible]);

  // Changer de vue ferme le détail : il parlait d'un favori choisi dans la vue précédente.
  useLayoutEffect(() => setSelected(null), [filter, category]);
  const current = visible.find((r) => r.key === selected);
  const toggle = (key: string) => {
    const next = new Set(basket);
    if (!next.delete(key)) next.add(key);
    setMarked(next);
  };
  const bulk =
    filter === "duplicates"
      ? extraCopies(rows, basket)
      : filter === "dead" && category === "dead"
        ? rows.filter((r) => reasonFor(r) === "dead")
        : [];
  const addBulk = () => setMarked(new Set([...basket, ...bulk.map((r) => r.key)]));
  const exportReport = () => {
    const date = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long", timeStyle: "short" }).format(new Date());
    const name = `${profile?.browserName} — ${profile?.profileName}`;
    saveReport(t("links.file"), linkReport(rows, findings!, name, t, date)).catch((e) => setError(errorMessage(e, t)));
  };

  return (
    <main className="main">
      {profileSlot &&
        !!profiles?.length &&
        createPortal(
          <BrowserSelect
            disabled={!active || checking}
            value={profileId}
            label={t("library.profile")}
            options={profiles.map((p) => ({ id: p.id, browserId: p.browserId, label: `${p.browserName} — ${p.profileName}` }))}
            onChange={setProfileId}
          />,
          profileSlot,
        )}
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
        <button className="button primary" disabled={checking} onClick={() => setRound(round + 1)}>
          {t("library.refresh")}
        </button>
        {headerExtra}
      </header>

      {blocked.length > 0 && (
        <div className="banner notice">
          <span>{t("library.blocked", { names: blocked.join(", ") })}</span>
          <button className="button" onClick={() => openDiskAccessSettings().catch((e) => setError(errorMessage(e, t)))}>
            {t("ferry.openSettings")}
          </button>
          <button className="button" onClick={() => relaunch()}>
            {t("library.relaunch")}
          </button>
        </div>
      )}
      {error && <p className="banner notice">{error}</p>}

      {counts && library && (
        <div className="health tools">
          {(["all", "fix", "noIcon", "duplicates", "dead"] as const).map((key) => (
            <button
              key={key}
              className={filter === key ? "stat tool selected" : "stat tool"}
              style={{ "--tool": filterColors[key] } as CSSProperties}
              onClick={() => onFilter(key)}
            >
              <strong>{counts[key] ?? "—"}</strong>
              <span className="muted small">{t(`nav.${key}`)}</span>
            </button>
          ))}
          <div className="health-notes muted small">
            {library.sync === "enabled" && (
              <button className="sync-note" title={t("library.syncHelp")} onClick={onSyncHelp}>
                <TriangleAlert size={13} />
                {t("library.syncOn")}
              </button>
            )}
            {bulk.some((r) => !basket.has(r.key)) && (
              <button
                className="button"
                title={filter === "duplicates" ? t("basket.addExtraHint") : undefined}
                onClick={addBulk}
              >
                {t(filter === "duplicates" ? "basket.addExtra" : "basket.addDead", { count: bulk.length })}
              </button>
            )}
            {library.accountHidden && <span>{t("library.accountHidden")}</span>}
          </div>
        </div>
      )}

      {library && filter === "dead" && (
        <div className="scan">
          {links.progress ? (
            <ScanProgress
              progress={links.progress}
              label={links.progress.pass === 1 ? "links.checking" : "links.retrying"}
              onStop={links.stop}
            />
          ) : links.result ? (
            <>
              <div className="segmented" role="group">
                {(["dead", "uncertain", "moved"] as const).map((key) => (
                  <button
                    key={key}
                    className={category === key ? "selected" : ""}
                    aria-pressed={category === key}
                    onClick={() => setCategory(key)}
                  >
                    {t(`links.${key}`)} {rows.filter((r) => r.finding?.category === key).length}
                  </button>
                ))}
              </div>
              <span className="muted small">{t("links.checked", { count: links.result.checked })}</span>
              <div className="spacer" />
              <button className="button with-icon" onClick={exportReport}>
                <FileDown size={14} />
                {t("ferry.export")}
              </button>
              <button className="button" onClick={checkLinks}>
                {t("links.again")}
              </button>
            </>
          ) : (
            <>
              <span className="muted">{t("links.intro")}</span>
              <div className="spacer" />
              <button className="button primary" onClick={checkLinks}>
                {t("links.start")}
              </button>
            </>
          )}
        </div>
      )}

      {library && profile && filter === "noIcon" && (
        <IconBar
          search={search}
          rows={rows}
          profileId={profile.id}
          profileName={`${profile.browserName} — ${profile.profileName}`}
          onWritten={(count) => {
            showToast(t("icons.done", { count }));
            setRound((n) => n + 1);
          }}
          onError={clearError}
        />
      )}

      <div className="library">
        {!library && !error && (
          <p className="empty">{profiles?.length === 0 ? t("library.noProfile") : t("ferry.reading")}</p>
        )}
        {library && visible.length === 0 && (
          <p className="empty">{query ? t("library.noMatch") : filter === "dead" && !links.result ? "" : t("library.empty")}</p>
        )}
        {library && (
          <VirtualList
            items={visible}
            rowHeight={48}
            resetKey={`${profileId}/${filter}/${category}/${query}`}
            render={(r) => (
              <button
                key={r.key}
                className={r.key === selected ? "bookmark selected" : "bookmark"}
                onClick={() => setSelected(r.key)}
              >
                {r.hasIcon && icons[r.url] ? (
                  <img className="favicon" src={icons[r.url]} alt="" />
                ) : r.search?.preview ? (
                  <img className="favicon" src={r.search.preview} alt="" />
                ) : (
                  <Globe className="favicon muted" size={16} />
                )}
                <span className="row-text">
                  <span>{r.name || r.url}</span>
                  <span className="muted small">{r.url}</span>
                </span>
                {basket.has(r.key) && <span className="chip removing">{t("basket.chip")}</span>}
                {r.hasIcon === false && (
                  <span
                    className={r.search?.status === "found" ? "chip found" : "chip warning"}
                    title={r.search ? reasonText(r.search, t) : undefined}
                  >
                    {r.search ? t(`icons.chip_${r.search.status}`) : t("library.noIconChip")}
                  </span>
                )}
                {r.finding && (
                  <span className="chip warning" title={reasonText(r.finding, t)}>
                    {t(`links.chip_${r.finding.category}`)}
                  </span>
                )}
                {r.copies > 1 && <span className="chip warning">×{r.copies}</span>}
                {r.source === "account" && <span className="chip">{t("library.account")}</span>}
                <span className="folder muted small" style={{ width: folderWidth }} title={r.folder}>{r.folder}</span>
              </button>
            )}
          />
        )}
        {current && profile && (
          <Inspector
            row={current}
            copies={rows.filter((r) => r.url === current.url && r.key !== current.key)}
            browserId={profile.browserId}
            icon={current.hasIcon ? icons[current.url] : (current.search?.preview ?? undefined)}
            inBasket={basket.has(current.key)}
            onBasket={reasonFor(current) ? () => toggle(current.key) : undefined}
            onClose={() => setSelected(null)}
            onError={clearError}
          />
        )}
      </div>

      {profile && (
        <BasketBar
          rows={rows}
          basket={basket}
          profileId={profile.id}
          profileName={`${profile.browserName} — ${profile.profileName}`}
          onClear={() => setMarked(new Set())}
          onDone={(count) => {
            showToast(t("basket.done", { count }));
            setMarked(new Set());
            setRound((n) => n + 1);
          }}
        />
      )}
    </main>
  );
}
