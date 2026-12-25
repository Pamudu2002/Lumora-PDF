// Typed wrappers over the generated tauri-specta bindings. UI code imports from here, not from
// ./bindings directly, so results are unwrapped and IPC types are normalized in one place.
import {
  commands,
  events,
  type Annotation as RawAnnotation,
  type AnnotationChanges as RawChanges,
  type AnnotationKind as RawKind,
  type AppError,
  type Color,
  type CommentFormat,
  type CompressPreset,
  type Compressed,
  type DocInfo,
  type DocumentProperties,
  type EditOutcome as RawEditOutcome,
  type EditStatus as RawEditStatus,
  type EngineErrorKind,
  type FieldFormat,
  type FieldKind,
  type FieldOption,
  type FieldStyle as RawFieldStyle,
  type FieldValue,
  type FormDataFormat,
  type JobProgressEvent,
  type LineEnding,
  type LinkTarget,
  type MarkupStyle,
  type MergePart,
  type Negative,
  type OutlineItem,
  type PrintJob,
  type PrintOutcome,
  type Point as RawPoint,
  type PrinterInfo,
  type RecoverableDocument,
  type Rect as RawRect,
  type SavedView,
  type SearchOptions,
  type Separators,
  type SplitBy,
  type SplitFile,
  type SplitGroup,
  type TableCopies,
  type TableSummary,
  type TextAlign,
  type TextFont,
} from "./bindings";

export type {
  Color,
  CommentFormat,
  CompressPreset,
  Compressed,
  DocInfo,
  DocumentProperties,
  EngineErrorKind,
  FieldFormat,
  FieldKind,
  FieldOption,
  FieldValue,
  FormDataFormat,
  JobProgressEvent,
  LineEnding,
  LinkTarget,
  MarkupStyle,
  MergePart,
  Negative,
  OutlineItem,
  PrintJob,
  PrintOutcome,
  PrinterInfo,
  RecoverableDocument,
  SavedView,
  SearchOptions,
  Separators,
  SplitBy,
  SplitFile,
  SplitGroup,
  TableCopies,
  TableSummary,
  TextAlign,
  TextFont,
};

/** A rectangle in display points (top-left origin). */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** A run of text on one line and where it's drawn. */
export interface TextRun {
  text: string;
  rect: Rect;
}

/** The text of one page, in reading order. */
export interface PageText {
  runs: TextRun[];
}

/** A rect with every coordinate present, or null (floats that weren't finite arrive as null). */
function finiteRect(r: RawRect): Rect | null {
  const { x, y, width, height } = r;
  return x === null || y === null || width === null || height === null
    ? null
    : { x, y, width, height };
}

/** A point in display points. */
export interface Point {
  x: number;
  y: number;
}

/** What an annotation is, with the data specific to its type. */
export type AnnotationKind =
  | { type: "markup"; style: MarkupStyle; rects: Rect[] }
  | { type: "note"; icon: string }
  | {
      type: "freeText";
      font: TextFont;
      fontSize: number;
      align: TextAlign;
      width: number;
      fill: Color | null;
    }
  | { type: "ink"; strokes: Point[][]; width: number }
  | { type: "square"; width: number; fill: Color | null }
  | { type: "circle"; width: number; fill: Color | null }
  | {
      type: "line";
      start: Point;
      end: Point;
      width: number;
      startEnding: LineEnding;
      endEnding: LineEnding;
    }
  | { type: "polygon"; points: Point[]; width: number; fill: Color | null }
  | { type: "polyLine"; points: Point[]; width: number }
  | { type: "stamp"; name: string }
  | { type: "other"; subtype: string };

/** An annotation on a page. */
export interface Annotation {
  id: string;
  page: number;
  kind: AnnotationKind;
  /** Its bounding box. */
  rect: Rect;
  color: Color | null;
  opacity: number;
  /** The comment, or the text of a text box. */
  contents: string;
  author: string | null;
  /** When it last changed (ISO 8601). */
  modified: string | null;
  replyTo: string | null;
  state: string | null;
  /** False when the file locks it. */
  editable: boolean;
}

