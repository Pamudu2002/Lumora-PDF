import type { Annotation, AnnotationEdit, Comment, RecoverableDocument } from "@/lib/ipc";
import { installTauriMocks } from "./tauri";

/** Rejects a command the way Tauri does. */
function reject(kind: string): never {
  // eslint-disable-next-line @typescript-eslint/only-throw-error -- how Tauri rejects
  throw { kind, detail: "test" };
}

/** A stand-in for the engine: a one-page document with two lines of text that keeps its
 * annotations, with undo, redo and saving. */
export function mockAnnotatedDocument(initial: Partial<Annotation>[] = []) {
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  const answers: Record<string, unknown> = {};
  const failing = new Map<string, string>();
  let nextId = 10;
  const whole = (part: Partial<Annotation>): Annotation => {
    nextId += 1;
    return {
      id: `${nextId}.0`,
      page: 0,
      kind: { type: "note", icon: "Comment" },
      rect: { x: 0, y: 0, width: 24, height: 24 },
      color: { r: 255, g: 228, b: 92 },
      opacity: 1,
      contents: "",
      author: null,
      modified: null,
      replyTo: null,
      state: null,
      editable: true,
      ...part,
    };
  };
  let items = initial.map(whole);
  const undo: Annotation[][] = [];
  const redo: Annotation[][] = [];
  let revision = 0;
  let saved = items;
  const status = () => ({
    revision,
    dirty: items !== saved,
    canUndo: undo.length > 0,
    canRedo: redo.length > 0,
  });

  const edit = (edits: AnnotationEdit[]) => {
    let next = items;
    const annotations: string[] = [];
    for (const e of edits) {
      if (e.type === "add") {
        const added = whole({
          ...e.annotation,
          page: e.page,
          rect: e.annotation.rect ?? { x: 0, y: 0, width: 10, height: 10 },
        });
        annotations.push(added.id);
        next = [...next, added];
      } else if (e.type === "delete") {
        annotations.push(e.id);
        next = next.filter((a) => a.id !== e.id && a.replyTo !== e.id);
      } else {
        annotations.push(e.id);
        const { offset, ...rest } = e.changes;
        const given = Object.fromEntries(
          Object.entries<unknown>(rest).filter(([, v]) => v !== null),
        );
        next = next.map((a) => {
          if (a.id !== e.id) return a;
          const rect = offset
            ? { ...a.rect, x: a.rect.x + offset.x, y: a.rect.y + offset.y }
            : a.rect;
          return { ...a, rect, ...given };
        });
      }
    }
    undo.push(items);
    redo.length = 0;
    items = next;
    revision += 1;
    return { annotations, status: status() };
  };
  const step = (from: Annotation[][], to: Annotation[][]) => {
    to.push(items);
    items = from.pop() ?? [];
    revision += 1;
    return status();
  };
  const comments = (): Comment[] =>
    items
      .filter((a) => a.replyTo === null)
      .map((annotation) => {
        const replies = items.filter((a) => a.replyTo === annotation.id);
        const state = replies.filter((r) => r.state !== null).at(-1)?.state ?? null;
        return {
          annotation,
          quote: annotation.kind.type === "markup" ? "First line" : "",
          replies: replies.filter((r) => r.state === null),
          status: state === "None" ? null : state,
        };
      });

  installTauriMocks((cmd, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args });
    const failure = failing.get(cmd);
    if (failure) reject(failure);
    if (cmd in answers) return answers[cmd];
    switch (cmd) {
      case "open_document":
        return {
          document: {
            id: 1,
            path: "C:\\notes.pdf",
            fileName: "notes.pdf",
            info: {
              pageCount: 1,
              title: null,
              author: null,
              isEncrypted: false,
              hasForms: false,
              pdfVersion: "1.7",
            },
            pageSizes: [{ widthPt: 612, heightPt: 792 }],
            revision: 0,
          },
          view: { page: 0, zoom: 0.75, zoomMode: "custom" },
        };
      case "get_page_text":
        return {
          runs: [
            { text: "First line", rect: { x: 10, y: 50, width: 100, height: 10 } },
            { text: "of text", rect: { x: 10, y: 62, width: 70, height: 10 } },
          ],
        };
      case "get_page_links":
        return [];
      case "get_annotations":
        return items;
      case "get_comments":
        return comments();
      case "get_text_under":
        return "First line";
      case "edit_annotations":
        return edit(args.edits as AnnotationEdit[]);
      case "undo_edit":
        return step(undo, redo);
      case "redo_edit":
        return step(redo, undo);
      case "save_document":
        saved = items;
        return status();
      case "recover_changes":
        items = [...items, whole({ contents: "Recovered" })];
        revision += 1;
        return status();
      default:
        return undefined;
    }
  });

  return {
    /** The commands that change, save or recover a document, in order. */
    changes: () =>
      calls.map((c) => c.cmd).filter((cmd) => /^(edit_|undo|redo|save_document|recover)/.test(cmd)),
    /** The arguments a command was last called with. */
    lastArgs: (cmd: string) => calls.filter((c) => c.cmd === cmd).at(-1)?.args,
    items: () => items,
    /** Makes a command reply with something else. */
    answer: (cmd: string, reply: unknown) => {
      answers[cmd] = reply;
    },
    /** Makes a command fail with an error kind. */
    fail: (cmd: string, kind: string) => {
      failing.set(cmd, kind);
    },
  };
}

export const RECOVERABLE: RecoverableDocument = {
  id: "1-1",
  path: "C:\\notes.pdf",
  fileName: "notes.pdf",
  savedAt: 1_780_000_000,
};
