import { useCallback, useState } from "react";
import { useTranslation } from "react-i18next";
import { cancelIcons, searchIcons, type IconResult, type LinkProgress } from "../../api";
import { errorMessage } from "../../errorMessage";

/** La recherche des icônes manquantes : à la demande, et ses résultats pour un profil. */
export function useIconSearch(profileId: string, onError: (message: string) => void) {
  const { t } = useTranslation();
  const [result, setResult] = useState<{ profileId: string; icons: Map<string, IconResult> } | null>(null);
  const [progress, setProgress] = useState<LinkProgress | null>(null);

  const start = async () => {
    setResult(null);
    setProgress({ pass: 1, done: 0, total: 0, url: "" });
    try {
      const found = await searchIcons(profileId, setProgress);
      if (found) setResult({ profileId, icons: new Map(found.map((r) => [r.url, r])) });
    } catch (e) {
      onError(errorMessage(e, t));
    } finally {
      setProgress(null);
    }
  };

  return {
    icons: result?.profileId === profileId ? result.icons : null,
    progress,
    start,
    stop: () => void cancelIcons(),
    clear: useCallback(() => setResult(null), []),
  };
}