/** An annotation to add. */
export interface NewAnnotation {
  kind: AnnotationKind;
  /** Where notes, text boxes, rectangles, ellipses and stamps go. */
  rect: Rect | null;
  color: Color;
  opacity: number;
  contents: string;
  author: string | null;
  replyTo: string | null;
  state: string | null;
}

/** Changes to an annotation; properties left out stay as they are. */
export interface AnnotationChanges {
  color?: Color;
  opacity?: number;
  contents?: string;
  author?: string;
  kind?: AnnotationKind;
  rect?: Rect;
  /** Moves it, keeping its look. */
  offset?: Point;
}

/** One change to a document's annotations. */
export type AnnotationEdit =
  | { type: "add"; page: number; annotation: NewAnnotation; imagePath?: string }
  | { type: "update"; page: number; id: string; changes: AnnotationChanges }
  | { type: "delete"; page: number; id: string };

/** An annotation with its replies. */
export interface Comment {
  annotation: Annotation;
  /** The text it marks. */
  quote: string;
  replies: Annotation[];
  /** "Accepted", "Rejected", "Completed", "Cancelled" or null. */
  status: string | null;
}

const NO_CHANGES: RawChanges = {
  color: null,
  opacity: null,
  contents: null,
  author: null,
  kind: null,
  rect: null,
  offset: null,
};

function finitePoint({ x, y }: RawPoint): Point {
  return { x: x ?? 0, y: y ?? 0 };
}

/** A kind with every number present (floats that weren't finite arrive as null). */
function toKind(kind: RawKind): AnnotationKind {
  switch (kind.type) {
    case "markup":
      return {
        ...kind,
        rects: kind.rects.map(finiteRect).filter((r): r is Rect => r !== null),
      };
    case "note":
    case "stamp":
    case "other":
      return kind;
    case "freeText":
      return { ...kind, fontSize: kind.fontSize ?? 12, width: kind.width ?? 0 };
    case "ink":
      return {
        ...kind,
        strokes: kind.strokes.map((s) => s.map(finitePoint)),
        width: kind.width ?? 1,
      };
    case "square":
    case "circle":
      return { ...kind, width: kind.width ?? 1 };
    case "line":
      return {
        ...kind,
        start: finitePoint(kind.start),
        end: finitePoint(kind.end),
        width: kind.width ?? 1,
      };
    case "polygon":
    case "polyLine":
      return { ...kind, points: kind.points.map(finitePoint), width: kind.width ?? 1 };
  }
}

function toAnnotation(raw: RawAnnotation): Annotation | null {
  const rect = finiteRect(raw.rect);
  return rect && { ...raw, rect, kind: toKind(raw.kind), opacity: raw.opacity ?? 1 };
}

/** A page's display size in points. */
export interface PageSize {
  widthPt: number;
  heightPt: number;
}

// Rust guarantees finite sizes; specta types f32 as `number | null` because JSON can't hold NaN.
function toPageSizes(sizes: { widthPt: number | null; heightPt: number | null }[]): PageSize[] {
  return sizes.map((s) => ({ widthPt: s.widthPt ?? 0, heightPt: s.heightPt ?? 0 }));
}

/** A document's state after a change, undo, redo or save. */
export interface EditStatus extends Omit<RawEditStatus, "pageSizes"> {
  /** Every page's size, when the pages may be different ones now; otherwise null. */
  pageSizes: PageSize[] | null;
}

/** The outcome of a change to annotations. */
export interface EditOutcome {
  annotations: string[];
  status: EditStatus;
}

function toStatus(raw: RawEditStatus): EditStatus {
  return { ...raw, pageSizes: raw.pageSizes ? toPageSizes(raw.pageSizes) : null };
}

function toOutcome(raw: RawEditOutcome): EditOutcome {
  return { ...raw, status: toStatus(raw.status) };
}

