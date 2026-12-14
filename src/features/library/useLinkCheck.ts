import { useState } from "react";
import { cancelLinks, checkLinks, type Finding, type LinkProgress } from "../../api";

interface Result {
  profileId: string;
  checked: number;
  findings: Map<string, Finding>;
}

/** La vérification des liens : à la demande seulement, et ses résultats pour un profil. */
export function useLinkCheck(profileId: string, onError: (message: string) => void) {
  const [result, setResult] = useState<Result | null>(null);
  const [progress, setProgress] = useState<LinkProgress | null>(null);

  const start = async () => {
    setProgress({ pass: 1, done: 0, total: 0, url: "" });
    try {
      const report = await checkLinks(profileId, setProgress);
      // Arrêtée en route : des résultats incomplets seraient trompeurs, on les jette.
      if (!report.cancelled) {
        const findings = new Map(report.findings.map((f) => [f.url, f]));
        setResult({ profileId, checked: report.checked, findings });
      }
    } catch (e) {
      onError(String(e));
    } finally {
      setProgress(null);
    }
  };

  return {
    result: result?.profileId === profileId ? result : null,
    progress,
    start,
    stop: () => void cancelLinks(),
  };
}
