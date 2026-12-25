import { save } from "@tauri-apps/plugin-dialog";
import { i18n } from "@/i18n";
import { useAnnotateStore } from "@/stores/annotate";
import { useDocumentsStore } from "@/stores/documents";
import { finishTyping, unfinishedEdits } from "@/stores/editQueue";
import { useFormsStore } from "@/stores/forms";

/** Hands everything that is still being typed or moved to the document, and waits for it. */
export async function settleEdits(docId: number): Promise<void> {
  finishTyping();
  void useAnnotateStore.getState().finishNudge();
  void useFormsStore.getState().finishNudge();
  for (let left = unfinishedEdits(docId); left; left = unfinishedEdits(docId)) await left;
}

/** Saves a document, with what is being typed. */
export async function saveChanges(docId: number): Promise<void> {
  await settleEdits(docId);
  const { dirty, save: saveDocument } = useDocumentsStore.getState();
  if (dirty[docId]) await saveDocument(docId);
}

/** Asks for a file name and saves the document there. */
export async function saveChangesAs(docId: number): Promise<void> {
  await settleEdits(docId);
  const { docs, saveAs } = useDocumentsStore.getState();
  const doc = docs.find((d) => d.id === docId);
  if (!doc) return;
  const path = await save({
    defaultPath: doc.path,
    filters: [{ name: i18n.t("edit.pdfFiles"), extensions: ["pdf"] }],
  });
  if (path !== null) await saveAs(docId, path);
}