/** An open document as the UI uses it. */
export interface OpenDocument {
  id: number;
  path: string;
  fileName: string;
  info: DocInfo;
  pageSizes: PageSize[];
  revision: number;
  /** The revision that last changed what the pages are, for data about them that annotations
   * don't change, such as their text. */
  pagesRevision: number;
}

/** A failed command, carrying the engine's error kind. */
export class IpcError extends Error {
  readonly kind: EngineErrorKind;
  readonly detail: string;

  constructor(error: AppError) {
    super(error.detail);
    this.name = "IpcError";
    this.kind = error.kind;
    this.detail = error.detail;
  }
}

function unwrap<T>(result: { status: "ok"; data: T } | { status: "error"; error: AppError }): T {
  if (result.status === "error") {
    throw new IpcError(result.error);
  }
  return result.data;
}

/**
 * Opens a PDF (and adds it to the recent files). Pass the password for a protected file. Throws
 * {@link IpcError} on failure (kind `passwordRequired` or `wrongPassword` for protected files).
 */
export async function openDocument(
  path: string,
  password?: string,
): Promise<{ doc: OpenDocument; view: SavedView }> {
  const { document, view } = unwrap(await commands.openDocument(path, password ?? null));
  const doc = {
    ...document,
    pageSizes: toPageSizes(document.pageSizes),
    pagesRevision: document.revision,
  };
  return { doc, view };
}

/** Closes a document. Throws {@link IpcError} on failure. */
export async function closeDocument(docId: number): Promise<void> {
  unwrap(await commands.closeDocument(docId));
}

/** Tells the renderer which pages are mounted, so queued tiles of other pages are skipped. */
export async function setVisiblePages(docId: number, pages: number[]): Promise<void> {
  unwrap(await commands.setVisiblePages(docId, pages));
}

/** The document outline (bookmarks). Throws {@link IpcError} on failure. */
export async function getOutline(docId: number): Promise<OutlineItem[]> {
  return unwrap(await commands.getOutline(docId));
}

/** The text runs of one page, positioned in display points. Throws {@link IpcError} on failure. */
export async function getPageText(docId: number, page: number): Promise<PageText> {
  const raw = unwrap(await commands.getPageText(docId, page));
  const runs: TextRun[] = [];
  for (const run of raw.runs) {
    const rect = finiteRect(run.rect);
    if (rect) runs.push({ text: run.text, rect });
  }
  return { runs };
}

/** One match of a search. */
export interface SearchHit {
  page: number;
  /** The match's boxes on the page (one per line it spans), in display points. */
  rects: Rect[];
  /** Text around the match, for the results list. */
  snippet: string;
  /** Where the match sits in `snippet` (UTF-16 code units). */
  matchStart: number;
  matchLen: number;
}

/** A batch of search progress: new matches since the previous batch. */
export interface SearchProgress {
  docId: number;
  searchId: number;
  hits: SearchHit[];
  pagesSearched: number;
  pageCount: number;
  /** The last batch of this search. */
  done: boolean;
  /** The match limit cut the search short. */
  truncated: boolean;
}

/**
 * Starts finding `query` in a document from `startPage`, wrapping around, and returns the search
 * id. Results arrive through {@link onSearchProgress}. Cancels the document's previous search.
 */
export async function startSearch(
  docId: number,
  query: string,
  options: SearchOptions,
  startPage: number,
): Promise<number> {
  return unwrap(await commands.startSearch(docId, query, options, startPage));
}

/** Stops a document's running search. */
export async function cancelSearch(docId: number): Promise<void> {
  unwrap(await commands.cancelSearch(docId));
}

