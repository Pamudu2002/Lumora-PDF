import { open } from "@tauri-apps/plugin-dialog";
import { i18n } from "@/i18n";
import { useDocumentsStore } from "@/stores/documents";

/** Shows the native open dialog and opens the chosen PDF. Resolves to whether one was opened. */
export async function openFileDialog(): Promise<boolean> {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: i18n.t("edit.pdfFiles"), extensions: ["pdf"] }],
  });
  if (typeof path !== "string") return false;
  await useDocumentsStore.getState().open(path);
  // A protected file is open once its password was entered.
  return useDocumentsStore.getState().docs.some((doc) => doc.path === path);
}
