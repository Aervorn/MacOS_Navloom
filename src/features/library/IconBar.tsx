import { FileDown } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { saveReport, writeIcons } from "../../api";
import { useWriteStatus } from "../../useWriteStatus";
import { writeError } from "../../writeError";
import type { Row } from "./LibraryView";
import { iconReport } from "./report";
import { ScanProgress } from "./ScanProgress";
import type { useIconSearch } from "./useIconSearch";

interface Props {
  search: ReturnType<typeof useIconSearch>;
  rows: Row[];
  profileId: string;
  profileName: string;
  onWritten: (count: number) => void;
  onError: (message: string) => void;
}

/** Chercher, regarder ce qui a été trouvé, puis seulement écrire. */
export function IconBar({ search, rows, profileId, profileName, onWritten, onError }: Props) {
  const { t, i18n } = useTranslation();
  const [confirming, setConfirming] = useState(false);
  const [writing, setWriting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const status = useWriteStatus(confirming ? profileId : null);
  const { icons, progress } = search;

  const count = (kind: "found" | "none" | "failed") => rows.filter((r) => icons?.get(r.url)?.status === kind).length;
  const found = count("found");

  const write = async () => {
    setWriting(true);
    setError(null);
    try {
      const written = await writeIcons(profileId);
      setConfirming(false);
      search.clear();
      onWritten(written);
    } catch (e) {
      setError(writeError(e, t));
    } finally {
      setWriting(false);
    }
  };

  const exportReport = () => {
    const date = new Intl.DateTimeFormat(i18n.language, { dateStyle: "long", timeStyle: "short" }).format(new Date());
    saveReport(t("icons.file"), iconReport(rows, icons!, profileName, t, date)).catch((e) => onError(String(e)));
  };

  return (
    <div className="scan">
      {progress ? (
        <ScanProgress progress={progress} label={progress.pass === 1 ? "icons.searching" : "links.retrying"} onStop={search.stop} />
      ) : icons ? (
        <>
          <span>
            <strong>{t("icons.foundCount", { count: found })}</strong>
            <span className="muted">
              {" "}
              · {t("icons.noneCount", { count: count("none") })} · {t("icons.failedCount", { count: count("failed") })}
            </span>
          </span>
          <div className="spacer" />
          <button className="button with-icon" onClick={exportReport}>
            <FileDown size={14} />
            {t("ferry.export")}
          </button>
          <button className="button" onClick={search.start}>
            {t("icons.again")}
          </button>
          <button className="button primary" disabled={!found} onClick={() => (setError(null), setConfirming(true))}>
            {t("icons.write")}
          </button>
        </>
      ) : (
        <>
          <span className="muted">{t("icons.intro")}</span>
          <div className="spacer" />
          <button className="button primary" disabled={!rows.some((r) => r.hasIcon === false)} onClick={search.start}>
            {t("icons.start")}
          </button>
        </>
      )}

      {confirming && (
        <div className="backdrop" onKeyDown={(e) => e.key === "Escape" && !writing && setConfirming(false)}>
          <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="icons-title">
            <h3 id="icons-title">{t("icons.confirmTitle", { count: found })}</h3>
            <p className="muted">{profileName}</p>
            <p>{t("icons.backup")}</p>
            {status?.running && <p className="notice">{t("write.running")}</p>}
            {error && <p className="notice">{error}</p>}
            <div className="dialog-actions">
              <button className="button" autoFocus disabled={writing} onClick={() => setConfirming(false)}>
                {t("transfer.cancel")}
              </button>
              <button className="button primary" disabled={!status || status.running || writing} onClick={write}>
                {t("icons.write")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
