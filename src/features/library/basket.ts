import type { Removal, Why } from "../../api";
import type { Row } from "./LibraryView";

/** Pourquoi ce favori peut être mis au panier ; `null` : rien à lui reprocher, ou pas supprimable. */
export function reasonFor(row: Row): Why | null {
  if (row.source !== "local" || !row.nodeId) return null;
  if (row.finding) return row.finding.category === "dead" ? "dead" : "checked";
  return row.copies > 1 ? "duplicate" : null;
}

export const toRemoval = (row: Row): Removal => ({ nodeId: row.nodeId, url: row.url, why: reasonFor(row)! });

/** Les copies en trop : on garde celle du compte s'il y en a une, sinon la première. */
export function extraCopies(rows: Row[]) {
  const kept = new Set(rows.filter((r) => r.source === "account").map((r) => r.url));
  return rows.filter((r) => {
    if (r.copies < 2 || r.source !== "local") return false;
    if (kept.has(r.url)) return true;
    kept.add(r.url);
    return false;
  });
}

/** Les adresses (hors pages mortes) dont il ne resterait aucune copie. */
export function emptied(rows: Row[], basket: Set<string>) {
  const left = new Set(rows.filter((r) => !basket.has(r.key)).map((r) => r.url));
  const lost = rows.filter((r) => basket.has(r.key) && reasonFor(r) === "duplicate" && !left.has(r.url));
  const dead = new Set(rows.filter((r) => basket.has(r.key) && r.finding).map((r) => r.url));
  return [...new Set(lost.map((r) => r.url))].filter((url) => !dead.has(url));
}
