import { Check, Copy, ExternalLink, Globe, Trash2, Undo2, X } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { errorMessage } from "../../errorMessage";
import { openTab } from "../../api";
import type { Row } from "./LibraryView";
import { reasonText } from "./report";

interface Props {
  row: Row;
  /** Les autres favoris sur la même URL. */
  copies: Row[];
  browserId: string;
  icon?: string;
  inBasket: boolean;
  /** Absent : ce favori ne peut pas être supprimé d'ici. */
  onBasket?: () => void;
  onClose: () => void;
  onError: (message: string) => void;
}

/** Le panneau de droite : où est le favori, ce qui cloche, et les actions possibles. */
export function Inspector({ row, copies, browserId, icon, inBasket, onBasket, onClose, onError }: Props) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState<string | null>(null);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(row.url);
      setCopied(row.url);
    } catch (e) {
      onError(errorMessage(e, t));
    }
  };

  const place = (r: Row) => (
    <li key={r.key}>
      {r.folder || t("library.noFolder")}
      {r.source === "account" && <span className="chip">{t("library.account")}</span>}
    </li>
  );

  return (
    <aside className="inspector" aria-label={t("library.details")}>
      <button className="icon-button close" onClick={onClose} aria-label={t("library.close")} title={t("library.close")}>
        <X size={15} />
      </button>
      {icon ? <img className="big-icon" src={icon} alt="" /> : <Globe className="big-icon muted" />}
      <h3>{row.name || row.url}</h3>
      <p className="url muted">{row.url}</p>

      <div className="actions">
        {row.web && (
          <button className="button with-icon" onClick={() => openTab(browserId, row.url).catch((e) => onError(errorMessage(e, t)))}>
            <ExternalLink size={14} />
            {t("ferry.open")}
          </button>
        )}
        <button className="button with-icon" onClick={copy}>
          {copied === row.url ? <Check size={14} /> : <Copy size={14} />}
          {t("ferry.copy")}
        </button>
        {onBasket && (
          <button className="button with-icon" onClick={onBasket}>
            {inBasket ? <Undo2 size={14} /> : <Trash2 size={14} />}
            {t(inBasket ? "basket.remove" : "basket.add")}
          </button>
        )}
      </div>

      <h4>{t("library.location")}</h4>
      <ul>{place(row)}</ul>

      <h4>{t("library.diagnosis")}</h4>
      <ul>
        {row.finding && (
          <li className="warning">
            {t("labelled", { label: t(`links.chip_${row.finding.category}`), value: reasonText(row.finding, t) })}
          </li>
        )}
        {row.hasIcon === false && <li className="warning">{t("library.missingIcon")}</li>}
        {row.search && (
          <li>{row.search.status === "found" ? t("icons.ready") : reasonText(row.search, t)}</li>
        )}
        {row.copies > 1 && <li className="warning">{t("library.copies", { count: row.copies })}</li>}
        {row.source === "account" && <li>{t("library.accountReadOnly")}</li>}
        {!row.finding && row.hasIcon !== false && row.copies === 1 && row.source === "local" && <li>{t("library.nothing")}</li>}
      </ul>

      {copies.length > 0 && (
        <>
          <h4>{t("library.otherCopies")}</h4>
          <ul>{copies.map(place)}</ul>
        </>
      )}
    </aside>
  );
}