/** Calls `handler` with every search progress batch; resolves to an unlisten function. */
export async function onSearchProgress(
  handler: (progress: SearchProgress) => void,
): Promise<() => void> {
  return events.searchProgressEvent.listen(({ payload }) => {
    const { progress } = payload;
    const hits: SearchHit[] = [];
    for (const hit of progress.hits) {
      const rects = hit.rects.map(finiteRect).filter((r): r is Rect => r !== null);
      hits.push({ ...hit, rects });
    }
    handler({
      docId: payload.docId,
      searchId: payload.searchId,
      hits,
      pagesSearched: progress.pagesSearched,
      pageCount: progress.pageCount,
      done: progress.done,
      truncated: progress.truncated,
    });
  });
}

/** A clickable link area on a page. */
export interface PageLink {
  rect: Rect;
  target: LinkTarget;
}

/** The links on one page. Throws {@link IpcError} on failure. */
export async function getPageLinks(docId: number, page: number): Promise<PageLink[]> {
  const raw = unwrap(await commands.getPageLinks(docId, page));
  const links: PageLink[] = [];
  for (const link of raw) {
    const rect = finiteRect(link.rect);
    if (rect) links.push({ rect, target: link.target });
  }
  return links;
}

/** Loads the annotations of one page (without replies). Throws {@link IpcError} on failure. */
export async function getAnnotations(docId: number, page: number): Promise<Annotation[]> {
  const raw = unwrap(await commands.getAnnotations(docId, page));
  return raw.map(toAnnotation).filter((a): a is Annotation => a !== null && a.replyTo === null);
}

/** Adds, changes and deletes annotations: all as one step for undo, or none of them. */
export async function editAnnotations(
  docId: number,
  edits: AnnotationEdit[],
): Promise<EditOutcome> {
  const raw = edits.map((edit) => {
    if (edit.type === "add") return { ...edit, imagePath: edit.imagePath ?? null };
    if (edit.type === "delete") return edit;
    return { ...edit, changes: { ...NO_CHANGES, ...edit.changes } };
  });
  return toOutcome(unwrap(await commands.editAnnotations(docId, raw)));
}

/** Every comment in a document, by page and position. */
export async function getComments(docId: number): Promise<Comment[]> {
  const comments: Comment[] = [];
  for (const { annotation, replies, ...rest } of unwrap(await commands.getComments(docId))) {
    const own = toAnnotation(annotation);
    if (!own) continue;
    const answers = replies.map(toAnnotation).filter((r): r is Annotation => r !== null);
    comments.push({ ...rest, annotation: own, replies: answers });
  }
  return comments;
}

/** The text under some areas of a page. */
export async function getTextUnder(docId: number, page: number, rects: Rect[]): Promise<string> {
  return unwrap(await commands.getTextUnder(docId, page, rects));
}

/** The size in pixels of a picture that can be used as a stamp. */
export async function getPictureSize(path: string): Promise<{ width: number; height: number }> {
  return unwrap(await commands.getPictureSize(path));
}

/** Writes the document's comments to a file. */
export async function exportComments(
  docId: number,
  path: string,
  format: CommentFormat,
): Promise<void> {
  unwrap(await commands.exportComments(docId, path, format));
}

/** Adds the comments of an XFDF file; ones the document already has are skipped. */
export async function importComments(docId: number, path: string): Promise<EditOutcome> {
  return toOutcome(unwrap(await commands.importComments(docId, path)));
}

/** Saves a document as a new file. Resolves to its new path, name and state. */
export async function saveDocumentAs(
  docId: number,
  path: string,
): Promise<{ path: string; fileName: string; status: EditStatus }> {
  const { document, status } = unwrap(await commands.saveDocumentAs(docId, path));
  return { path: document.path, fileName: document.fileName, status: toStatus(status) };
}

/** Documents with changes that were never saved because Lumora ended unexpectedly. */
export async function listRecoverable(): Promise<RecoverableDocument[]> {
  return unwrap(await commands.listRecoverable());
}

/** Puts recovered changes back into their document, which must be open. */
export async function recoverChanges(id: string, docId: number): Promise<EditStatus> {
  return toStatus(unwrap(await commands.recoverChanges(id, docId)));
}

