import { Copy, Trash2 } from "lucide-react";
import { useCallback } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { CommitField } from "@/components/ui/CommitField";
import { fieldsOf, paletteOf, styleOf } from "@/lib/annotationStyle";
import type { Annotation } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { copyText, hasText } from "./copyText";
import { StyleFields } from "./StyleFields";
import { useAnnotationName } from "./useAnnotationName";

const ICON = { size: 16, strokeWidth: 1.75 } as const;

export interface AnnotationPropertiesProps {
  docId: number;
  annotation: Annotation;
}

/** Look, comment, author and actions of one annotation. */
export function AnnotationProperties({ docId, annotation }: AnnotationPropertiesProps) {
  const { t } = useTranslation();
  const name = useAnnotationName(annotation.kind);
  const update = useAnnotateStore((s) => s.update);
  const restyle = useAnnotateStore((s) => s.restyle);
  const remove = useAnnotateStore((s) => s.remove);
  const commentFocus = useAnnotateStore((s) => s.commentFocus);
  const setCommentFocus = useAnnotateStore((s) => s.setCommentFocus);
  const commentFocused = useCallback(() => {
    setCommentFocus(false);
  }, [setCommentFocus]);
  const { id, page, kind, contents, author, editable } = annotation;
  const target = { docId, page, id };
  const fields = fieldsOf(kind.type);

  return (
    <>
      {editable && fields.length > 0 ? (
        <div className="border-b border-line p-4">
          <StyleFields
            name={name}
            style={styleOf(annotation)}
            fields={fields}
            palette={paletteOf(kind)}
            borderOptional={kind.type === "freeText"}
            onChange={(patch) => void restyle(target, patch)}
          />
        </div>
      ) : null}
      <div className="flex flex-col gap-4 border-b border-line p-4">
        <CommitField
          label={t(kind.type === "freeText" ? "annotate.textLabel" : "annotate.comment")}
          multiline
          value={contents}
          disabled={!editable}
          focus={commentFocus}
          onFocused={commentFocused}
          onCommit={(text) => {
            // A text box without text can't be seen or picked any more.
            if (kind.type === "freeText" && text.trim() === "") void remove(target);
            else void update(target, { contents: text });
          }}
        />
        <CommitField
          label={t("annotate.author")}
          value={author ?? ""}
          disabled={!editable}
          onCommit={(text) => void update(target, { author: text })}
        />
      </div>
      <div className="flex flex-col gap-3 p-4">
        <div className="flex gap-2">
          {hasText(annotation) ? (
            <Button size="sm" onClick={() => void copyText(docId, annotation)}>
              <Copy {...ICON} aria-hidden />
              {t("annotate.copyText")}
            </Button>
          ) : null}
          {editable ? (
            <Button size="sm" variant="danger" onClick={() => void remove(target)}>
              <Trash2 {...ICON} aria-hidden />
              {t("annotate.deleteShort")}
            </Button>
          ) : null}
        </div>
        <p className="m-0 text-caption text-ink-muted">
          {t(editable ? "annotate.standard" : "annotate.hintLocked")}
        </p>
      </div>
    </>
  );
}
