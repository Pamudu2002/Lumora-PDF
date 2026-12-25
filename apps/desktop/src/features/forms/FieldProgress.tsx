import { useTranslation } from "react-i18next";
import { Kbd } from "@/components/ui/Kbd";
import { fieldPosition, fillablePlaces } from "@/lib/formFields";
import { useFormsStore } from "@/stores/forms";

/** Which field the reader is in, and how to go on. */
export function FieldProgress({ docId }: { docId: number }) {
  const { t } = useTranslation();
  const form = useFormsStore((s) => s.forms[docId]);
  const active = useFormsStore((s) => (s.active?.docId === docId ? s.active.at : null));
  if (!form) return null;
  const position = fieldPosition(form, active);
  const count = new Set(fillablePlaces(form).map((p) => p.field)).size;
  if (count === 0) return t("forms.noFields");
  return (
    <span className="inline-flex items-center gap-1.5 pr-1">
      <span>
        {position ? t("forms.position", position) : t("forms.count", { count })}
        {" ·"}
      </span>
      <Kbd>Tab</Kbd>
      <span>{position ? t("forms.nextField") : t("forms.firstField")}</span>
    </span>
  );
}
