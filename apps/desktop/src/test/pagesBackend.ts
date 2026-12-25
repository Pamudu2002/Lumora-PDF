import type { FileSummary, PageEdit, PageSize } from "@/lib/ipc";
import { installTauriMocks } from "./tauri";

const LETTER: PageSize = { widthPt: 612, heightPt: 792 };

/** A stand-in for the engine: a document whose pages can be moved, copied and deleted. The name
 * of a page is its first place in the file, so tests can follow it around. */
export function mockPagedDocument(pageCount = 6) {
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  const answers: Record<string, unknown> = {};
  let pages = Array.from({ length: pageCount }, (_, i) => `${i + 1}`);
  const undo: string[][] = [];
  const redo: string[][] = [];
  let revision = 0;

  const status = () => ({
    revision,
    dirty: undo.length > 0,
    canUndo: undo.length > 0,
    canRedo: redo.length > 0,
    pageSizes: pages.map(() => LETTER),
  });
  /** Makes the change and returns where its pages are now. */
  const change = (edit: PageEdit): number[] => {
    const at = (from: number, count: number) => Array.from({ length: count }, (_, i) => from + i);
    switch (edit.type) {
      case "move": {
        const moved = edit.pages.map((p) => pages[p] ?? "?");
        const before = pages.filter((_, p) => p < edit.before && !edit.pages.includes(p));
        const after = pages.filter((_, p) => p >= edit.before && !edit.pages.includes(p));
        pages = [...before, ...moved, ...after];
        return at(before.length, moved.length);
      }
      case "delete":
        pages = pages.filter((_, p) => !edit.pages.includes(p));
        return [];
      case "duplicate": {
        const copies = edit.pages.map((p) => `${pages[p] ?? "?"} copy`);
        const end = Math.max(...edit.pages) + 1;
        pages = [...pages.slice(0, end), ...copies, ...pages.slice(end)];
        return at(end, copies.length);
      }
      case "insertBlank":
        pages = [...pages.slice(0, edit.before), "blank", ...pages.slice(edit.before)];
        return [edit.before];
      case "insertPictures":
      case "insertPdf": {
        const count = edit.type === "insertPdf" ? (edit.pages?.length ?? 3) : edit.paths.length;
        const added = at(0, count).map((i) => `new ${i + 1}`);
        pages = [...pages.slice(0, edit.before), ...added, ...pages.slice(edit.before)];
        return at(edit.before, count);
      }
      default:
        return edit.pages;
    }
  };

  installTauriMocks((cmd, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args });
    if (cmd in answers) {
      const answer = answers[cmd];
      return typeof answer === "function" ? (answer as (a: typeof args) => unknown)(args) : answer;
    }
    switch (cmd) {
      case "open_document":
        return {
          document: {
            id: 1,
            path: "C:\\files\\report.pdf",
            fileName: "report.pdf",
            info: {
              pageCount,
              title: null,
              author: null,
              isEncrypted: false,
              hasForms: false,
              pdfVersion: "1.7",
            },
            pageSizes: pages.map(() => LETTER),
            revision: 0,
          },
          view: { page: 0, zoom: 1, zoomMode: "custom" },
        };
      case "get_page_text":
        return { runs: [] };
      case "get_page_links":
      case "get_outline":
        return [];
      case "edit_pages": {
        const before = pages;
        const changed = change(args.edit as PageEdit);
        undo.push(before);
        redo.length = 0;
        revision += 1;
        return { pages: changed, status: status() };
      }
      case "undo_edit":
      case "redo_edit": {
        const [from, to] = cmd === "undo_edit" ? [undo, redo] : [redo, undo];
        to.push(pages);
        pages = from.pop() ?? pages;
        revision += 1;
        return status();
      }
      case "inspect_file":
        return { pageCount: 3, isPicture: false } satisfies Partial<FileSummary>;
      default:
        return undefined;
    }
  });

  return {
    /** The pages by name, in their order now. */
    pages: () => pages,
    /** The arguments a command was last called with. */
    lastArgs: (cmd: string) => calls.filter((c) => c.cmd === cmd).at(-1)?.args,
    called: (cmd: string) => calls.filter((c) => c.cmd === cmd).length,
    /** Makes a command reply with something else: a value, or a function of its arguments. */
    answer: (cmd: string, reply: unknown) => {
      answers[cmd] = reply;
    },
  };
}

/** Rejects a command the way Tauri does. */
export function failWith(kind: string): () => never {
  return () => {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- how Tauri rejects
    throw { kind, detail: "test" };
  };
}
