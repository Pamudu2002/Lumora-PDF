import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { CommitField } from "@/components/ui/CommitField";
import type { FieldWidget, FormField } from "@/lib/ipc";
import { useDocumentsStore } from "@/stores/documents";
import { useFormsStore } from "@/stores/forms";

export interface SwitchStateProps {
  docId: number;
  field: FormField;
  widget: FieldWidget;
}

/** The value a checkbox or radio button stands for, and more buttons for its group. */
export function SwitchState({ docId, field, widget }: SwitchStateProps) {
  const { t } = useTranslation();
  const edit = useFormsStore((s) => s.edit);
  const setTool = useFormsStore((s) => s.setTool);
  const rename = (text: string) => {
    const state = text.trim();
    if (state === "" || state === widget.state) return;
    if (state === "Off" || field.widgets.some((w) => w.state === state)) {
      useDocumentsStore.getState().reportFailure(docId, t("forms.stateTaken", { state }));
    } else void edit(docId, { type: "setState", widget: widget.id, state });
  };
  return (
    <>
      <CommitField label={t("forms.state")} value={widget.state ?? ""} onCommit={rename} />
      {field.kind.type === "radio" && !field.name.includes(".") ? (
        <Button
          size="sm"
          className="self-start"
          onClick={() => {
            setTool("radio", field.name);
          }}
        >
          {t("forms.addToGroup")}
        </Button>
      ) : null}
    </>
  );
}
