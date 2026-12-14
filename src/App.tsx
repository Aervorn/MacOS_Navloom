import { useState } from "react";
import { useTranslation } from "react-i18next";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Archive, Copy, ImageOff, Library, Link2Off, Moon, Radio, Settings, Ship, Sun, Wrench } from "lucide-react";
import { FerryView } from "./features/ferry/FerryView";
import { LibraryView, type Counts, type Filter } from "./features/library/LibraryView";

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

/** Une entrée de la barre latérale. */
function Nav(props: {
  icon: typeof Library;
  color?: string;
  label: string;
  count?: number | null;
  selected: boolean;
  onClick: () => void;
}) {
  const { icon: Icon } = props;
  return (
    <button className={props.selected ? "nav selected" : "nav"} aria-current={props.selected ? "page" : undefined} onClick={props.onClick}>
      <Icon size={15} color={props.color} />
      {props.label}
      {!!props.count && <span className="count">{props.count}</span>}
    </button>
  );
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

export default function App() {
  const { t } = useTranslation();
  const [tabCount, setTabCount] = useState<number | null>(null);
  const [counts, setCounts] = useState<Counts | null>(null);
  const [view, setView] = useState<Filter | "ferry">("all");
  // Le dernier filtre reste affiché sous Ferry : revenir aux favoris ne les relit pas.
  const [filter, setFilter] = useState<Filter>("all");
  const [appearance, setAppearance] = useState(initialAppearance);

  const toggleAppearance = () => {
    const next = appearance === "dark" ? "light" : "dark";
    setAppearance(next);
    document.documentElement.dataset.appearance = next;
    localStorage.setItem("appearance", next);
    void getCurrentWindow().setTheme(next);
  };

  const showFilter = (next: Filter) => {
    setFilter(next);
    setView(next);
  };

  const themeButton = (
    <button className="icon-button" onClick={toggleAppearance} aria-label={t("theme")} title={t("theme")}>
      {appearance === "dark" ? <Sun size={16} /> : <Moon size={16} />}
    </button>
  );

  const bookmarkNav = (key: Filter, icon: typeof Library) => (
    <Nav icon={icon} label={t(`nav.${key}`)} count={counts?.[key]} selected={view === key} onClick={() => showFilter(key)} />
  );

  return (
    <div className="shell">
      <nav className="sidebar">
        <div className="titlebar-space" data-tauri-drag-region />
        <div className="label">{t("nav.bookmarks")}</div>
        {bookmarkNav("all", Library)}
        {bookmarkNav("fix", Wrench)}
        {bookmarkNav("noIcon", ImageOff)}
        {bookmarkNav("duplicates", Copy)}
        <Soon icon={Link2Off} label={t("nav.dead")} />
        <div className="label">{t("nav.between")}</div>
        <Soon icon={Radio} label="Echo" />
        <Nav icon={Ship} color="#818cf8" label="Ferry" count={tabCount} selected={view === "ferry"} onClick={() => setView("ferry")} />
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

      {/* Les deux écrans restent montés : on retrouve ses cases cochées en revenant. */}
      <div className="view" hidden={view === "ferry"}>
        <LibraryView filter={filter} onFilter={showFilter} onCounts={setCounts} headerExtra={themeButton} />
      </div>
      <div className="view" hidden={view !== "ferry"}>
        <FerryView onCount={setTabCount} headerExtra={themeButton} />
      </div>
    </div>
  );
}
