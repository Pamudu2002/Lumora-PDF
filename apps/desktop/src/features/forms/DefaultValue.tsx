import { useId } from "react";
import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/Checkbox";
import { CommitField } from "@/components/ui/CommitField";
import { Select } from "@/components/ui/Select";
import { optionLabel, typedText } from "@/lib/formFields";
import type { FieldChanges, FormField } from "@/lib/ipc";

export interface DefaultValueProps {
  field: FormField;
  onChange: (changes: FieldChanges) => void;
}

/** The value a field has in a new or reset form. */
export function DefaultValue({ field, onChange }: DefaultValueProps) {
  const { t } = useTranslation();
  const id = useId();
  const { kind, format, widgets } = field;
  const value = field.default[0] ?? "";
  const set = (next: string) => {
    onChange({ default: next === "" ? [] : [next] });
  };

  if (kind.type === "text" || (kind.type === "dropdown" && kind.editable)) {
    return (
      <CommitField
        label={t("forms.default")}
        multiline={kind.type === "text" && kind.multiline}
        value={typedText(format, optionLabel(kind, value))}
        onCommit={set}
      />
    );
  }
  const [first] = widgets;
  if (kind.type === "checkBox" && widgets.length <= 1) {
    return (
      <Checkbox
        label={t("forms.defaultOn")}
        checked={value !== ""}
        onCheckedChange={(on) => {
          set(on ? (first?.state ?? "") : "");
        }}
      />
    );
  }
  const choices =
    kind.type === "dropdown" || kind.type === "list"
      ? kind.options
      : widgets.flatMap(({ state }) => (state === null ? [] : [{ value: state, label: state }]));
  return (
    <label className="flex flex-col gap-1.5" htmlFor={id}>
      <span className="text-label font-medium text-ink-muted">{t("forms.default")}</span>
      <Select
        id={id}
        value={value}
        options={[
          { value: "", label: t("forms.noDefault") },
          ...new Map(choices.map((c) => [c.value, { value: c.value, label: c.label }])).values(),
        ]}
        onValueChange={set}
      />
    </label>
  );
}
