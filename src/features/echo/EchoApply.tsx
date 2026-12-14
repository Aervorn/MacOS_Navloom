import { useState } from "react";
import { useTranslation } from "react-i18next";
import { applyEcho, type Comparison, type EchoRequest, type EchoSummary, type ProfileRef } from "../../api";
import { useWriteStatus } from "../../useWriteStatus";
import { writeError } from "../../writeError";

interface Props {
  source: ProfileRef;
  target: ProfileRef;
  comparison: Comparison;
  mirror: boolean;
  match: EchoRequest["mode"];
  options: EchoRequest["options"];
  onDone: (summary: EchoSummary) => void;
}

/** La barre de copie : rien n'est écrit avant la confirmation. */
export function EchoApply({ source, target, comparison, mirror, match, options, onDone }: Props) {
  const { t } = useTranslation();
  const [copyIcons, setCopyIcons] = useState(true);
  const [confirming, setConfirming] = useState(false);
  const [writing, setWriting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const status = useWriteStatus(confirming ? target.id : null);

  const added = mirror ? comparison.mirror.toAdd.length : comparison.merge.toAdd.length;
  const removed = mirror ? comparison.mirror.toRemove.length + comparison.mirror.nonWebToRemove : 0;
  if (mirror ? comparison.mirror.identical : added === 0) return null;
  // Une copie complète d'une source vide viderait la cible.
  const emptySource = mirror && comparison.sourceCount === 0;
  const blocked = status?.running ? "write.running" : status?.sync === "enabled" ? "write.sync" : null;
  const name = (p: ProfileRef) => `${p.browserName} — ${p.profileName}`;

  const apply = async () => {
    setWriting(true);
    setError(null);
    try {
      const expected: EchoRequest["expected"] = mirror
        ? { kind: "mirror", plan: comparison.mirror }
        : { kind: "merge", toAdd: comparison.merge.toAdd };
      const summary = await applyEcho(source.id, target.id, { mode: match, options, expected, copyIcons });
      setConfirming(false);
      onDone(summary);
    } catch (e) {
      setError(writeError(e, t));
    } finally {
      setWriting(false);
    }
  };

  return (
    <footer className="transfer">
      <div className="transfer-row">
        <strong>{mirror ? t("echo.mirrorSummary", { added, removed }) : t("echo.mergeSummary", { count: added })}</strong>
        {emptySource && <span className="muted small">{t("write.sourceEmpty")}</span>}
        <div className="spacer" />
        <label className="check">
          <input type="checkbox" checked={copyIcons} onChange={(e) => setCopyIcons(e.target.checked)} />
          {t("echo.copyIcons")}
        </label>
        <button
          className={mirror ? "button danger" : "button primary"}
          disabled={emptySource}
          onClick={() => (setError(null), setConfirming(true))}
        >
          {t(mirror ? "echo.applyMirror" : "echo.applyMerge")}
        </button>
      </div>

      {confirming && (
        <div className="backdrop" onKeyDown={(e) => e.key === "Escape" && !writing && setConfirming(false)}>
          <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="echo-title">
            <h3 id="echo-title">{t(mirror ? "echo.confirmMirror" : "echo.confirmMerge", { count: added })}</h3>
            <p className="muted">
              {name(source)} → {name(target)}
            </p>
            {mirror && <p className="notice">{t("echo.confirmRemoved", { added, removed })}</p>}
            <p>{t("echo.backup")}</p>
            {blocked && <p className="notice">{t(blocked)}</p>}
            {status?.sync === "unknown" && <p className="notice">{t("echo.syncUnknown")}</p>}
            {error && <p className="notice">{error}</p>}
            <div className="dialog-actions">
              <button className="button" autoFocus disabled={writing} onClick={() => setConfirming(false)}>
                {t("transfer.cancel")}
              </button>
              <button
                className={mirror ? "button danger" : "button primary"}
                disabled={!status || !!blocked || writing}
                onClick={apply}
              >
                {t(writing ? "echo.copying" : mirror ? "echo.applyMirrorNow" : "echo.applyMergeNow")}
              </button>
            </div>
          </div>
        </div>
      )}
    </footer>
  );
}
