import { useTranslation } from "react-i18next";
import { Checkbox } from "@/components/ui/Checkbox";
import { CommitField } from "@/components/ui/CommitField";
import type { FieldChanges, FieldWidget, FormField } from "@/lib/ipc";
import { useDocumentsStore } from "@/stores/documents";
import { useFormsStore } from "@/stores/forms";
import { DefaultValue } from "./DefaultValue";
import { FieldStyleFields } from "./FieldStyleFields";
import { FormatFields } from "./FormatFields";
import { KindFields } from "./KindFields";
import { SwitchState } from "./SwitchState";

export interface FieldPropertiesProps {
  docId: number;
  field: FormField;
  /** The place that is picked. */
  widget: FieldWidget | null;
}

const SECTION = "flex flex-col gap-4 border-b border-line p-4";

/** Name, rules, contents and look of one field. */
export function FieldProperties({ docId, field, widget }: FieldPropertiesProps) {
  const { t } = useTranslation();
  const update = useFormsStore((s) => s.update);
  const change = (changes: FieldChanges) => void update(docId, field.id, changes);
  const { kind, name } = field;
  const dot = name.lastIndexOf(".");
  const ownName = name.slice(dot + 1);

  const rename = (text: string) => {
    const next = text.trim();
    if (next === "" || next === ownName) return;
    const taken = useFormsStore
      .getState()
      .forms[docId]?.fields.some((f) => f.name === name.slice(0, dot + 1) + next);
    if (taken) {
      useDocumentsStore.getState().reportFailure(docId, t("forms.nameTaken", { name: next }));
    } else change({ name: next });
  };

  const isSwitch = kind.type === "checkBox" || kind.type === "radio";
  const hasValue = kind.type !== "button" && kind.type !== "signature";
  return (
    <>
      <div className={SECTION}>
        <CommitField label={t("forms.name")} value={ownName} onCommit={rename} />
        <CommitField
          label={t("forms.description")}
          value={field.label ?? ""}
          onCommit={(label) => {
            change({ label });
          }}
        />
        {isSwitch && widget ? <SwitchState docId={docId} field={field} widget={widget} /> : null}
        <Checkbox
          label={t("forms.required")}
          checked={field.required}
          onCheckedChange={(required) => {
            change({ required });
          }}
        />
        <Checkbox
          label={t("forms.readOnly")}
          checked={field.readOnly}
          onCheckedChange={(readOnly) => {
            change({ readOnly });
          }}
        />
      </div>
      {hasValue ? (
        <div className={SECTION}>
          <KindFields kind={kind} onChange={change} />
          {kind.type === "text" ? (
            <FormatFields
              format={field.format}
              onChange={(format) => {
                change({ format });
              }}
            />
          ) : null}
          <DefaultValue field={field} onChange={change} />
        </div>
      ) : null}
      {hasValue ? (
        <div className={SECTION}>
          <FieldStyleFields
            style={field.style}
            hasText={!isSwitch}
            onChange={(style) => {
              change({ style });
            }}
          />
        </div>
      ) : null}
    </>
  );
}
