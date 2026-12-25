import { useId, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { useTranslation } from "react-i18next";
import { useCommitOnLeave } from "@/components/ui/useCommitOnLeave";
import { focusDocumentView } from "@/features/viewer/focus";
import { unsupportedCharacters } from "@/lib/annotationStyle";
import { cn } from "@/lib/cn";
import { fieldLabel, optionLabel, typedText } from "@/lib/formFields";
import { useDocumentsStore } from "@/stores/documents";
import { fieldKey, useFormsStore } from "@/stores/forms";
import { fieldClasses, textStyle, type FieldControlProps } from "./controlProps";
import { fieldHint } from "./fieldHint";
import { FieldMessage } from "./FieldMessage";
import { useFieldFocus } from "./useFieldFocus";

export interface TextControlProps extends FieldControlProps {
  page: { width: number; height: number };
}

/** Undo and redo for a field that nothing was typed into, which has nothing of its own to undo. */
function historyKey(docId: number, e: KeyboardEvent): boolean {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return false;
  const key = e.key.toLowerCase();
  const { undo, redo } = useDocumentsStore.getState();
  if (key === "z") void (e.shiftKey ? redo(docId) : undo(docId));
  else if (key === "y" && !e.shiftKey) void redo(docId);
  else return false;
  return true;
}

/** A text field on a page, or a list that takes other text too. What is typed goes into the
 * document when the field is left. */
export function TextControl({ page, ...props }: TextControlProps) {
  const { t } = useTranslation();
  const { docId, field, widget, scale, isStop } = props;
  const id = useId();
  const control = useRef<HTMLInputElement & HTMLTextAreaElement>(null);
  /** What is being typed; null when nothing is. Also kept outside of state, for the moment the
   * field goes away. */
  const [draft, setDraft] = useState<string | null>(null);
  const typed = useRef<string | null>(null);
  const [focused, setFocused] = useState(false);
  const key = fieldKey(docId, field.id);
  const pending = useFormsStore((s) => s.pending[key]);
  const rejected = useFormsStore((s) => s.rejected[key]);
  const fill = useFormsStore((s) => s.fill);
  const forget = useFormsStore((s) => s.forget);
  useFieldFocus(control, docId, widget.id);

  const { kind, format } = field;
  const kept = typedText(format, optionLabel(kind, field.value[0] ?? ""));
  const text = draft ?? rejected ?? pending?.[0] ?? (pending ? "" : kept);
  const type = (next: string | null) => {
    typed.current = next;
    setDraft(next);
  };
  const commit = () => {
    const next = typed.current;
    if (next === null) return;
    type(null);
    if (next !== kept) void fill(docId, field, next === "" ? [] : [next]);
    else forget(docId, field.id);
  };
  useCommitOnLeave(control, commit);

  const open = focused || pending !== undefined || rejected !== undefined;
  const settings = kind.type === "text" ? kind : null;
  const cell =
    settings?.comb && settings.maxLength ? (widget.rect.width * scale) / settings.maxLength : 0;
  const unsupported = focused && !settings?.password ? unsupportedCharacters(text) : [];
  const messageId = `${id}-message`;

  const className = cn(
    fieldClasses(props, open, rejected !== undefined),
    settings?.multiline && "resize-none",
  );
  const shared = {
    ref: control,
    className,
    value: text,
    title: fieldLabel(field),
    "aria-label": fieldLabel(field),
    "aria-required": field.required || undefined,
    "aria-invalid": rejected !== undefined || undefined,
    "aria-describedby": rejected !== undefined || unsupported.length > 0 ? messageId : undefined,
    tabIndex: isStop ? 0 : -1,
    maxLength: settings?.maxLength ?? undefined,
    onFocus: () => {
      setFocused(true);
    },
    onBlur: () => {
      setFocused(false);
      commit();
    },
    onChange: (e: { target: { value: string } }) => {
      type(e.target.value);
    },
    onKeyDown: (e: KeyboardEvent) => {
      if (draft === null && historyKey(docId, e)) {
        e.preventDefault();
        return;
      }
      const finished = e.key === "Enter" && !settings?.multiline;
      if (!finished && e.key !== "Escape") return;
      // Escape takes back what was typed.
      e.preventDefault();
      e.stopPropagation();
      if (!finished) {
        type(null);
        forget(docId, field.id);
      }
      focusDocumentView(docId);
    },
  };
  const style = textStyle(props, open);
  const input = {
    ...shared,
    type: settings?.password ? "password" : "text",
    autoComplete: "off",
    spellCheck: false,
    list: kind.type === "dropdown" ? `${id}-choices` : undefined,
  };

  return (
    <>
      {settings?.multiline ? (
        <textarea {...shared} spellCheck style={style} />
      ) : cell > 0 ? (
        // The input is a box wider than what is seen of it. Otherwise it would scroll to make
        // room for the caret after the last character, and the characters would leave their boxes.
        <span className={cn(className, "overflow-clip")}>
          <input
            {...input}
            className="m-0 h-full border-0 bg-transparent text-inherit outline-none"
            style={{ ...style, ...cellStyle(cell) }}
          />
        </span>
      ) : (
        <input {...input} style={style} />
      )}
      {kind.type === "dropdown" ? (
        <datalist id={`${id}-choices`}>
          {kind.options.map((o) => (
            <option key={o.value} value={o.label} />
          ))}
        </datalist>
      ) : null}
      {rejected !== undefined || unsupported.length > 0 ? (
        <FieldMessage
          id={messageId}
          tone={rejected !== undefined ? "danger" : "warning"}
          rect={widget.rect}
          page={page}
          scale={scale}
        >
          {rejected !== undefined
            ? fieldHint(field)
            : t("annotate.unsupported", { characters: unsupported.slice(0, 5).join(" ") })}
        </FieldMessage>
      ) : null}
    </>
  );
}

/** Spreads characters over the boxes of a field that has one for each, `cell` px wide. */
function cellStyle(cell: number): CSSProperties {
  return {
    width: `calc(100% + ${cell}px)`,
    fontFamily: "monospace",
    letterSpacing: `calc(${cell}px - 1ch)`,
    padding: `0 0 0 calc((${cell}px - 1ch) / 2)`,
  };
}
