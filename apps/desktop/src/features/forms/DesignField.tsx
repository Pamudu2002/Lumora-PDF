import type { KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { keptOnPage } from "@/features/annotate/geometry";
import type { PageFrame } from "@/features/annotate/pagePoint";
import { usePointerDrag } from "@/features/annotate/usePointerDrag";
import { cn } from "@/lib/cn";
import { fieldLabel, type PlacedField } from "@/lib/formFields";
import type { Point } from "@/lib/ipc";
import { selectedPlaces, useFormsStore } from "@/stores/forms";
import { boundsOfPlaces, movedPlaces } from "./designMoves";

/** Names are only shown in fields with room for them, in CSS px. */
const NAME_ROOM = { width: 36, height: 12 };
const NAME_PX = 11;

export interface DesignFieldProps extends PlacedField {
  docId: number;
  frame: PageFrame;
  selected: boolean;
}

/** A field in the designer: click to pick it (Shift or Ctrl for several), drag to move it. */
export function DesignField({ docId, field, widget, frame, selected }: DesignFieldProps) {
  const { t } = useTranslation();
  const moving = useFormsStore((s) => (selected ? s.moving : null));
  const { scale, size } = frame;

  /** Everything that is picked moves, but stays on its page. */
  const kept = (by: Point): Point => {
    const bounds = boundsOfPlaces(docId, widget.page);
    return bounds ? keptOnPage(by, bounds, size) : by;
  };
  const { handlers } = usePointerDrag(frame, "move", ({ by }) => {
    void useFormsStore.getState().place(docId, movedPlaces(docId, kept(by)));
  });
  const pick = (more: boolean) => {
    const { select, ...state } = useFormsStore.getState();
    const picked = selectedPlaces(state, docId);
    const { id } = widget;
    if (!more) {
      if (!picked.includes(id)) select(docId, [id]);
    } else {
      select(docId, picked.includes(id) ? picked.filter((p) => p !== id) : [...picked, id]);
    }
  };

  const kind = t(`forms.kinds.${field.kind.type}`);
  const name = fieldLabel(field);
  const box = {
    x: (widget.rect.x + (moving?.x ?? 0)) * scale,
    y: (widget.rect.y + (moving?.y ?? 0)) * scale,
    width: widget.rect.width * scale,
    height: widget.rect.height * scale,
  };
  const clip = `field-${docId}-${widget.id.replace(/\W/g, "-")}`;
  return (
    <g
      role="button"
      tabIndex={0}
      data-design-field={widget.id}
      aria-pressed={selected}
      aria-label={t("forms.placed", { kind, name, page: widget.page + 1 })}
      className="cursor-move outline-none focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-focus"
      {...handlers}
      onPointerDown={(e) => {
        if (e.button === 0) pick(e.shiftKey || e.ctrlKey || e.metaKey);
        handlers.onPointerDown(e);
      }}
      onPointerMove={(e) => {
        const by = handlers.onPointerMove(e);
        if (by) useFormsStore.getState().setMoving(kept(by.by));
      }}
      onPointerCancel={() => {
        handlers.onPointerCancel();
        useFormsStore.getState().setMoving(null);
      }}
      onMouseDown={(e) => {
        // Don't start selecting text; take the focus, so a field being typed in is done.
        e.preventDefault();
        e.currentTarget.focus({ preventScroll: true });
      }}
      onKeyDown={(e: KeyboardEvent) => {
        if (e.key !== "Enter" && e.key !== " ") return;
        e.preventDefault();
        e.stopPropagation();
        pick(e.shiftKey || e.ctrlKey || e.metaKey);
      }}
    >
      <title>{name}</title>
      <rect
        {...box}
        className={cn("fill-field stroke-field-focus", selected ? "opacity-90" : "opacity-70")}
        strokeWidth={selected ? 2 : 1}
      />
      {box.width >= NAME_ROOM.width && box.height >= NAME_ROOM.height ? (
        <>
          <clipPath id={clip}>
            <rect {...box} width={Math.max(0, box.width - 4)} />
          </clipPath>
          <text
            x={box.x + 4}
            y={box.y + Math.min(box.height / 2, NAME_PX) + NAME_PX * 0.35}
            fontSize={NAME_PX}
            clipPath={`url(#${clip})`}
            className="pointer-events-none fill-field-focus font-ui select-none"
          >
            {name}
            {field.required ? " *" : ""}
          </text>
        </>
      ) : null}
    </g>
  );
}
