import { useRef, type KeyboardEvent } from "react";
import { fieldLabel, isOn } from "@/lib/formFields";
import type { FieldWidget } from "@/lib/ipc";
import { fieldKey, useFormsStore } from "@/stores/forms";
import { cn } from "@/lib/cn";
import { fieldClasses, type FieldControlProps } from "./controlProps";
import { focusField } from "./focusField";
import { useFieldFocus } from "./useFieldFocus";

const STEPS: Partial<Record<string, 1 | -1>> = {
  ArrowDown: 1,
  ArrowRight: 1,
  ArrowUp: -1,
  ArrowLeft: -1,
};

/** A checkbox or radio button on a page. */
export function SwitchControl(props: FieldControlProps) {
  const { docId, field, widget, isStop } = props;
  const control = useRef<HTMLButtonElement>(null);
  const pending = useFormsStore((s) => s.pending[fieldKey(docId, field.id)]);
  const fill = useFormsStore((s) => s.fill);
  useFieldFocus(control, docId, widget.id);

  const radio = field.kind.type === "radio";
  const value = pending ?? field.value;
  const on = isOn(value, widget);
  const set = (next: FieldWidget | null) => {
    const state = next?.state ?? null;
    if (state !== (value[0] ?? null)) void fill(docId, field, state === null ? [] : [state]);
  };

  const onKeyDown = (e: KeyboardEvent) => {
    const step = STEPS[e.key];
    if (radio && step && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      const buttons = [...field.widgets].sort((a, b) => a.order - b.order);
      const at = buttons.indexOf(widget);
      const next = buttons[(at + step + buttons.length) % buttons.length];
      if (!next) return;
      set(next);
      focusField(docId, { field, widget: next });
    } else if (e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      set(null);
    }
  };

  const label = fieldLabel(field);
  return (
    <button
      ref={control}
      type="button"
      role={radio ? "radio" : "checkbox"}
      aria-checked={on}
      aria-label={
        widget.state !== null && field.widgets.length > 1 ? `${label}: ${widget.state}` : label
      }
      aria-required={field.required || undefined}
      title={label}
      tabIndex={isStop ? 0 : -1}
      className={cn(fieldClasses(props, false), "cursor-pointer p-0", radio && "rounded-pill")}
      onKeyDown={onKeyDown}
      onClick={() => {
        // A radio button stays on; another one of its group turns it off.
        if (!on) set(widget);
        else if (!radio) set(null);
      }}
    />
  );
}
