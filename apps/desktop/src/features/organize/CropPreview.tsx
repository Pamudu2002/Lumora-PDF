import { useRef, type PointerEvent } from "react";
import { useTranslation } from "react-i18next";
import { cn } from "@/lib/cn";
import type { Margins, OpenDocument, Point } from "@/lib/ipc";
import { thumbnailUrl } from "@/lib/tiles";
import { useDevicePixelRatio } from "@/lib/useDevicePixelRatio";
import { CROP_HANDLES, draggedMargins, type CropHandle } from "./cropBox";

/** Largest preview in CSS px. */
const MAX_WIDTH = 400;
const MAX_HEIGHT = 420;

const HANDLE_CLASSES: Record<(typeof CROP_HANDLES)[number], string> = {
  n: "top-0 left-1/2 cursor-ns-resize",
  s: "top-full left-1/2 cursor-ns-resize",
  w: "top-1/2 left-0 cursor-ew-resize",
  e: "top-1/2 left-full cursor-ew-resize",
  nw: "top-0 left-0 cursor-nwse-resize",
  ne: "top-0 left-full cursor-nesw-resize",
  sw: "top-full left-0 cursor-nesw-resize",
  se: "top-full left-full cursor-nwse-resize",
};

export interface CropPreviewProps {
  doc: OpenDocument;
  page: number;
  margins: Margins;
  onMarginsChange: (margins: Margins) => void;
}

/** A page with the area that stays, which can be moved and resized with the mouse. The number
 * fields next to it do the same with the keyboard. */
export function CropPreview({ doc, page, margins, onMarginsChange }: CropPreviewProps) {
  const { t } = useTranslation();
  const dpr = useDevicePixelRatio();
  const drag = useRef<{ handle: CropHandle; start: Point; from: Margins } | null>(null);
  const size = doc.pageSizes[page];
  if (!size) return null;
  const scale = Math.min(MAX_WIDTH / size.widthPt, MAX_HEIGHT / size.heightPt);
  const width = size.widthPt * scale;
  const height = size.heightPt * scale;
  const maxPx = Math.min(2048, Math.ceil((Math.max(width, height) * dpr) / 64) * 64);

  const begin = (handle: CropHandle, e: PointerEvent) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { handle, start: { x: e.clientX, y: e.clientY }, from: margins };
  };
  const follow = (e: PointerEvent) => {
    if (!drag.current) return;
    const { handle, start, from } = drag.current;
    const by = { x: (e.clientX - start.x) / scale, y: (e.clientY - start.y) / scale };
    onMarginsChange(draggedMargins(from, handle, by, size));
  };
  const stop = () => {
    drag.current = null;
  };

  return (
    <div className="grid place-items-center rounded-md bg-canvas p-5">
      <div
        className="relative touch-none bg-paper shadow-page select-none"
        style={{ width, height }}
        onPointerMove={follow}
        onPointerUp={stop}
        onPointerCancel={stop}
      >
        <img
          src={thumbnailUrl({ docId: doc.id, page, maxPx, rev: doc.revision })}
          alt={t("crop.preview", { page: page + 1 })}
          draggable={false}
          className="block size-full"
        />
        <div className="absolute inset-0 overflow-hidden">
          <div
            data-crop-area
            title={t("crop.area")}
            className="absolute cursor-move shadow-[0_0_0_9999px_var(--scrim)] outline-2 outline-brand"
            style={{
              left: margins.left * scale,
              top: margins.top * scale,
              right: margins.right * scale,
              bottom: margins.bottom * scale,
            }}
            onPointerDown={(e) => {
              begin("move", e);
            }}
          />
        </div>
        <div
          className="pointer-events-none absolute"
          style={{
            left: margins.left * scale,
            top: margins.top * scale,
            right: margins.right * scale,
            bottom: margins.bottom * scale,
          }}
        >
          {CROP_HANDLES.map((handle) => (
            <span
              key={handle}
              aria-hidden
              data-crop-handle={handle}
              className={cn(
                "pointer-events-auto absolute size-3 -translate-x-1/2 -translate-y-1/2 rounded-xs border-2 border-brand bg-paper",
                HANDLE_CLASSES[handle],
              )}
              onPointerDown={(e) => {
                begin(handle, e);
              }}
            />
          ))}
        </div>
      </div>
    </div>
  );
}