/** Deletes recovered changes. */
export async function discardRecoverable(id: string): Promise<void> {
  unwrap(await commands.discardRecoverable(id));
}

/** Undoes the last change to a document. */
export async function undoEdit(docId: number): Promise<EditStatus> {
  return toStatus(unwrap(await commands.undoEdit(docId)));
}

/** Makes the last undone change again. */
export async function redoEdit(docId: number): Promise<EditStatus> {
  return toStatus(unwrap(await commands.redoEdit(docId)));
}

/** Saves a document's changes to its file. Throws {@link IpcError} on failure. */
export async function saveDocument(docId: number): Promise<EditStatus> {
  return toStatus(unwrap(await commands.saveDocument(docId)));
}

/** Opens a web or email link in the system's default app. Ask the user before calling this. */
export async function openExternalLink(url: string): Promise<void> {
  unwrap(await commands.openExternalLink(url));
}

/** A recently opened file. */
export interface RecentFile {
  path: string;
  fileName: string;
  pageCount: number;
  /** When it was last opened (ms since the Unix epoch). */
  lastOpenedMs: number;
  /** False when the file has been moved or deleted. */
  exists: boolean;
}

/** Recently opened files, newest first. */
export async function listRecentFiles(): Promise<RecentFile[]> {
  return unwrap(await commands.listRecentFiles()).map(({ file, exists }) => ({
    path: file.path,
    fileName: file.fileName,
    pageCount: file.pageCount,
    lastOpenedMs: file.lastOpenedMs ?? 0,
    exists,
  }));
}

/** Takes a file off the recent list. */
export async function removeRecentFile(path: string): Promise<void> {
  unwrap(await commands.removeRecentFile(path));
}

/** Remembers the page and zoom of an open document for next time. */
export async function saveView(path: string, view: SavedView): Promise<void> {
  unwrap(await commands.saveView(path, view));
}

/** The PDFs Lumora was started with (from "Open with" or the command line). Empty after the first call. */
export async function takeStartupFiles(): Promise<string[]> {
  return commands.takeStartupFiles();
}

/** Calls `handler` with the PDFs another launch of Lumora asks this window to open. */
export async function onOpenFiles(handler: (paths: string[]) => void): Promise<() => void> {
  return events.openFilesEvent.listen(({ payload }) => {
    handler(payload.paths);
  });
}

/** Facts for the Document properties dialog. Throws {@link IpcError} on failure. */
export async function getProperties(docId: number): Promise<DocumentProperties> {
  return unwrap(await commands.getProperties(docId));
}

/** Saves the UI settings (a JSON object) in the local database. */
export async function saveSettings(json: string): Promise<void> {
  unwrap(await commands.saveSettings(json));
}

/** The printers installed for this user, the default one first. */
export async function listPrinters(): Promise<PrinterInfo[]> {
  return unwrap(await commands.listPrinters());
}

/**
 * Prints the pages laid out in the print-only container straight to a printer with these
 * settings (no system print window). Resolves once the printer has the job.
 */
export async function printPages(job: PrintJob): Promise<PrintOutcome> {
  return unwrap(await commands.printPages(job));
}

