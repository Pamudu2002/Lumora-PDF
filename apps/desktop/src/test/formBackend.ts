import type { EditStatus, FieldValue, Form, FormEdit, FormField } from "@/lib/ipc";
import { installTauriMocks } from "./tauri";

const BLACK = { r: 0, g: 0, b: 0 };

/** A field with one place on the first page, or the given ones. */
export function formField(name: string, part: Partial<FormField> = {}): FormField {
  return {
    id: name,
    name,
    label: null,
    kind: { type: "text", multiline: false, password: false, comb: false, maxLength: null },
    value: [],
    default: [],
    required: false,
    readOnly: false,
    format: { type: "plain" },
    range: null,
    calculated: false,
    style: { font: "sans", fontSize: 0, align: "left", color: BLACK, border: null, fill: null },
    widgets: [widget(`${name}@0`, 0)],
    ...part,
  };
}

/** A place on the first page, below the ones with a lower `order`. */
export function widget(id: string, order: number, state: string | null = null) {
  return { id, page: 0, rect: { x: 40, y: 40 + order * 30, width: 200, height: 20 }, order, state };
}

/** Rejects a command the way Tauri does. */
function reject(kind: string): never {
  // eslint-disable-next-line @typescript-eslint/only-throw-error -- how Tauri rejects
  throw { kind, detail: "test" };
}

/** A stand-in for the engine: a one-page document with a form that can be filled in and changed,
 * with undo and redo. The value "bad" fits no field. */
export function mockForm(fields: FormField[], rest: Partial<Omit<Form, "fields">> = {}) {
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  const answers: Record<string, unknown> = {};
  let now = fields.map((f, i) => ({
    ...f,
    widgets: f.widgets.map((w) => (f.widgets.length === 1 ? { ...widget(w.id, i, w.state) } : w)),
  }));
  const undo: FormField[][] = [];
  const redo: FormField[][] = [];
  let revision = 0;
  let added = 0;

  const status = (): EditStatus => ({
    revision,
    dirty: undo.length > 0,
    canUndo: undo.length > 0,
    canRedo: redo.length > 0,
    pageSizes: null,
  });
  const filled = (values: FieldValue[]) => {
    if (values.some((v) => v.value[0] === "bad")) reject("invalidValue");
    return now.map((f) => ({ ...f, value: values.find((v) => v.id === f.id)?.value ?? f.value }));
  };
  const change = (edit: FormEdit): [FormField[], string[]] => {
    switch (edit.type) {
      case "fill":
        return [filled(edit.values), []];
      case "clear":
      case "reset":
        return [
          now.map((f) =>
            edit.fields && !edit.fields.includes(f.id)
              ? f
              : { ...f, value: edit.type === "clear" ? [] : f.default },
          ),
          [],
        ];
      case "flatten":
        return [now.filter((f) => edit.fields && !edit.fields.includes(f.id)), []];
      case "add": {
        const made = edit.fields.map(({ name, kind, rect, page, state, style }) => {
          added += 1;
          const place = { id: `new${added}`, page, rect, order: 100 + added, state };
          return formField(name, { id: `field${added}`, kind, style, widgets: [place] });
        });
        return [[...now, ...made], made.flatMap((f) => f.widgets.map((w) => w.id))];
      }
      case "update": {
        const given = Object.fromEntries(
          Object.entries<unknown>({ ...edit.changes }).filter(([, v]) => v !== null),
        );
        return [now.map((f) => (f.id === edit.id ? { ...f, ...given } : f)), []];
      }
      case "place": {
        const rects = new Map(edit.places.map((p) => [p.id, p.rect]));
        return [
          now.map((f) => ({
            ...f,
            widgets: f.widgets.map((w) => ({ ...w, rect: rects.get(w.id) ?? w.rect })),
          })),
          [],
        ];
      }
      case "delete":
        return [now.filter((f) => !f.widgets.some((w) => edit.widgets.includes(w.id))), []];
      default:
        return [now, []];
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
            path: "C:\\files\\form.pdf",
            fileName: "form.pdf",
            info: {
              pageCount: 1,
              title: null,
              author: null,
              isEncrypted: false,
              hasForms: true,
              pdfVersion: "1.7",
            },
            pageSizes: [{ widthPt: 612, heightPt: 792 }],
            revision: 0,
          },
          view: { page: 0, zoom: 0.75, zoomMode: "custom" },
        };
      case "get_page_text":
        return { runs: [] };
      case "get_page_links":
      case "get_outline":
        return [];
      case "get_form":
        return { needsScripts: false, xfaOnly: false, ...rest, fields: now } satisfies Form;
      case "edit_form": {
        const [next, annotations] = change(args.edit as FormEdit);
        undo.push(now);
        redo.length = 0;
        now = next;
        revision += 1;
        return { annotations, status: status() };
      }
      case "undo_edit":
      case "redo_edit": {
        const [from, to] = cmd === "undo_edit" ? [undo, redo] : [redo, undo];
        to.push(now);
        now = from.pop() ?? now;
        revision += 1;
        return status();
      }
      default:
        return undefined;
    }
  });

  return {
    fields: () => now,
    /** The value of a field. */
    value: (name: string) => now.find((f) => f.name === name)?.value,
    /** The changes that were asked for, in order. */
    edits: () => calls.filter((c) => c.cmd === "edit_form").map((c) => c.args.edit as FormEdit),
    /** The arguments a command was last called with. */
    lastArgs: (cmd: string) => calls.filter((c) => c.cmd === cmd).at(-1)?.args,
    /** Makes a command reply with something else: a value, or a function of its arguments. */
    answer: (cmd: string, reply: unknown) => {
      answers[cmd] = reply;
    },
  };
}
