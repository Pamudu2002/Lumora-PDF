import { memo, useMemo, type FocusEvent, type KeyboardEvent } from "react";
import type { PageFrame } from "@/features/annotate/pagePoint";
import type { Rotation } from "@/features/viewer/layout";
import { fillablePlaces, tabStops } from "@/lib/formFields";
import type { PagePoints } from "@/lib/tiles";
import { useAnnotateStore } from "@/stores/annotate";
import { useDesigning, useFormsStore } from "@/stores/forms";
import { useUiStore } from "@/stores/ui";
import type { FieldControlProps } from "./controlProps";
import { DesignLayer } from "./DesignLayer";
import { DropdownControl } from "./DropdownControl";
import { stepField } from "./focusField";
import { ListControl } from "./ListControl";
import { SwitchControl } from "./SwitchControl";
import { TextControl } from "./TextControl";

export interface FormLayerProps {
  docId: number;
  page: number;
  size: PagePoints;
  rotation: Rotation;
  /** CSS px per display point. */
  scale: number;
  dark: boolean;
}

/** The form fields of a page: controls to fill them in, or to change the fields themselves. */
export const FormLayer = memo(function FormLayer({
  docId,
  page,
  size,
  rotation,
  scale,
  dark,
}: FormLayerProps) {
  const form = useFormsStore((s) => s.forms[docId]);
  const annotating = useAnnotateStore((s) => s.group === "annotate");
  const designing = useDesigning();
  const highlight = useUiStore((s) => s.highlightFields);
  const { widthPt, heightPt } = size;
  const frame = useMemo<PageFrame>(
    () => ({ size: { width: widthPt, height: heightPt }, rotation, scale }),
    [widthPt, heightPt, rotation, scale],
  );
  const places = useMemo(
    () => (form ? fillablePlaces(form).filter((p) => p.widget.page === page) : []),
    [form, page],
  );
  const stops = useMemo(() => new Set(form ? tabStops(form).map((s) => s.widget.id) : []), [form]);

  if (!form) return null;
  if (designing) return <DesignLayer docId={docId} page={page} form={form} frame={frame} />;
  // The tools of the Annotate group need the pointer; the page shows the values anyway.
  if (annotating || places.length === 0) return null;

  const onFocus = (e: FocusEvent) => {
    const id = e.target.closest("[data-field-place]")?.getAttribute("data-field-place");
    if (id) useFormsStore.getState().setActive(docId, id);
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key !== "Tab" || e.ctrlKey || e.altKey || e.metaKey) return;
    if (stepField(docId, e.shiftKey ? -1 : 1)) e.preventDefault();
  };
  return (
    <div className="pointer-events-none absolute inset-0" onFocus={onFocus} onKeyDown={onKeyDown}>
      {places.map(({ field, widget }) => {
        const { rect } = widget;
        const isStop = stops.has(widget.id);
        const props = { docId, field, widget, scale, isStop, highlight, dark };
        return (
          <div
            key={widget.id}
            data-field-place={widget.id}
            className="absolute"
            style={{
              left: rect.x * scale,
              top: rect.y * scale,
              width: rect.width * scale,
              height: rect.height * scale,
            }}
          >
            <FieldControl {...props} page={frame.size} />
          </div>
        );
      })}
    </div>
  );
});

function FieldControl(props: FieldControlProps & { page: PageFrame["size"] }) {
  const { page, ...rest } = props;
  const { kind } = props.field;
  switch (kind.type) {
    case "text":
      return <TextControl {...props} />;
    case "checkBox":
    case "radio":
      return <SwitchControl {...rest} />;
    case "dropdown":
      return kind.editable ? <TextControl {...rest} page={page} /> : <DropdownControl {...rest} />;
    case "list":
      return <ListControl {...rest} />;
    default:
      return null;
  }
}
