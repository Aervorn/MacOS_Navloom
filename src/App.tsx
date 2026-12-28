import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { useTranslation } from "react-i18next";
import { Archive, CircleHelp, Copy, ImageOff, Library, Link2Off, Moon, Radio, RefreshCw, Settings, Ship, Sun, Wrench } from "lucide-react";
import { AboutDialog } from "./AboutDialog";
import { GuideView } from "./features/guide/GuideView";
import { openBackupFolder, setMenuLanguage } from "./api";
import { EchoView } from "./features/echo/EchoView";
import { BackupsView } from "./features/backups/BackupsView";
import { FerryView } from "./features/ferry/FerryView";
import { SettingsView } from "./features/settings/SettingsView";
import { filterColors, navColors } from "./filterColors";
import { Keys, Toaster } from "aervorn-ui";
import { UpdateDialog } from "./UpdateDialog";
import { useUpdater } from "./useUpdater";
import { applyAppearance, applyFont, applyTheme, savedAppearance, savedFont, savedTheme, type AppearanceChoice } from "./preferences";
import { LibraryView, type Counts, type Filter } from "./features/library/LibraryView";

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");
const onSystemDark = (changed: () => void) => {
  systemDark.addEventListener("change", changed);
  return () => systemDark.removeEventListener("change", changed);
};

/** Une entrée de la barre latérale. */
function Nav(props: {
  icon: typeof Library;
  color?: string;
  label: string;
  count?: number | null;
  /** Pied de barre : texte atténué, comme dans Flux. */
  footer?: boolean;
  /** Raccourci affiché à droite, en touches séparées (« ⌘, »). */
  shortcut?: string;
  selected: boolean;
  onClick: () => void;
}) {
  const { icon: Icon } = props;
  return (
    <button className={["nav", props.footer && "footer", props.selected && "selected"].filter(Boolean).join(" ")} aria-current={props.selected ? "page" : undefined} onClick={props.onClick}>
      <Icon size={15} color={props.color} strokeWidth={props.footer ? 1.75 : 2} />
      {props.label}
      {!!props.count && <span className="count">{props.count}</span>}
      {props.shortcut && <Keys combo={props.shortcut} />}
    </button>
  );
}

