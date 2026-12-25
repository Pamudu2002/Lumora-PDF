import { useMemo, useState } from "react";
import { FrameRect } from "@/features/annotate/FrameRect";
import type { PageFrame } from "@/features/annotate/pagePoint";
import type { Form, Rect } from "@/lib/ipc";
import { selectedPlaces, useFormsStore } from "@/stores/forms";
import { DesignField } from "./DesignField";
import { FieldDrawSurface } from "./FieldDrawSurface";
import { FieldHandles } from "./FieldHandles";

export interface DesignLayerProps {
  docId: number;
  page: number;
  form: Form;
  frame: PageFrame;
}

/** The form designer on a page: picking, moving, resizing and adding fields. */
export function DesignLayer({ docId, page, form, frame }: DesignLayerProps) {
  const tool = useFormsStore((s) => s.tool);
  const picked = useFormsStore((s) => selectedPlaces(s, docId));
  const moving = useFormsStore((s) => s.moving !== null);
  const [resized, setResized] = useState<Rect | null>(null);
  const places = useMemo(
    () =>
      form.fields.flatMap((field) =>
        field.widgets.filter((w) => w.page === page).map((widget) => ({ field, widget })),
      ),
    [form, page],
  );
  const only = picked.length === 1 ? places.find((p) => p.widget.id === picked[0]) : undefined;
  const { size, scale } = frame;
  return (
    <div className="absolute inset-0">
      <svg
        className="absolute top-0 left-0 touch-none overflow-visible"
        width={size.width * scale}
        height={size.height * scale}
      >
        <rect
          data-design-page
          width={size.width * scale}
          height={size.height * scale}
          className="fill-transparent"
          onPointerDown={(e) => {
            if (e.button === 0) useFormsStore.getState().select(docId, []);
          }}
        />
        {places.map(({ field, widget }) => (
          <DesignField
            key={widget.id}
            docId={docId}
            field={field}
            widget={widget}
            frame={frame}
            selected={picked.includes(widget.id)}
          />
        ))}
        {resized ? <FrameRect rect={resized} scale={scale} /> : null}
        {only && !moving && !tool ? (
          <FieldHandles
            key={only.widget.id}
            docId={docId}
            widget={only.widget}
            frame={frame}
            onResizing={setResized}
          />
        ) : null}
      </svg>
      {tool ? <FieldDrawSurface docId={docId} page={page} frame={frame} tool={tool} /> : null}
    </div>
  );
}
