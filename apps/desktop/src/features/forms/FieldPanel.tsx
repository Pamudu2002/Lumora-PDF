import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { IconButton } from "@/components/ui/IconButton";
import { cn } from "@/lib/cn";
import { fieldsAt } from "@/lib/formFields";
import { selectedPlaces, useFormsStore } from "@/stores/forms";
import { useUiStore } from "@/stores/ui";
import { FieldProperties } from "./FieldProperties";
import { changeForm } from "./formActions";

/** The panel on the right of the form designer: everything about the picked field. In a narrow
 * window it lies over the pages, only while a field is picked. */
export function FieldPanel({ docId }: { docId: number }) {
  const { t } = useTranslation();
  const form = useFormsStore((s) => s.forms[docId]);
  const picked = useFormsStore((s) => selectedPlaces(s, docId));
  const remove = useFormsStore((s) => s.remove);
  const setOpen = useUiStore((s) => s.setPropertiesOpen);
  const fields = fieldsAt(form, picked);
  const [field] = fields;
  const only = field && fields.length === 1 ? field : null;
  const title = only
    ? t(`forms.kinds.${only.kind.type}`)
    : fields.length > 1
      ? t("forms.picked", { count: fields.length })
      : t("annotate.properties");

  return (
    <aside
      aria-label={t("annotate.properties")}
      className={cn(
        "flex w-panel flex-none flex-col border-l border-line bg-surface",
        "max-[1000px]:absolute max-[1000px]:inset-y-0 max-[1000px]:right-0 max-[1000px]:z-20 max-[1000px]:shadow-popover",
        fields.length === 0 && "max-[1000px]:hidden",
      )}
    >
      <div className="flex flex-none items-center justify-between border-b border-line py-3 pr-3 pl-4">
        <h2 className="m-0 text-title font-semibold">{title}</h2>
        <IconButton
          size="sm"
          label={t("annotate.closeProperties")}
          icon={<X size={16} strokeWidth={1.75} />}
          onClick={() => {
            setOpen(false);
          }}
        />
      </div>
      <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        {only ? (
          <FieldProperties
            key={only.id}
            docId={docId}
            field={only}
            widget={only.widgets.find((w) => picked.includes(w.id)) ?? null}
          />
        ) : null}
        {fields.length > 0 ? (
          <div className="flex flex-wrap gap-2 p-4">
            <Button
              size="sm"
              onClick={() =>
                void changeForm(
                  docId,
                  "flatten",
                  fields.map((f) => f.id),
                )
              }
            >
              {t("forms.flattenPicked", { count: fields.length })}
            </Button>
            <Button size="sm" variant="danger" onClick={() => void remove(docId, [...picked])}>
              {t("annotate.deleteShort")}
            </Button>
          </div>
        ) : (
          <p className="m-0 p-4 text-body text-ink-muted">{t("forms.nothingPicked")}</p>
        )}
      </div>
    </aside>
  );
}
