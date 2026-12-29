import type { Removal, Why } from "../../api";
import type { Row } from "./LibraryView";

let marked = 0;

/** Combien de favoris sont marqués : lu avant la relance d'une mise à jour, qui perdrait les marques. */
export const markedCount = () => marked;
export const setMarkedCount = (count: number) => {
  marked = count;
};

/** Pourquoi ce favori peut être marqué « à supprimer » ; `null` : rien à lui reprocher, ou pas supprimable. */
export function reasonFor(row: Row): Why | null {
  if (row.source !== "local" || !row.nodeId) return null;
  if (row.finding) return row.finding.category === "dead" ? "dead" : "checked";
  return row.copies > 1 ? "duplicate" : null;
}

export const toRemoval = (row: Row): Removal => ({ nodeId: row.nodeId, url: row.url, why: reasonFor(row)! });

/** Les copies en trop : on garde celle du compte s'il y en a une, sinon la première qui n'est pas déjà marquée. */
export function extraCopies(rows: Row[], basket: Set<string>) {
  const account = new Set(rows.filter((r) => r.source === "account").map((r) => r.url));
  const kept = new Map<string, Row>();
  const local = rows.filter((r) => r.copies > 1 && r.source === "local");
  for (const row of local) {
    const current = kept.get(row.url);
    if (!account.has(row.url) && (!current || (basket.has(current.key) && !basket.has(row.key)))) kept.set(row.url, row);
  }
  return local.filter((r) => kept.get(r.url) !== r);
}

/** Les adresses (hors pages mortes) dont il ne resterait aucune copie. */
export function emptied(rows: Row[], basket: Set<string>) {
  const left = new Set(rows.filter((r) => !basket.has(r.key)).map((r) => r.url));
  const lost = rows.filter((r) => basket.has(r.key) && reasonFor(r) === "duplicate" && !left.has(r.url));
  const dead = new Set(rows.filter((r) => basket.has(r.key) && r.finding).map((r) => r.url));
  return [...new Set(lost.map((r) => r.url))].filter((url) => !dead.has(url));
}
