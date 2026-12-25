import { X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { IconButton } from "@/components/ui/IconButton";
import { fieldsOf } from "@/lib/annotationStyle";
import { cn } from "@/lib/cn";
import { selectSelectedAnnotation, styledTool, useAnnotateStore } from "@/stores/annotate";
import { useUiStore } from "@/stores/ui";
import { AnnotationProperties } from "./AnnotationProperties";
import { StyleFields } from "./StyleFields";
import { kindOfTool } from "./tools";
import { useAnnotationName } from "./useAnnotationName";

/** The panel on the right: the look of the tool in use, or everything about the selected
 * annotation. In a narrow window it lies over the pages, only while there is a selection. */
export function PropertiesPanel({ docId }: { docId: number }) {
  const { t } = useTranslation();
  const annotation = useAnnotateStore((s) =>
    s.selected?.docId === docId ? selectSelectedAnnotation(s) : null,
  );
  const tool = useAnnotateStore((s) => styledTool(s.tool));
  const styles = useAnnotateStore((s) => s.styles);
  const setStyle = useAnnotateStore((s) => s.setStyle);
  const setOpen = useUiStore((s) => s.setPropertiesOpen);
  const kindName = useAnnotationName(annotation?.kind ?? { type: "other", subtype: "" });
  const title = annotation ? kindName : tool ? t(`annotate.${tool}`) : t("annotate.properties");

  return (
    <aside
      aria-label={t("annotate.properties")}
      className={cn(
        "flex w-panel flex-none flex-col border-l border-line bg-surface",
        "max-[1000px]:absolute max-[1000px]:inset-y-0 max-[1000px]:right-0 max-[1000px]:z-20 max-[1000px]:shadow-popover",
        !annotation && "max-[1000px]:hidden",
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
        {annotation ? (
          <AnnotationProperties key={annotation.id} docId={docId} annotation={annotation} />
        ) : tool ? (
          <div className="p-4">
            <StyleFields
              name={title}
              style={styles[tool]}
              fields={fieldsOf(kindOfTool(tool))}
              palette={tool === "highlight" || tool === "note" ? "light" : "pen"}
              borderOptional={tool === "freeText"}
              onChange={(patch) => {
                setStyle(tool, patch);
              }}
            />
          </div>
        ) : (
          <p className="m-0 p-4 text-body text-ink-muted">{t("annotate.noSelection")}</p>
        )}
      </div>
    </aside>
  );
}
