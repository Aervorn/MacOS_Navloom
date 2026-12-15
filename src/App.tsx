import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { useTranslation } from "react-i18next";
import { Archive, CircleHelp, Copy, ImageOff, Library, Link2Off, Moon, Radio, RefreshCw, Settings, Ship, Sun, Wrench } from "lucide-react";
import { AboutDialog } from "./AboutDialog";
import { GuideView } from "./features/guide/GuideView";
import { setMenuLanguage } from "./api";
import { EchoView } from "./features/echo/EchoView";
import { BackupsView } from "./features/backups/BackupsView";
import { FerryView } from "./features/ferry/FerryView";
import { SettingsView } from "./features/settings/SettingsView";
import { filterColors } from "./filterColors";
import { UpdateDialog } from "./UpdateDialog";
import { useUpdater } from "./useUpdater";
import { applyAppearance, savedAppearance, type AppearanceChoice } from "./preferences";
import { LibraryView, type Counts, type Filter } from "./features/library/LibraryView";

/** Une entrée de la barre latérale. */
function Nav(props: {
  icon: typeof Library;
  color?: string;
  label: string;
  count?: number | null;
  /** Pied de barre : texte atténué, comme dans Flux. */
  footer?: boolean;
  selected: boolean;
  onClick: () => void;
}) {
  const { icon: Icon } = props;
  return (
    <button className={["nav", props.footer && "footer", props.selected && "selected"].filter(Boolean).join(" ")} aria-current={props.selected ? "page" : undefined} onClick={props.onClick}>
      <Icon size={15} color={props.color} strokeWidth={props.footer ? 1.75 : 2} />
      {props.label}
      {!!props.count && <span className="count">{props.count}</span>}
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
  const updater = useUpdater();
  const [aboutOpen, setAboutOpen] = useState(false);
  // Le menu de macOS (À propos, Réglages ⌘,, Rechercher les mises à jour).
  const checkNow = updater.check;
  useEffect(() => {
    const unlisten = listen<string>("menu", ({ payload }) => {
      if (payload === "about") setAboutOpen(true);
      else if (payload === "settings") setView("settings");
      else if (payload === "check-updates") checkNow();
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
  useEffect(() => applyAppearance(savedAppearance()), []);
  const dark = appearance === "system" ? window.matchMedia("(prefers-color-scheme: dark)").matches : appearance === "dark";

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
        {/* Place des boutons rouge/jaune/vert, puis le nom de l'app comme dans Flux */}
        <div className="titlebar-space" data-tauri-drag-region />
        <div className="brand" data-tauri-drag-region>Navloom</div>
        <div className="label">{t("nav.bookmarks")}</div>
        <div className="sidebar-profile" ref={setProfileSlot} />
        {bookmarkNav("all", Library)}
        {bookmarkNav("fix", Wrench)}
        {bookmarkNav("noIcon", ImageOff)}
        {bookmarkNav("duplicates", Copy)}
        {bookmarkNav("dead", Link2Off)}
        <div className="label">{t("nav.between")}</div>
        <Nav icon={Radio} color="#f59e0b" label="Echo" selected={view === "echo"} onClick={() => setView("echo")} />
        <Nav icon={Ship} color="#818cf8" label="Ferry" count={tabCount} selected={view === "ferry"} onClick={() => setView("ferry")} />
        <div className="spacer" />
        <div className="sidebar-separator" role="separator" />
        <Nav footer icon={CircleHelp} label={t("nav.guide")} selected={view === "guide"} onClick={() => setView("guide")} />
        <Nav footer icon={Archive} label={t("nav.backups")} selected={view === "backups"} onClick={() => setView("backups")} />
        <Nav footer icon={Settings} label={t("nav.settings")} selected={view === "settings"} onClick={() => setView("settings")} />
        <button
          className={updater.version ? "nav footer update" : "nav footer"}
          disabled={!updater.enabled || updater.checking}
          title={t(updater.enabled ? "update.check" : "update.disabled")}
          onClick={updater.version ? updater.open : updater.check}
        >
          <RefreshCw size={15} strokeWidth={1.75} />
          {updater.version
            ? t("update.row", { version: updater.version })
            : updater.checking
              ? t("update.checking")
              : t("nav.version")}
          <span className="count">{version}</span>
        </button>
        <div className="app-card">
          <span className="monogram">Nv</span>
          <div>
            <strong>Navloom</strong>
            <div className="muted small">{counts?.all != null ? t("nav.summary", { count: counts.all }) : "\u00a0"}</div>
          </div>
        </div>
      </nav>

      {/* Les deux écrans restent montés : on retrouve ses cases cochées en revenant. */}
      <div className="view" hidden={view !== filter}>
        <LibraryView filter={filter} onFilter={showFilter} onCounts={setCounts} headerExtra={themeButton} revision={revision} profileSlot={profileSlot} active={view === filter} onSyncHelp={() => setView("guide")} />
      </div>
      <div className="view" hidden={view !== "ferry"}>
        <FerryView onCount={setTabCount} headerExtra={themeButton} />
      </div>
      {view === "echo" && <EchoView headerExtra={themeButton} onWritten={() => setRevision((n) => n + 1)} />}
      {view === "settings" && <SettingsView updater={updater} version={version} appearance={appearance} onAppearance={chooseAppearance} headerExtra={themeButton} />}
      {view === "guide" && <GuideView headerExtra={themeButton} />}
      {view === "backups" && <BackupsView headerExtra={themeButton} onRestored={() => setRevision((n) => n + 1)} />}
      <UpdateDialog updater={updater} />
      {aboutOpen && <AboutDialog version={version} onClose={() => setAboutOpen(false)} />}
    </div>
  );
}
