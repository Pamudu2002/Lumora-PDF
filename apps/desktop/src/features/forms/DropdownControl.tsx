import { ChevronDown } from "lucide-react";
import { useRef, useState } from "react";
import { fieldLabel, optionLabel } from "@/lib/formFields";
import { cn } from "@/lib/cn";
import { fieldKey, useFormsStore } from "@/stores/forms";
import { fieldClasses, textStyle, type FieldControlProps } from "./controlProps";
import { useFieldFocus } from "./useFieldFocus";

/** A list on a page that opens. */
export function DropdownControl(props: FieldControlProps) {
  const { docId, field, widget, isStop } = props;
  const control = useRef<HTMLSelectElement>(null);
  const [focused, setFocused] = useState(false);
  const pending = useFormsStore((s) => s.pending[fieldKey(docId, field.id)]);
  const fill = useFormsStore((s) => s.fill);
  useFieldFocus(control, docId, widget.id);
  if (field.kind.type !== "dropdown") return null;

  const value = (pending ?? field.value)[0] ?? "";
  const { options } = field.kind;
  const open = focused || pending !== undefined;
  return (
    <>
      <select
        ref={control}
        value={value}
        title={fieldLabel(field)}
        aria-label={fieldLabel(field)}
        aria-required={field.required || undefined}
        tabIndex={isStop ? 0 : -1}
        className={cn(fieldClasses(props, open), "cursor-pointer appearance-none scheme-light")}
        style={textStyle(props, open)}
        onFocus={() => {
          setFocused(true);
        }}
        onBlur={() => {
          setFocused(false);
        }}
        onChange={(e) => {
          const next = e.target.value;
          void fill(docId, field, next === "" ? [] : [next]);
        }}
      >
        <option value="" />
        {value !== "" && !options.some((o) => o.value === value) ? (
          <option value={value}>{optionLabel(field.kind, value)}</option>
        ) : null}
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
      <ChevronDown
        size={12}
        strokeWidth={1.75}
        aria-hidden
        className="pointer-events-none absolute top-1/2 right-0.5 -translate-y-1/2 text-field-focus"
      />
    </>
  );
}
