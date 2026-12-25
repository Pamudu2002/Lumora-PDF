import { useRef, useState, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { useMergeStore, type MergeItem } from "@/stores/merge";
import { MergeRow } from "./MergeRow";

export interface MergeListProps {
  items: readonly MergeItem[];
}

/** The files to merge. Dragging a row by its grip changes the order. */
export function MergeList({ items }: MergeListProps) {
  const { t } = useTranslation();
  const list = useRef<HTMLOListElement>(null);
  const [dragged, setDragged] = useState<number | null>(null);
  const move = useMergeStore((s) => s.move);

  /** Puts the dragged row where the pointer is. */
  const follow = (e: PointerEvent) => {
    if (dragged === null || !list.current) return;
    const rows = [...list.current.children].map((row) => row.getBoundingClientRect());
    const from = items.findIndex((item) => item.key === dragged);
    const to = rows.filter((row, i) =>
      i < from
        ? e.clientY > row.top + row.height / 2
        : i > from && e.clientY > row.top + row.height / 2,
    ).length;
    if (to !== from) move(dragged, to);
  };
  const stop = () => {
    setDragged(null);
  };

  if (items.length === 0) {
    return (
      <p className="m-0 rounded-md border-[1.5px] border-dashed border-line-strong bg-surface-sunken px-4 py-10 text-center text-body text-ink-muted">
        {t("merge.empty")}
      </p>
    );
  }
  return (
    <ol
      ref={list}
      aria-label={t("merge.files")}
      className="m-0 flex max-h-80 min-h-0 list-none flex-col gap-1 overflow-y-auto p-0"
      onPointerMove={follow}
      onPointerUp={stop}
      onPointerCancel={stop}
    >
      {items.map((item, index) => (
        <MergeRow
          key={item.key}
          item={item}
          index={index}
          count={items.length}
          dragged={item.key === dragged}
          onGrab={() => {
            setDragged(item.key);
          }}
        />
      ))}
    </ol>
  );
}
