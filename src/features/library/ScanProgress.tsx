import { useTranslation } from "react-i18next";
import type { LinkProgress } from "../../api";

export function ScanProgress({ progress, label, onStop }: { progress: LinkProgress; label: string; onStop: () => void }) {
  const { t } = useTranslation();
  return (
    <>
      <div className="scan-status">
        <span>{t(label, { done: progress.done, total: progress.total })}</span>
        <progress value={progress.done} max={progress.total || 1} />
        <span className="muted small scan-url">{progress.url}</span>
      </div>
      <button className="button" onClick={onStop}>
        {t("links.stop")}
      </button>
    </>
  );
}