export default function App() {
  const { t, i18n } = useTranslation();
  const [tabCount, setTabCount] = useState<number | null>(null);
  const [counts, setCounts] = useState<Counts | null>(null);
  const [view, setView] = useState<Filter | "echo" | "ferry" | "backups" | "guide" | "settings">("all");
  const [revision, setRevision] = useState(0);
  const [version, setVersion] = useState("");
  const updater = useUpdater(version);
  const [aboutOpen, setAboutOpen] = useState(false);
  const closeAbout = useCallback(() => setAboutOpen(false), []);
  /** Le guide s'ouvre directement sur la partie « synchro ». */
  const [syncHelp, setSyncHelp] = useState(false);
  const showSyncHelp = () => {
    setSyncHelp(true);
    setView("guide");
  };
  // Le menu de macOS (À propos, Réglages ⌘,, Rechercher les mises à jour).
  const checkNow = updater.check;
  useEffect(() => {
    const unlisten = listen<string>("menu", ({ payload }) => {
      if (payload === "about") setAboutOpen(true);
      else if (payload === "settings") setView("settings");
      else if (payload === "check-updates") checkNow(true);
    });
    return () => void unlisten.then((off) => off());
  }, [checkNow]);
  useEffect(() => {
    setMenuLanguage(i18n.language).catch(() => {});
  }, [i18n.language]);
  const [profileSlot, setProfileSlot] = useState<HTMLDivElement | null>(null);
  useEffect(() => {
    getVersion().then(setVersion, () => {});
  }, []);
  // Le dernier filtre reste affiché sous Ferry : revenir aux favoris ne les relit pas.
  const [filter, setFilter] = useState<Filter>("all");
  const [appearance, setAppearance] = useState(savedAppearance);

  const chooseAppearance = (next: AppearanceChoice) => {
    setAppearance(next);
    applyAppearance(next);
  };
  // La fenêtre native reprend le choix enregistré.
  useEffect(() => {
    applyAppearance(savedAppearance());
    applyTheme(savedTheme());
    applyFont(savedFont());
  }, []);
  // macOS peut changer d'apparence pendant que l'app est ouverte : le bouton soleil / lune suit.
  const macOSDark = useSyncExternalStore(onSystemDark, () => systemDark.matches);
  const dark = appearance === "system" ? macOSDark : appearance === "dark";

  const showFilter = (next: Filter) => {
    setFilter(next);
    setView(next);
  };

  const themeButton = (
    <button className="icon-button" onClick={() => chooseAppearance(dark ? "light" : "dark")} aria-label={t("theme")} title={t("theme")}>
      {dark ? <Sun size={16} /> : <Moon size={16} />}
    </button>
  );

  const bookmarkNav = (key: Filter, icon: typeof Library) => (
    <Nav icon={icon} color={filterColors[key]} label={t(`nav.${key}`)} count={counts?.[key]} selected={view === key} onClick={() => showFilter(key)} />
  );

  return (
    <div className="shell">
      <nav className="sidebar">
        {/* Place des boutons rouge/jaune/vert de la fenêtre, et zone pour la déplacer */}
        <div className="titlebar-space" data-tauri-drag-region />
        <div className="sidebar-list">
          <div className="label">{t("nav.bookmarks")}</div>
          <div className="sidebar-profile" ref={setProfileSlot} />
          {bookmarkNav("all", Library)}
          {bookmarkNav("fix", Wrench)}
          {bookmarkNav("noIcon", ImageOff)}
          {bookmarkNav("duplicates", Copy)}
          {bookmarkNav("dead", Link2Off)}
          <div className="label">{t("nav.between")}</div>
          <Nav icon={Radio} color={navColors.echo} label="Echo" selected={view === "echo"} onClick={() => setView("echo")} />
          <Nav icon={Ship} color={navColors.ferry} label="Ferry" count={tabCount} selected={view === "ferry"} onClick={() => setView("ferry")} />
        </div>
        <div className="sidebar-footer">
          <Nav footer icon={CircleHelp} label={t("nav.guide")} selected={view === "guide"} onClick={() => (setSyncHelp(false), setView("guide"))} />
          <Nav footer icon={Archive} label={t("nav.backups")} selected={view === "backups"} onClick={() => setView("backups")} />
          <Nav footer icon={Settings} label={t("nav.settings")} shortcut="⌘," selected={view === "settings"} onClick={() => setView("settings")} />
          <button
            className={updater.version ? "nav footer update" : "nav footer"}
            disabled={!updater.enabled || updater.checking || updater.installing}
            title={updater.enabled ? t("settings.version", { version }) : t("update.disabled")}
            onClick={updater.version ? updater.open : () => updater.check()}
          >
            {updater.version ? <span className="update-dot" /> : <RefreshCw size={15} strokeWidth={1.75} />}
            <span className="nav-label">
              {/* Mêmes textes que Glypho ; « Version » seulement en développement, où les mises à jour sont coupées */}
              {updater.version
                ? t("update.row", { version: updater.version })
                : !updater.enabled
                  ? t("nav.version")
                  : updater.upToDate
                    ? t("update.rowUpToDate")
                    : t("update.rest")}
            </span>
            {!updater.version && <span className="count">{version}</span>}
          </button>
          <button className="app-card" title={t("nav.reveal")} onClick={() => void openBackupFolder().catch(() => undefined)}>
            <span className="monogram">Nv</span>
            <div>
              <strong>Navloom</strong>
              <div className="muted small">{counts?.all != null ? t("nav.summary", { count: counts.all }) : "\u00a0"}</div>
            </div>
          </button>
        </div>
      </nav>

      {/* Les deux écrans restent montés : on retrouve ses cases cochées en revenant. */}
      <div className="view" hidden={view !== filter}>
        <LibraryView filter={filter} onFilter={showFilter} onCounts={setCounts} headerExtra={themeButton} revision={revision} profileSlot={profileSlot} active={view === filter} onSyncHelp={showSyncHelp} />
      </div>
      <div className="view" hidden={view !== "ferry"}>
        <FerryView onCount={setTabCount} headerExtra={themeButton} />
      </div>
      {view === "echo" && <EchoView headerExtra={themeButton} onWritten={() => setRevision((n) => n + 1)} />}
      {view === "settings" && <SettingsView updater={updater} version={version} appearance={appearance} onAppearance={chooseAppearance} headerExtra={themeButton} />}
      {view === "guide" && <GuideView showSync={syncHelp} headerExtra={themeButton} />}
      {view === "backups" && <BackupsView headerExtra={themeButton} onRestored={() => setRevision((n) => n + 1)} />}
      <UpdateDialog updater={updater} current={version} />
      <Toaster />
      {aboutOpen && <AboutDialog version={version} onClose={closeAbout} />}
    </div>
  );
}
