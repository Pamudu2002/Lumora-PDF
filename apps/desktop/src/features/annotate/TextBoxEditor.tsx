import { useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useCommitOnLeave } from "@/components/ui/useCommitOnLeave";
import { styledKind, unsupportedCharacters } from "@/lib/annotationStyle";
import type { TextFont } from "@/lib/ipc";
import { cssColor } from "@/lib/markColors";
import { useAnnotateStore, type TextEditor } from "@/stores/annotate";
import { addAndSelect } from "./placeTool";

/** Fonts as wide as the standard PDF ones, so lines break in the same places. */
const FONTS: Record<TextFont, string> = {
  sans: "Arial, Helvetica, sans-serif",
  serif: '"Times New Roman", Times, serif',
  mono: '"Courier New", Courier, monospace',
};
/** Space between the border and the text, in points. */
const PADDING = 3;

export interface TextBoxEditorProps {
  editor: TextEditor;
  scale: number;
}

/** Writing in a text box, right on the page. The box grows with the text. */
export function TextBoxEditor({ editor, scale }: TextBoxEditorProps) {
  const { t } = useTranslation();
  const field = useRef<HTMLTextAreaElement>(null);
  const done = useRef(false);
  const [text, setText] = useState(editor.text);
  const [height, setHeight] = useState(editor.rect.height);
  const { docId, page, id, rect, style } = editor;

  useLayoutEffect(() => {
    const element = field.current;
    if (!element) return;
    // Measured at its smallest, so it also gets lower when lines are deleted.
    element.style.height = "0";
    const needed = element.scrollHeight / scale + style.width * 2;
    element.style.height = "";
    setHeight(Math.max(rect.height, Math.ceil(needed)));
  }, [text, scale, rect.height, style.width]);

  const commit = () => {
    if (done.current) return;
    done.current = true;
    const { editor: open, setEditor, remove, update } = useAnnotateStore.getState();
    if (open === editor) setEditor(null);
    const contents = text.replace(/\s+$/, "");
    const box = { ...rect, height };
    if (id === null) {
      if (contents === "") return;
      const kind = styledKind(
        { type: "freeText", font: "sans", fontSize: 12, align: "left", width: 0, fill: null },
        style,
      );
      const { color, opacity } = style;
      void addAndSelect(docId, page, { kind, rect: box, color, opacity, contents });
    } else if (contents === "") {
      void remove({ docId, page, id });
    } else if (contents !== editor.text) {
      void update({ docId, page, id }, { contents, rect: box });
    }
  };
  useCommitOnLeave(field, commit);

  const unsupported = unsupportedCharacters(text);
  return (
    <div
      data-annotation-ui
      className="pointer-events-auto absolute"
      style={{ left: rect.x * scale, top: rect.y * scale, width: rect.width * scale }}
    >
      <textarea
        ref={field}
        autoFocus
        aria-label={t("annotate.textBox")}
        spellCheck
        value={text}
        className="m-0 block w-full resize-none overflow-hidden bg-paper outline-2 outline-offset-2 outline-brand"
        style={{
          height: height * scale,
          padding: PADDING * scale,
          borderStyle: "solid",
          borderWidth: style.width * scale,
          borderColor: cssColor(style.color),
          color: cssColor(style.color),
          backgroundColor: style.fill ? cssColor(style.fill) : undefined,
          fontFamily: FONTS[style.font],
          fontSize: style.fontSize * scale,
          lineHeight: 1.2,
          textAlign: style.align,
        }}
        onFocus={(e) => {
          e.currentTarget.setSelectionRange(text.length, text.length);
        }}
        onChange={(e) => {
          setText(e.target.value);
        }}
        onBlur={(e) => {
          // Still the focused element: the user went to another window. Nothing to keep yet.
          if (document.activeElement === e.currentTarget && text === editor.text) return;
          commit();
        }}
        onKeyDown={(e) => {
          if (e.key !== "Escape") return;
          e.stopPropagation();
          e.currentTarget.blur();
        }}
      />
      {unsupported.length > 0 ? (
        <p
          role="status"
          className="mt-2 mb-0 rounded-md bg-warning-soft px-2 py-1 text-label text-ink"
        >
          {t("annotate.unsupported", { characters: unsupported.slice(0, 5).join(" ") })}
        </p>
      ) : null}
    </div>
  );
}
