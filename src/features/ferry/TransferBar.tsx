import { BrowserSelect } from "../../BrowserSelect";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { errorMessage } from "../../errorMessage";
import { Modal } from "../../Modal";
import {
  planTransfer,
  readTargets,
  runTransfer,
  type Plan,
  type Summary,
  type Target,
  type TransferOptions,
  type TransferRequest,
} from "../../api";

interface Props {
  sources: TransferRequest["sources"];
  sourceNames: string[];
  onDone: () => void;
}

/** La barre du bas : cible, options, aperçu, confirmation puis bilan du transfert. */
export function TransferBar({ sources, sourceNames, onDone }: Props) {
  const { t } = useTranslation();
  const [targets, setTargets] = useState<Target[]>([]);
  const [targetId, setTargetId] = useState("");
  const [options, setOptions] = useState<TransferOptions>({
    singleWindow: false,
    windowPerWorkspace: true,
    keepPrivate: true,
    // Décoché par défaut : c'est la seule action qui retire quelque chose.
    closeOriginals: false,
  });
  const [plan, setPlan] = useState<Plan | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const [summary, setSummary] = useState<Summary | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    readTargets().then(setTargets, (e) => setError(errorMessage(e, t)));
  }, []);

  const request: TransferRequest = { ...options, sources, targetId };
  const selected = sources.reduce((n, s) => n + s.window.tabs.length, 0);
  const hasWorkspaces = sources.some((s) => s.window.workspaces.length > 0);
  const hasPrivate = sources.some((s) => s.window.isPrivate);

  useEffect(() => {
    if (!targetId || sources.length === 0) return setPlan(null);
    let stale = false;
    planTransfer({ ...options, sources, targetId }).then((p) => !stale && setPlan(p), (e) => !stale && setError(errorMessage(e, t)));
    return () => {
      stale = true;
    };
  }, [sources, targetId, options]);

  const planned = plan?.windows.flatMap((w) => w.tabs) ?? [];
  const closable = planned.filter((tab) => tab.canClose).length;
  const targetName = targets.find((x) => x.id === targetId)?.name ?? "";

  const transfer = async () => {
    setConfirming(false);
    setSummary(null);
    setError(null);
    setProgress(0);
    try {
      const result = await runTransfer(request, setProgress);
      setSummary(result);
      if (result.openedTabs > 0) onDone();
    } catch (e) {
      setError(errorMessage(e, t));
    } finally {
      setProgress(null);
    }
  };

  const option = (key: keyof TransferOptions, label: string, disabled = false) => (
    <label className="check">
      <input
        type="checkbox"
        checked={options[key]}
        disabled={disabled}
        onChange={(e) => setOptions({ ...options, [key]: e.target.checked })}
      />
      {label}
    </label>
  );

  if (selected === 0 && !summary && !error && progress === null) return null;

  return (
    <footer className="transfer">
      {error && <p className="notice">{error}</p>}
      {summary && (
        <div className="summary" role="status">
          <div>
            {summary.openedTabs > 0 && (
              <strong>
                {t("transfer.opened", {
                  tabs: t("ferry.tabs", { count: summary.openedTabs }),
                  windows: t("ferry.windows", { count: summary.openedWindows }),
                  name: summary.browserName,
                })}
              </strong>
            )}
            {summary.closing && (
              <div>
                {t("transfer.closed", { count: summary.closing.closed })}
                {(["changed", "unconfirmed", "otherSpace", "failed"] as const).map(
                  (kind) =>
                    summary.closing![kind] > 0 && (
                      <span key={kind}> · {t(`transfer.${kind}`, { count: summary.closing![kind] })}</span>
                    ),
                )}
              </div>
            )}
            {summary.skipped > 0 && <div className="muted">{t("transfer.skipped", { count: summary.skipped })}</div>}
            {summary.errors.map((e, i) => (
              <div className="error" key={i}>
                {t(e.status === "permissionDenied" ? "ferry.permissionDenied" : e.status === "notRunning" ? "transfer.openNotRunning" : "transfer.openFailed")} {e.detail}
              </div>
            ))}
          </div>
          <button className="button" onClick={() => setSummary(null)}>
            {t("transfer.dismiss")}
          </button>
        </div>
      )}

      {(selected > 0 || progress !== null) && (
        <div className="transfer-row">
          <strong>{t("transfer.selected", { count: selected })}</strong>
          <BrowserSelect
            value={targetId}
            label={t("transfer.target")}
            placeholder={t("transfer.choose")}
            options={targets.map((x) => ({ id: x.id, browserId: x.id, label: x.name }))}
            onChange={setTargetId}
          />
          {option("singleWindow", t("transfer.singleWindow"))}
          {hasWorkspaces && option("windowPerWorkspace", t("transfer.perWorkspace"), options.singleWindow)}
          {hasPrivate && option("keepPrivate", t("transfer.keepPrivate"))}
          {option("closeOriginals", t("transfer.closeOriginals"))}
          <div className="spacer" />
          {plan && (
            <span className="muted">
              {planned.length
                ? t("transfer.plan", {
                    tabs: t("ferry.tabs", { count: planned.length }),
                    windows: t("ferry.windows", { count: plan.windows.length }),
                  })
                : t("transfer.nothing")}
            </span>
          )}
          <button
            className="button primary"
            disabled={!planned.length || progress !== null}
            onClick={() => setConfirming(true)}
          >
            {progress !== null
              ? t("transfer.opening", { done: progress, total: plan?.windows.length ?? 0 })
              : t("transfer.go")}
          </button>
        </div>
      )}

      {confirming && plan && (
        <Modal label={t("transfer.confirmTitle", { tabs: t("ferry.tabs", { count: planned.length }), name: targetName })} onClose={() => setConfirming(false)}>
          <h3>
            {t("transfer.confirmTitle", { tabs: t("ferry.tabs", { count: planned.length }), name: targetName })}
          </h3>
          <p>{t("transfer.confirmBody", { sources: sourceNames.join(", "), count: plan.windows.length })}</p>
          {options.closeOriginals ? (
            <p className="notice">
              {t("transfer.confirmClose", { count: closable })}
              {planned.length > closable && ` ${t("transfer.confirmKept", { count: planned.length - closable })}`}
            </p>
          ) : (
            <p className="muted">{t("transfer.confirmKeep")}</p>
          )}
          <div className="dialog-actions">
            <button className="button" autoFocus onClick={() => setConfirming(false)}>
              {t("transfer.cancel")}
            </button>
            <button className={options.closeOriginals ? "button danger" : "button primary"} onClick={transfer}>
              {options.closeOriginals ? t("transfer.goClose") : t("transfer.go")}
            </button>
          </div>
        </Modal>
      )}
    </footer>
  );
}
