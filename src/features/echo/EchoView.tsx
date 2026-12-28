import { BrowserSelect } from "../../BrowserSelect";
import { ArrowRight } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { compareProfiles, readSources, type Comparison, type EchoItem, type EchoSummary, type ProfileRef, type UrlOptions } from "../../api";
import { errorMessage } from "../../errorMessage";
import { showToast } from "aervorn-ui";
import { VirtualList } from "../library/VirtualList";
import { EchoApply } from "./EchoApply";

type Mode = "merge" | "mirror";
type Match = "anywhere" | "sameFolder";
type Line = EchoItem & { removed: boolean; key: number };

const roots: Record<string, string> = { bookmark_bar: "echo.bar", other: "echo.other", synced: "echo.mobile" };

/** Le dernier choix, s'il existe toujours ; sinon `fallback`. */
const remembered = (key: string, profiles: ProfileRef[], fallback?: ProfileRef) =>
  profiles.find((p) => p.id === localStorage.getItem(key))?.id ?? fallback?.id ?? "";

/** Comparer une source et une cible, puis copier après confirmation. */
export function EchoView({ headerExtra, onWritten }: { headerExtra: ReactNode; onWritten: () => void }) {
  const { t } = useTranslation();
  const [profiles, setProfiles] = useState<ProfileRef[] | null>(null);
  const [sourceId, setSourceId] = useState("");
  const [targetId, setTargetId] = useState("");
  const [mode, setMode] = useState<Mode>("merge");
  const [match, setMatch] = useState<Match>("anywhere");
  const [options, setOptions] = useState<UrlOptions>({ ignoreScheme: false, ignoreWww: false, ignoreQuery: false });
  const [comparison, setComparison] = useState<Comparison | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [round, setRound] = useState(0);
  const [done, setDone] = useState<EchoSummary | null>(null);

  useEffect(() => {
    readSources().then(
      (sources) => {
        const list = sources.profiles;
        setProfiles(list);
        const source = remembered("echoSource", list, list[0]);
        setSourceId(source);
        // Par défaut, un autre navigateur si possible.
        const browser = source.split("/")[0];
        const other = list.find((p) => p.browserId !== browser) ?? list.find((p) => p.id !== source) ?? list[0];
        setTargetId(remembered("echoTarget", list, other));
      },
      (e) => setError(errorMessage(e, t)),
    );
  }, []);

  useEffect(() => {
    setComparison(null);
    setError(null);
    if (!sourceId || !targetId || sourceId === targetId) return;
    localStorage.setItem("echoSource", sourceId);
    localStorage.setItem("echoTarget", targetId);
    let stale = false;
    compareProfiles(sourceId, targetId, match, options).then(
      (result) => !stale && setComparison(result),
      (e) => !stale && setError(errorMessage(e, t)),
    );
    return () => {
      stale = true;
    };
  }, [sourceId, targetId, match, options, round, t]);

  useEffect(() => setDone(null), [sourceId, targetId, mode]);
  useEffect(() => {
    if (!done) return;
    showToast(
      [
        t("echo.doneAdded", { count: done.added }),
        done.removed > 0 && t("echo.doneRemoved", { count: done.removed }),
        done.iconsCopied > 0 && t("echo.doneIcons", { count: done.iconsCopied }),
        done.iconsMissing > 0 && t("echo.doneMissing", { count: done.iconsMissing }),
        done.iconsNote && t(`echo.note_${done.iconsNote}`),
        t("echo.doneBackup"),
      ]
        .filter(Boolean)
        .join(" "),
    );
  }, [done, t]);

  const source = profiles?.find((p) => p.id === sourceId);
  const target = profiles?.find((p) => p.id === targetId);

  const lines: Omit<Line, "key">[] = !comparison
    ? []
    : mode === "merge"
      ? comparison.merge.toAdd.map((item) => ({ ...item, removed: false }))
      : [
          ...comparison.mirror.toRemove.map((item) => ({ ...item, removed: true })),
          ...comparison.mirror.toAdd.map((item) => ({ ...item, removed: false })),
        ];
  const keyed = lines.map((line, key) => ({ ...line, key }));
  const place = (item: EchoItem) => [roots[item.root] ? t(roots[item.root]) : item.root, ...item.path].join(" / ");

  const card = (label: "source" | "target", value: string, change: (id: string) => void) => (
    <div className={`echo-card ${label}`}>
      <span className="muted small">{t(`echo.${label}`)}</span>
      <BrowserSelect
        value={value}
        label={t(`echo.${label}`)}
        options={(profiles ?? []).map((p) => ({ id: p.id, browserId: p.browserId, label: `${p.browserName} — ${p.profileName}` }))}
        onChange={change}
      />
    </div>
  );

  const segmented = <V extends Mode | Match>(value: V, values: readonly V[], change: (v: V) => void, label: string) => (
    <div className="segmented" role="group" aria-label={t(label)}>
      {values.map((v) => (
        <button key={v} className={value === v ? "selected" : ""} aria-pressed={value === v} onClick={() => change(v)}>
          {t(`echo.${v as Mode | Match}`)}
        </button>
      ))}
    </div>
  );

  const option = (key: keyof UrlOptions) => (
    <label className="check">
      <input type="checkbox" checked={options[key]} onChange={(e) => setOptions({ ...options, [key]: e.target.checked })} />
      {t(`echo.${key}`)}
    </label>
  );

  const stat = (value: number, label: string) => (
    <div className="stat">
      <strong>{value}</strong>
      <span className="muted small">{t(`echo.${label}`)}</span>
    </div>
  );

  return (
    <main className="main">
      <header className="header" data-tauri-drag-region>
        <h1>Echo</h1>
        <span className="muted">{t("echo.subtitle")}</span>
        <div className="spacer" data-tauri-drag-region />
        <button className="button primary" onClick={() => setRound(round + 1)}>
          {t("library.refresh")}
        </button>
        {headerExtra}
      </header>

      <div className="echo-route">
        {card("source", sourceId, setSourceId)}
        <ArrowRight size={20} className="muted" />
        {card("target", targetId, setTargetId)}
      </div>

      <div className="scan">
        {segmented(mode, ["merge", "mirror"] as const, setMode, "echo.modeLabel")}
        {mode === "merge" && (
          <>
            {segmented(match, ["anywhere", "sameFolder"] as const, setMatch, "echo.matchLabel")}
            <span className="muted small">{t("echo.ignore")}</span>
            {option("ignoreScheme")}
            {option("ignoreWww")}
            {option("ignoreQuery")}
          </>
        )}
      </div>
      <p className="echo-hint muted small">
        {t(`echo.${mode}Hint`)}
        {mode === "merge" && ` ${t(`echo.${match}Hint`)}`}
        {mode === "merge" && options.ignoreQuery && ` ${t("echo.queryHint")}`}
      </p>

      {error && <p className="banner notice">{error}</p>}
      {sourceId && sourceId === targetId && <p className="banner notice">{t("write.sameProfile")}</p>}
      {comparison?.targetSync === "enabled" && <p className="banner notice">{t("echo.sync")}</p>}


      {comparison && (
        <div className="health">
          {stat(comparison.sourceCount, "inSource")}
          {mode === "merge" ? (
            <>
              {stat(comparison.merge.toAdd.length, "toAdd")}
              {stat(comparison.merge.alreadyPresent, "present")}
              {stat(comparison.merge.newFolders, "newFolders")}
            </>
          ) : (
            <>
              {stat(comparison.mirror.toAdd.length, "toAdd")}
              {stat(comparison.mirror.toRemove.length + comparison.mirror.nonWebToRemove, "toRemove")}
              {stat(comparison.mirror.unchanged, "unchanged")}
            </>
          )}
          <div className="health-notes muted small">
            {comparison.ignored > 0 && <span>{t("echo.ignored", { count: comparison.ignored })}</span>}
            {mode === "merge" && comparison.merge.sourceDuplicates > 0 && (
              <span>{t("echo.duplicates", { count: comparison.merge.sourceDuplicates })}</span>
            )}
            {mode === "mirror" && comparison.mirror.foldersToAdd + comparison.mirror.foldersToRemove > 0 && (
              <span>
                {t("echo.folders", { added: comparison.mirror.foldersToAdd, removed: comparison.mirror.foldersToRemove })}
              </span>
            )}
            {mode === "mirror" && comparison.mirror.nonWebToRemove > 0 && (
              <span>{t("echo.nonWeb", { count: comparison.mirror.nonWebToRemove })}</span>
            )}
          </div>
        </div>
      )}

      <div className="library">
        {!comparison && !error && sourceId !== targetId && (
          <p className="empty">{profiles?.length === 0 ? t("library.noProfile") : t("ferry.reading")}</p>
        )}
        {comparison && lines.length === 0 && (
          <p className="empty">
            {t(
              mode === "merge"
                ? "echo.nothingToAdd"
                : comparison.mirror.identical
                  ? "echo.identical"
                  : "echo.orderOnly",
            )}
          </p>
        )}
        {comparison && (
          <VirtualList
            items={keyed}
            rowHeight={48}
            resetKey={`${sourceId}/${targetId}/${mode}`}
            render={(line) => (
              <div className="bookmark" key={line.key}>
                <span className={line.removed ? "chip removing" : "chip found"}>
                  {t(line.removed ? "echo.removedChip" : "echo.addedChip")}
                </span>
                <span className="row-text">
                  <span>{line.name || line.url}</span>
                  <span className="muted small">{line.url}</span>
                </span>
                <span className="folder muted small" title={place(line)}>
                  {place(line)}
                </span>
              </div>
            )}
          />
        )}
      </div>

      {comparison && source && target && (
        <EchoApply
          key={`${sourceId}/${targetId}/${mode}`}
          source={source}
          target={target}
          comparison={comparison}
          mirror={mode === "mirror"}
          match={match}
          options={options}
          onDone={(summary) => {
            setDone(summary);
            setRound((n) => n + 1);
            onWritten();
          }}
        />
      )}
    </main>
  );
}
