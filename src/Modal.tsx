import { useEffect, type ReactNode } from "react";

interface Props {
  /** Le nom de la fenêtre, pour VoiceOver. */
  label: string;
  onClose: () => void;
  /** Une écriture est en cours : ni Échap ni un clic à côté ne ferment la fenêtre. */
  locked?: boolean;
  width?: number;
  className?: string;
  children: ReactNode;
}

/** Fond assombri et cadre d'une petite fenêtre (même comportement que dans Glypho). */
export function Modal({ label, onClose, locked = false, width, className, children }: Props) {
  // Sur `window` : Échap marche aussi quand aucun bouton de la fenêtre n'a le focus.
  useEffect(() => {
    if (locked) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [locked, onClose]);

  return (
    <div className="backdrop" onMouseDown={(e) => !locked && e.target === e.currentTarget && onClose()}>
      <div
        className={className ? `dialog ${className}` : "dialog"}
        style={width ? { width } : undefined}
        role="dialog"
        aria-modal="true"
        aria-label={label}
      >
        {children}
      </div>
    </div>
  );
}
