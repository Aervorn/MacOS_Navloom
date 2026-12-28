import { Check, ChevronsUpDown, Globe } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { readBrowserIcons } from "./api";

export interface BrowserOption {
  id: string;
  browserId: string;
  label: string;
}

// Lues une fois pour toute l'application.
let cache: Promise<Record<string, string>> | null = null;
/** Les icônes d'app de macOS portent une ombre portée qui fait un contour sombre sur fond clair : on retire les pixels peu opaques. */
function withoutShadow(src: string): Promise<string> {
  return new Promise((resolve) => {
    const image = new Image();
    image.onload = () => {
      try {
        const canvas = document.createElement("canvas");
        canvas.width = image.naturalWidth;
        canvas.height = image.naturalHeight;
        const context = canvas.getContext("2d")!;
        context.drawImage(image, 0, 0);
        const pixels = context.getImageData(0, 0, canvas.width, canvas.height);
        for (let i = 3; i < pixels.data.length; i += 4) if (pixels.data[i] < 140) pixels.data[i] = 0;
        context.putImageData(pixels, 0, 0);
        resolve(canvas.toDataURL("image/png"));
      } catch {
        resolve(src);
      }
    };
    image.onerror = () => resolve(src);
    image.src = src;
  });
}

const icons = () =>
  (cache ??= readBrowserIcons()
    .then(async (found) => {
      const clean: Record<string, string> = {};
      for (const [id, src] of Object.entries(found ?? {})) clean[id] = await withoutShadow(src);
      return clean;
    })
    .catch(() => ((cache = null), {})));

interface Props {
  value: string;
  options: BrowserOption[];
  onChange: (id: string) => void;
  label: string;
  placeholder?: string;
  disabled?: boolean;
}

/** Une liste déroulante avec l'icône de chaque navigateur (la liste native de macOS n'en affiche pas). */
export function BrowserSelect({ value, options, onChange, label, placeholder, disabled }: Props) {
  const { t } = useTranslation();
  const [images, setImages] = useState<Record<string, string>>({});
  /** Ligne surlignée ; `null` : liste fermée. */
  const [active, setActive] = useState<number | null>(null);
  const [upwards, setUpwards] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const open = active !== null && !disabled;
  const current = options.find((o) => o.id === value);

  useEffect(() => {
    let stale = false;
    void icons().then((found) => !stale && setImages(found));
    return () => {
      stale = true;
    };
  }, []);
  useEffect(() => {
    if (open) box.current?.querySelector('[data-active="true"]')?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  const icon = (browserId: string) =>
    images[browserId] ? <img src={images[browserId]} alt="" /> : <Globe size={16} className="muted" />;

  const show = () => {
    const rect = box.current!.getBoundingClientRect();
    setUpwards(rect.top > window.innerHeight / 2);
    setActive(Math.max(0, options.findIndex((o) => o.id === value)));
  };
  const choose = (id: string) => {
    setActive(null);
    if (id !== value) onChange(id);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step) {
      event.preventDefault();
      if (open) setActive(Math.min(options.length - 1, Math.max(0, active + step)));
      else show();
    } else if (open && (event.key === "Enter" || event.key === " ")) {
      event.preventDefault();
      choose(options[active].id);
    } else if (open && event.key === "Escape") {
      event.stopPropagation();
      setActive(null);
    }
  };

  return (
    <div className="browser-select" ref={box} onBlur={(e) => !box.current!.contains(e.relatedTarget) && setActive(null)}>
      <button
        type="button"
        className="browser-select-button"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-label={current ? t("labelled", { label, value: current.label }) : label}
        // WebKit ne donne pas le focus à un bouton cliqué : sans lui, pas de fermeture au clic ailleurs.
        onClick={(e) => (e.currentTarget.focus(), open ? setActive(null) : show())}
        onKeyDown={onKeyDown}
      >
        {current && icon(current.browserId)}
        <span>{current?.label ?? placeholder}</span>
        <ChevronsUpDown size={13} className="muted" />
      </button>
      {open && (
        <ul className={upwards ? "browser-list up" : "browser-list"} role="listbox" aria-label={label}>
          {options.map((o, i) => (
            <li
              key={o.id}
              role="option"
              aria-selected={o.id === value}
              data-active={i === active}
              onMouseDown={(e) => e.preventDefault()}
              onMouseEnter={() => setActive(i)}
              onClick={() => choose(o.id)}
            >
              {icon(o.browserId)}
              <span>{o.label}</span>
              {o.id === value && <Check size={13} />}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
