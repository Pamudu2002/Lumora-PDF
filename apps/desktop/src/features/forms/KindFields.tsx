import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/Checkbox";
import { CommitField } from "@/components/ui/CommitField";
import { optionsText, withOptions } from "@/lib/formFields";
import type { FieldChanges, FieldKind } from "@/lib/ipc";

/** Most characters a field can be limited to. */
const LONGEST = 100_000;

export interface KindFieldsProps {
  kind: FieldKind;
  onChange: (changes: FieldChanges) => void;
}

/** What only some kinds of fields have: lines and length of text, or the choices of a list. */
export function KindFields({ kind, onChange }: KindFieldsProps) {
  const { t } = useTranslation();
  const change = (next: FieldKind) => {
    onChange({ kind: next });
  };
  if (kind.type === "text") {
    const { multiline, password, comb, maxLength } = kind;
    return (
      <>
        <CommitField
          label={t("forms.maxLength")}
          value={maxLength === null ? "" : String(maxLength)}
          placeholder={t("forms.noLimit")}
          onCommit={(text) => {
            const length = Math.floor(Number(text));
            const valid = text.trim() !== "" && length >= 1 && length <= LONGEST;
            change({ ...kind, maxLength: valid ? length : null, comb: comb && valid });
          }}
        />
        <Checkbox
          label={t("forms.multiline")}
          checked={multiline}
          onCheckedChange={(on) => {
            change({ ...kind, multiline: on, comb: comb && !on, password: password && !on });
          }}
        />
        <Checkbox
          label={t("forms.comb")}
          checked={comb}
          disabled={maxLength === null || multiline || password}
          onCheckedChange={(on) => {
            change({ ...kind, comb: on });
          }}
        />
        <Checkbox
          label={t("forms.password")}
          checked={password}
          disabled={multiline || comb}
          onCheckedChange={(on) => {
            change({ ...kind, password: on });
          }}
        />
      </>
    );
  }
  if (kind.type !== "dropdown" && kind.type !== "list") return null;
  return (
    <>
      <CommitField
        label={t("forms.choices")}
        multiline
        value={optionsText(kind)}
        onCommit={(text) => {
          change(withOptions(kind, text));
        }}
      />
      {kind.type === "dropdown" ? (
        <Checkbox
          label={t("forms.editable")}
          checked={kind.editable}
          onCheckedChange={(editable) => {
            change({ ...kind, editable });
          }}
        />
      ) : (
        <Checkbox
          label={t("forms.multiple")}
          checked={kind.multiple}
          onCheckedChange={(multiple) => {
            change({ ...kind, multiple });
          }}
        />
      )}
    </>
  );
}
