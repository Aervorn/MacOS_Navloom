import { useState } from "react";
import { useTranslation } from "react-i18next";
import { removeBookmarks } from "../../api";
import { useWriteStatus } from "../../useWriteStatus";
import { writeError } from "../../writeError";
import { emptied, toRemoval } from "./basket";
import type { Row } from "./LibraryView";

interface Props {
  rows: Row[];
  basket: Set<string>;
  profileId: string;
  profileName: string;
  onClear: () => void;
  onDone: (count: number) => void;
}

/** Le panier : rien n'est écrit avant la confirmation. */
export function BasketBar({ rows, basket, profileId, profileName, onClear, onDone }: Props) {
  const { t } = useTranslation();
  const [confirming, setConfirming] = useState(false);
  const [writing, setWriting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const status = useWriteStatus(confirming ? profileId : null);

  const chosen = rows.filter((r) => basket.has(r.key));
  if (chosen.length === 0) return null;
  const lost = emptied(rows, basket);
  const blocked = status?.running ? "write.running" : status?.sync === "enabled" ? "write.sync" : null;

  const apply = async () => {
    setWriting(true);
    setError(null);
    try {
      await removeBookmarks(profileId, chosen.map(toRemoval));
      setConfirming(false);
      onDone(chosen.length);
    } catch (e) {
      setError(writeError(e, t));
    } finally {
      setWriting(false);
    }
  };

  return (
    <footer className="transfer">
      <div className="transfer-row">
        <strong>{t("basket.count", { count: chosen.length })}</strong>
        <div className="spacer" />
        <button className="button" onClick={onClear}>
          {t("basket.clear")}
        </button>
        <button className="button danger" onClick={() => (setError(null), setConfirming(true))}>
          {t("basket.review")}
        </button>
      </div>

      {confirming && (
        <div className="backdrop" onKeyDown={(e) => e.key === "Escape" && !writing && setConfirming(false)}>
          <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="basket-title">
            <h3 id="basket-title">{t("basket.title", { count: chosen.length })}</h3>
            <p className="muted">{profileName}</p>
            <ul className="removals">
              {chosen.map((r) => (
                <li key={r.key}>
                  <span>{r.name || r.url}</span>
                  <span className="muted small">{r.folder || t("library.noFolder")}</span>
                </li>
              ))}
            </ul>
            <p>{t("basket.backup")}</p>
            {lost.length > 0 && <p className="notice">{t("basket.lastCopy", { count: lost.length })}</p>}
            {blocked && <p className="notice">{t(blocked)}</p>}
            {status?.sync === "unknown" && <p className="notice">{t("basket.syncUnknown")}</p>}
            {error && <p className="notice">{error}</p>}
            <div className="dialog-actions">
              <button className="button" autoFocus disabled={writing} onClick={() => setConfirming(false)}>
                {t("transfer.cancel")}
              </button>
              <button className="button danger" disabled={!status || !!blocked || lost.length > 0 || writing} onClick={apply}>
                {t("basket.apply")}
              </button>
            </div>
          </div>
        </div>
      )}
    </footer>
  );
}
