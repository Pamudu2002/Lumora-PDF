import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { useCommitOnLeave } from "@/components/ui/useCommitOnLeave";
import { useAnnotateStore, type TextEditor } from "@/stores/annotate";
import { addAndSelect } from "./placeTool";

/** The pop-up a note is written in. An empty new note is dropped. */
export function NoteEditor({ editor }: { editor: TextEditor }) {
  const { t } = useTranslation();
  const field = useRef<HTMLTextAreaElement>(null);
  const done = useRef(false);
  const [text, setText] = useState(editor.text);

  const commit = () => {
    if (done.current) return;
    done.current = true;
    const { docId, page, id, rect, style } = editor;
    const { editor: open, setEditor, update } = useAnnotateStore.getState();
    if (open === editor) setEditor(null);
    const contents = text.trim();
    if (id !== null) {
      if (contents !== editor.text) void update({ docId, page, id }, { contents });
    } else if (contents !== "") {
      const { color, opacity } = style;
      const kind = { type: "note", icon: "Comment" } as const;
      void addAndSelect(docId, page, { kind, rect, color, opacity, contents });
    }
  };
  useCommitOnLeave(field, commit);

  return (
    <div
      role="group"
      aria-label={t("annotate.note")}
      data-annotation-ui
      className="flex w-64 flex-col gap-2 rounded-lg border border-line bg-surface-raised p-3 shadow-popover"
    >
      <span className="text-label font-semibold text-ink">{t("annotate.note")}</span>
      <textarea
        ref={field}
        autoFocus
        rows={4}
        aria-label={t("annotate.noteText")}
        placeholder={t("annotate.notePlaceholder")}
        value={text}
        className="w-full resize-none rounded-md border border-line-strong bg-surface px-3 py-2 text-body text-ink outline-none focus:border-focus"
        onChange={(e) => {
          setText(e.target.value);
        }}
        onBlur={(e) => {
          // Still the focused element: the user went to another window. Nothing to keep yet.
          if (document.activeElement === e.currentTarget && text === editor.text) return;
          commit();
        }}
        onKeyDown={(e) => {
          if (e.key !== "Escape" && !(e.key === "Enter" && (e.ctrlKey || e.metaKey))) return;
          e.preventDefault();
          e.stopPropagation();
          e.currentTarget.blur();
        }}
      />
      {/* Leaving the field is what keeps the note; the button is there to be found. */}
      <Button size="sm" className="self-end">
        {t("annotate.done")}
      </Button>
    </div>
  );
}
