import { useEffect, useRef, useState, type ReactNode } from "react";

/**
 * Liste à hauteur de ligne fixe qui n'affiche que les lignes visibles : des milliers de favoris
 * restent fluides.
 */
export function VirtualList<T>(props: {
  items: T[];
  rowHeight: number;
  /** Change quand la liste doit repartir du haut. */
  resetKey: string;
  render: (item: T) => ReactNode;
}) {
  const { items, rowHeight } = props;
  const box = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const [height, setHeight] = useState(800);

  useEffect(() => {
    const element = box.current!;
    const observer = new ResizeObserver(() => setHeight(element.clientHeight));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    box.current!.scrollTop = 0;
    setTop(0);
  }, [props.resetKey]);

  const first = Math.max(0, Math.floor(top / rowHeight) - 5);
  const last = Math.min(items.length, first + Math.ceil(height / rowHeight) + 10);

  return (
    <div className="virtual" ref={box} onScroll={(e) => setTop(e.currentTarget.scrollTop)}>
      <div style={{ height: items.length * rowHeight, paddingTop: first * rowHeight }}>
        {items.slice(first, last).map(props.render)}
      </div>
    </div>
  );
}
