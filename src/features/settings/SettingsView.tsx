import { useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { Archive, RefreshCw, SlidersHorizontal } from "lucide-react";
import { useTranslation } from "react-i18next";
import {
  changeBackupFolder,
  cleanBackups,
  moveBackups,
  openBackupFolder,
  readSettings,
  setPruning,
  type SettingsState,
} from "../../api";
import { readFontFamilies } from "../../api";
import { applyFont, applyLanguage, applyTheme, savedFont, savedLanguage, savedTheme, THEMES, type AppearanceChoice, type LanguageChoice, type ThemeChoice } from "../../preferences";
import type { Updater } from "../../useUpdater";
import { writeError } from "../../writeError";
import { showToast } from "aervorn-ui";

interface Props {
  updater: Updater;
  version: string;
  appearance: AppearanceChoice;
  onAppearance: (choice: AppearanceChoice) => void;
  headerExtra: ReactNode;
}

/** De 1 à 100. Le brouillon permet d'effacer le champ avant de retaper un nombre. */
function NumberField({ value, onChange }: { value: number; onChange: (value: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <input
      type="number"
      min={1}
      max={100}
      value={draft ?? value}
      onBlur={() => setDraft(null)}
      onChange={(e) => {
        setDraft(e.target.value);
        const next = Number(e.target.value);
        if (Number.isInteger(next) && next >= 1 && next <= 100) onChange(next);
      }}
    />
  );
}

export function SettingsView({ updater, version, appearance, onAppearance, headerExtra }: Props) {
  const { t } = useTranslation();
  const [language, setLanguage] = useState(savedLanguage);
  const [theme, setTheme] = useState<ThemeChoice>(savedTheme);
  const [font, setFont] = useState(savedFont);
  const [fonts, setFonts] = useState<string[]>([]);
  useEffect(() => {
    readFontFamilies().then(setFonts).catch(() => setFonts([]));
  }, []);
  const [state, setState] = useState<SettingsState | null>(null);
  /** Sauvegardes restées dans l'ancien dossier, en attente d'une décision. */
  const [left, setLeft] = useState(0);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (message) showToast(message);
  }, [message]);

  const run = (action: () => Promise<unknown>) => {
    setMessage(null);
    setError(null);
    action().catch((e) => setError(writeError(e, t)));
  };
  useEffect(() => run(async () => setState(await readSettings())), []);

  const changeFolder = (useDefault: boolean) =>
    run(async () => {
      const count = await changeBackupFolder(useDefault);
      setLeft(count);
      setState(await readSettings());
    });

  const pruning = (change: Partial<SettingsState["settings"]>) =>
    run(async () => setState(await setPruning({ ...state!.settings, ...change })));

  const choice = <V extends string>(value: V, values: readonly V[], change: (v: V) => void, label: string) => (
    <div className="segmented" role="group" aria-label={label}>
      {values.map((v) => (
        <button key={v} className={value === v ? "selected" : ""} aria-pressed={value === v} onClick={() => change(v)}>
          {t(`settings.${v as AppearanceChoice | LanguageChoice}`)}
        </button>
      ))}
    </div>
  );

  const keep = (key: "keepBeforeWrite" | "keepBeforeRestore") => (
    <label className="setting-row">
      <span>{t(`settings.${key}`)}</span>
      <NumberField value={state!.settings[key]} onChange={(value) => void pruning({ [key]: value })} />
    </label>
  );

  const tint = (color: string) => ({ "--tint": `var(--settings-${color})` }) as CSSProperties;

  return (
    <main className="main">
      <header className="header" data-tauri-drag-region>
        <h1>{t("nav.settings")}</h1>
        <div className="spacer" data-tauri-drag-region />
        {headerExtra}
      </header>

      <div className="content settings">
        {error && <p className="banner notice">{error}</p>}

        <div className="settings-columns">
          <div className="settings-column">
            <section className="setting-panel" style={tint("blue")}>
              <h2>
                <SlidersHorizontal size={17} /> {t("settings.general")}
              </h2>
              <div className="setting-group">
                <span className="setting-title">{t("settings.groupAppearance")}</span>
                <div className="setting-row">
                  <span>{t("settings.appearance")}</span>
                  {choice<AppearanceChoice>(appearance, ["system", "light", "dark"], onAppearance, t("settings.appearance"))}
                </div>
                <div className="setting-row">
                  <span>{t("settings.theme")}</span>
                  <select
                    aria-label={t("settings.theme")}
                    value={theme}
                    onChange={(e) => {
                      const next = e.target.value as ThemeChoice;
                      setTheme(next);
                      applyTheme(next);
                    }}
                  >
                    {THEMES.map((id) => (
                      <option key={id} value={id}>
                        {t(`settings.theme_${id}`)}
                      </option>
                    ))}
                  </select>
                </div>
                <div className="setting-row">
                  <span>{t("settings.language")}</span>
                  {choice<LanguageChoice>(
                    language,
                    ["system", "fr", "en"],
                    (v) => (applyLanguage(v), setLanguage(v), setMessage(null)),
                    t("settings.language"),
                  )}
                </div>
              </div>
              <div className="setting-group">
                <span className="setting-title">{t("settings.groupFont")}</span>
                <div className="setting-row">
                  <span>{t("settings.uiFont")}</span>
                  <select
                    className="font-input"
                    aria-label={t("settings.uiFont")}
                    value={font}
                    onChange={(e) => {
                      setFont(e.target.value);
                      applyFont(e.target.value);
                    }}
                  >
                    <option value="">{t("settings.uiFontSystem")}</option>
                    {(font && !fonts.includes(font) ? [font, ...fonts] : fonts).map((f) => (
                      <option key={f} value={f}>
                        {f}
                      </option>
                    ))}
                  </select>
                </div>
                <span className="font-preview">{t("settings.uiFontSample")}</span>
              </div>
            </section>
          </div>

          <div className="settings-column">
            {state && (
              <section className="setting-panel" style={tint("purple")}>
                <h2>
                  <Archive size={17} /> {t("nav.backups")}
                </h2>
                <div className="setting-group">
                  <div className="setting-row">
                    <span>{t("settings.folder")}</span>
                    <input className="setting-path-field" readOnly value={state.folder} title={state.folder} aria-label={t("settings.folder")} />
                  </div>
                  <div className="setting-inline">
                    <button className="button" onClick={() => changeFolder(false)}>
                      {t("settings.choose")}
                    </button>
                    <button className="button" disabled={!state.settings.backupDirectory} onClick={() => changeFolder(true)}>
                      {t("settings.default")}
                    </button>
                    <button className="button" onClick={() => run(openBackupFolder)}>
                      {t("settings.show")}
                    </button>
                  </div>
                  {left > 0 && (
                    <>
                      <span className="notice">{t("settings.left", { count: left })}</span>
                      <div className="setting-inline">
                        <button className="button" onClick={() => setLeft(0)}>
                          {t("settings.keepThere")}
                        </button>
                        <button
                          className="button primary"
                          onClick={() =>
                            run(async () => {
                              const count = await moveBackups();
                              setLeft(0);
                              setMessage(t("settings.moved", { count }));
                            })
                          }
                        >
                          {t("settings.move")}
                        </button>
                      </div>
                    </>
                  )}
                </div>
                <div className="setting-group">
                  <label className="setting-toggle">
                    <input type="checkbox" checked={state.settings.autoPrune} onChange={(e) => pruning({ autoPrune: e.target.checked })} />
                    <span>{t("settings.autoPrune")}</span>
                  </label>
                  {state.settings.autoPrune && (
                    <>
                      {keep("keepBeforeWrite")}
                      {keep("keepBeforeRestore")}
                      <div className="setting-row">
                        <span className="setting-footer">{t("settings.cleanHint")}</span>
                        <button
                          className="button"
                          onClick={() =>
                            run(async () => {
                              const count = await cleanBackups();
                              setMessage(count ? t("settings.cleaned", { count }) : t("settings.nothing"));
                            })
                          }
                        >
                          {t("settings.clean")}
                        </button>
                      </div>
                    </>
                  )}
                </div>
                <p className="setting-footer">{t("settings.hint")}</p>
              </section>
            )}

            <section className="setting-panel" style={tint("green")}>
              <h2>
                <RefreshCw size={17} /> {t("settings.updates")}
              </h2>
              <div className="setting-group">
                <div className="setting-row">
                  <span className="row-text">
                    <span>{t("settings.version", { version })}</span>
                    {!updater.enabled && <span className="setting-footer">{t("update.disabled")}</span>}
                  </span>
                  <button className="button" disabled={!updater.enabled || updater.checking} onClick={() => updater.check(true)}>
                    {t(updater.checking ? "update.checking" : "update.check")}
                  </button>
                </div>
                <label className="setting-toggle">
                  <input type="checkbox" checked={updater.auto} disabled={!updater.enabled} onChange={(e) => updater.setAuto(e.target.checked)} />
                  <span>{t("settings.autoUpdate")}</span>
                </label>
              </div>
            </section>
          </div>
        </div>
      </div>
    </main>
  );
}
