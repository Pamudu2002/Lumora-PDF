import { open, save } from "@tauri-apps/plugin-dialog";
import { settleEdits } from "@/features/annotate/saveChanges";
import { i18n } from "@/i18n";
import { extractPages, type OpenDocument } from "@/lib/ipc";
import { baseName, fileNameOf, siblingPath } from "@/lib/paths";
import { useDocumentsStore } from "@/stores/documents";
import { useJobsStore } from "@/stores/jobs";
import { useOrganizeStore } from "@/stores/organize";
import { NO_SELECTION, pageRanges } from "./selection";

const PICTURE_EXTENSIONS = ["png", "jpg", "jpeg"];

function selectedPages(docId: number): number[] {
  return [...(useOrganizeStore.getState().selections[docId] ?? NO_SELECTION).pages];
}

/** Turns the selected pages clockwise. */
export async function rotatePages(docId: number, degrees: 90 | -90): Promise<void> {
  const pages = selectedPages(docId);
  if (pages.length > 0)
    await useOrganizeStore.getState().edit(docId, { type: "rotate", pages, degrees });
}

export async function duplicatePages(docId: number): Promise<void> {
  const pages = selectedPages(docId);
  if (pages.length > 0) await useOrganizeStore.getState().edit(docId, { type: "duplicate", pages });
}

export async function deletePages(doc: OpenDocument): Promise<void> {
  const pages = selectedPages(doc.id);
  if (pages.length === 0) return;
  if (pages.length >= doc.info.pageCount) {
    useDocumentsStore.getState().reportFailure(doc.id, i18n.t("organize.keepOne"));
    return;
  }
  await useOrganizeStore.getState().edit(doc.id, { type: "delete", pages });
}

/** Asks for a file name and writes the selected pages there as a new PDF. */
export async function extractSelected(doc: OpenDocument): Promise<void> {
  const pages = selectedPages(doc.id);
  if (pages.length === 0) return;
  await settleEdits(doc.id);
  const count = pages.length;
  const name = i18n.t("extract.fileName", {
    count,
    name: baseName(doc.fileName),
    pages: pageRanges(pages),
  });
  const path = await save({
    defaultPath: siblingPath(doc.path, `${name}.pdf`),
    filters: [{ name: i18n.t("edit.pdfFiles"), extensions: ["pdf"] }],
  });
  if (path === null) return;
  const { run, finish } = useJobsStore.getState();
  const done = await run(i18n.t("extract.running"), (job) =>
    extractPages(job, doc.id, pages, path),
  );
  if (done) {
    finish({ ok: true, message: i18n.t("extract.done", { count, file: fileNameOf(path) }), path });
  }
}

/** Asks for the PDF to insert pages of; the insert dialog then asks where they go. */
export async function choosePdfToInsert(): Promise<void> {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: i18n.t("edit.pdfFiles"), extensions: ["pdf"] }],
  });
  if (path !== null) useOrganizeStore.getState().setInsertion({ kind: "pdf", path });
}

/** Asks for pictures to insert as pages; the insert dialog then asks where they go. */
export async function choosePicturesToInsert(): Promise<void> {
  const paths = await open({
    multiple: true,
    directory: false,
    filters: [{ name: i18n.t("annotate.pictureFiles"), extensions: PICTURE_EXTENSIONS }],
  });
  if (paths && paths.length > 0) {
    useOrganizeStore.getState().setInsertion({ kind: "pictures", paths });
  }
}
