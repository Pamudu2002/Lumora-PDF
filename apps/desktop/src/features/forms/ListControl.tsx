import { useRef, useState } from "react";
import { fieldLabel } from "@/lib/formFields";
import { cn } from "@/lib/cn";
import { fieldKey, useFormsStore } from "@/stores/forms";
import { fieldClasses, textStyle, type FieldControlProps } from "./controlProps";
import { useFieldFocus } from "./useFieldFocus";

/** A list on a page that is always open. */
export function ListControl(props: FieldControlProps) {
  const { docId, field, widget, isStop } = props;
  const control = useRef<HTMLSelectElement>(null);
  const [focused, setFocused] = useState(false);
  const pending = useFormsStore((s) => s.pending[fieldKey(docId, field.id)]);
  const fill = useFormsStore((s) => s.fill);
  useFieldFocus(control, docId, widget.id);
  if (field.kind.type !== "list") return null;

  const { options, multiple } = field.kind;
  const value = pending ?? field.value;
  const open = focused || pending !== undefined;
  return (
    <select
      ref={control}
      size={Math.max(2, options.length)}
      multiple={multiple}
      value={multiple ? value : (value[0] ?? "")}
      title={fieldLabel(field)}
      aria-label={fieldLabel(field)}
      aria-required={field.required || undefined}
      tabIndex={isStop ? 0 : -1}
      className={cn(
        fieldClasses(props, open),
        "scheme-light [scrollbar-width:thin]",
        // The page shows the lines and which are picked, until the list is open.
        open ? "overflow-y-auto" : "overflow-hidden [&>option]:opacity-0",
      )}
      style={{ ...textStyle(props, open), padding: 0 }}
      onMouseDown={(e) => {
        // The lines may be in other places on the page, so the first click only opens the list.
        if (focused) return;
        e.preventDefault();
        e.currentTarget.focus({ preventScroll: true });
      }}
      onFocus={() => {
        setFocused(true);
      }}
      onBlur={() => {
        setFocused(false);
      }}
      onKeyDown={(e) => {
        if (e.key !== "Delete" && e.key !== "Backspace") return;
        e.preventDefault();
        if (value.length > 0) void fill(docId, field, []);
      }}
      onChange={(e) => {
        void fill(
          docId,
          field,
          [...e.target.selectedOptions].map((o) => o.value),
        );
      }}
    >
      {options.map((o) => (
        <option key={o.value} value={o.value} className="px-0.5 py-0">
          {o.label}
        </option>
      ))}
    </select>
  );
}