/** Distances from the edges of a page as shown, in points. */
export interface Margins {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** One change to a document's pages, given by their index before the change. */
export type PageEdit =
  | { type: "move"; pages: number[]; before: number }
  | { type: "rotate"; pages: number[]; degrees: number }
  | { type: "delete" | "duplicate"; pages: number[] }
  | { type: "insertBlank"; before: number; widthPt: number; heightPt: number }
  | { type: "insertPictures"; before: number; paths: string[] }
  | {
      type: "insertPdf";
      before: number;
      path: string;
      password: string | null;
      pages: number[] | null;
    }
  | { type: "crop"; pages: number[]; margins: Margins | null };

/** Changes a document's pages. Resolves to where the pages it was about are now. */
export async function editPages(
  docId: number,
  edit: PageEdit,
): Promise<{ pages: number[]; status: EditStatus }> {
  const { pages, status } = unwrap(await commands.editPages(docId, edit));
  return { pages, status: toStatus(status) };
}

/** What a file that can be merged or inserted holds. */
export interface FileSummary {
  pageCount: number;
  isPicture: boolean;
  /** In bytes. */
  fileSize: number;
}

/**
 * Looks into a PDF or picture without opening it in a tab. Throws {@link IpcError} (kind
 * `passwordRequired` or `wrongPassword` for protected files).
 */
export async function inspectFile(path: string, password?: string): Promise<FileSummary> {
  const summary = unwrap(await commands.inspectFile(path, password ?? null));
  return { ...summary, fileSize: summary.fileSize ?? 0 };
}

/** Puts files together as one new PDF. Runs as job `jobId`. */
export async function mergeFiles(jobId: number, parts: MergePart[], target: string): Promise<void> {
  unwrap(await commands.mergeFiles(jobId, parts, target));
}

/** Writes pages of a document to a new PDF. Runs as job `jobId`. */
export async function extractPages(
  jobId: number,
  docId: number,
  pages: number[],
  target: string,
): Promise<void> {
  unwrap(await commands.extractPages(jobId, docId, pages, target));
}

/** The files a document would be split into. */
export async function planSplit(docId: number, by: SplitBy): Promise<SplitGroup[]> {
  return unwrap(await commands.planSplit(docId, by));
}

/** Splits a document into new files in a folder. Runs as job `jobId`; resolves to the files. */
export async function splitDocument(
  jobId: number,
  docId: number,
  files: SplitFile[],
  folder: string,
): Promise<string[]> {
  return unwrap(await commands.splitDocument(jobId, docId, files, folder));
}

/** Makes a smaller copy of a document, to save or discard next. Runs as job `jobId`. */
export async function compressDocument(
  jobId: number,
  docId: number,
  preset: CompressPreset,
): Promise<Compressed> {
  return unwrap(await commands.compressDocument(jobId, docId, preset));
}

/** Saves the smaller copy of a document. */
export async function saveCompressed(docId: number, target: string): Promise<void> {
  unwrap(await commands.saveCompressed(docId, target));
}

/** Deletes the smaller copy of a document. */
export async function discardCompressed(docId: number): Promise<void> {
  unwrap(await commands.discardCompressed(docId));
}

/** How a form field looks. */
export interface FieldStyle extends Omit<RawFieldStyle, "fontSize"> {
  /** In points; 0 fits the text to the field. */
  fontSize: number;
}

/** A place where a form field is shown. */
export interface FieldWidget {
  id: string;
  page: number;
  rect: Rect;
  /** Its turn when moving through the document with the Tab key. */
  order: number;
  /** For checkboxes and radio buttons: the value that turns this one on. */
  state: string | null;
}

/** A form field. One field can be shown in several places. */
export interface FormField {
  id: string;
  /** Its full name, with the names of the groups it is in before dots. */
  name: string;
  /** What to call it for people, if the file says so. */
  label: string | null;
  kind: FieldKind;
  /** The text, the option that is on, or the selected options; empty when nothing is filled in. */
  value: string[];
  default: string[];
  required: boolean;
  readOnly: boolean;
  format: FieldFormat;
  /** The smallest and largest number it accepts. */
  range: [number | null, number | null] | null;
  /** True when Lumora works out its value from other fields. */
  calculated: boolean;
  style: FieldStyle;
  widgets: FieldWidget[];
}

/** The form of a document. */
export interface Form {
  fields: FormField[];
  /** True when some fields need JavaScript that Lumora doesn't run. */
  needsScripts: boolean;
  /** True when the document only stands in for a form in Adobe's XFA format. */
  xfaOnly: boolean;
}

/** A form field to add. */
export interface NewField {
  page: number;
  rect: Rect;
  /** A radio button with the name of an existing group joins it. */
  name: string;
  label: string | null;
  kind: FieldKind;
  state: string | null;
  style: FieldStyle;
}

/** Changes to a form field; properties left out stay as they are. */
export interface FieldChanges {
  name?: string;
  label?: string;
  kind?: FieldKind;
  default?: string[];
  required?: boolean;
  readOnly?: boolean;
  format?: FieldFormat;
  style?: FieldStyle;
}

/** One change to a document's form. For `fields`, null means all of them. */
export type FormEdit =
  | { type: "fill"; values: FieldValue[] }
  | { type: "reset" | "clear" | "flatten"; fields: string[] | null }
  | { type: "add"; fields: NewField[] }
  | { type: "update"; id: string; changes: FieldChanges }
  | { type: "setState"; widget: string; state: string }
  | { type: "place"; places: { id: string; rect: Rect }[] }
  | { type: "delete"; widgets: string[] };

const NO_FIELD_CHANGES = {
  name: null,
  label: null,
  kind: null,
  default: null,
  required: null,
  readOnly: null,
  format: null,
  style: null,
};

function toFieldStyle(raw: RawFieldStyle): FieldStyle {
  return { ...raw, fontSize: raw.fontSize ?? 0 };
}

/** The document's form. Throws {@link IpcError} on failure. */
export async function getForm(docId: number): Promise<Form> {
  const raw = unwrap(await commands.getForm(docId));
  const fields = raw.fields.map((field): FormField => {
    const widgets: FieldWidget[] = [];
    for (const widget of field.widgets) {
      const rect = finiteRect(widget.rect);
      if (rect) widgets.push({ ...widget, rect });
    }
    return { ...field, style: toFieldStyle(field.style), widgets };
  });
  return { ...raw, fields };
}

/** Changes the form as one step for undo. The outcome's `annotations` are the ids of the widgets
 * that changed. Throws {@link IpcError} (kind `invalidValue` when a value doesn't fit). */
export async function editForm(docId: number, edit: FormEdit): Promise<EditOutcome> {
  const raw =
    edit.type === "update" ? { ...edit, changes: { ...NO_FIELD_CHANGES, ...edit.changes } } : edit;
  return toOutcome(unwrap(await commands.editForm(docId, raw)));
}

/** Writes the values of the form to a file. */
export async function exportFormData(
  docId: number,
  path: string,
  format: FormDataFormat,
): Promise<void> {
  unwrap(await commands.exportFormData(docId, path, format));
}

/** Fills in the form with the values of an FDF, XFDF, JSON or CSV file. */
export async function importFormData(docId: number, path: string): Promise<EditOutcome> {
  return toOutcome(unwrap(await commands.importFormData(docId, path)));
}

/** Looks into a CSV file with values for a form. */
export async function inspectFormTable(path: string): Promise<TableSummary> {
  return unwrap(await commands.inspectFormTable(path));
}

/** Makes a filled copy for each line of a CSV file. Runs as job `jobId`; resolves to the files. */
export async function fillFromTable(
  jobId: number,
  docId: number,
  copies: TableCopies,
): Promise<string[]> {
  return unwrap(await commands.fillFromTable(jobId, docId, copies));
}

/** Suggests fields for places that look like ones; changes nothing. Runs as job `jobId`. */
export async function detectFormFields(jobId: number, docId: number): Promise<NewField[]> {
  const fields: NewField[] = [];
  for (const raw of unwrap(await commands.detectFormFields(jobId, docId))) {
    const rect = finiteRect(raw.rect);
    if (rect) fields.push({ ...raw, rect, style: toFieldStyle(raw.style) });
  }
  return fields;
}

/** Stops a job; its command then throws an {@link IpcError} of kind `cancelled`. */
export async function cancelJob(jobId: number): Promise<void> {
  await commands.cancelJob(jobId);
}

/** Calls `handler` as jobs get further; resolves to an unlisten function. */
export async function onJobProgress(
  handler: (progress: JobProgressEvent) => void,
): Promise<() => void> {
  return events.jobProgressEvent.listen(({ payload }) => {
    handler(payload);
  });
}
