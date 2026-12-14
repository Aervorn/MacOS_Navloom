import type { TFunction } from "i18next";

const codes = ["running", "sync", "empty", "format", "lastCopy", "changed", "verification", "missingBackup", "unreadable", "noLocal", "sameProfile", "nothing", "sourceEmpty", "trash"];

/** Le moteur renvoie des codes ; le reste (erreur système) est montré tel quel. */
export const writeError = (error: unknown, t: TFunction) => {
  const text = String(error);
  return codes.includes(text) ? t(`write.${text}`) : text;
};
