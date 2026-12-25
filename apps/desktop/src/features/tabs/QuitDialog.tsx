import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ConfirmDialog } from "@/components/ui/ConfirmDialog";
import { settleEdits } from "@/features/annotate/saveChanges";
import { useDocumentsStore } from "@/stores/documents";

function unsavedDocs() {
  const { docs, dirty } = useDocumentsStore.getState();
  return docs.filter((d) => dirty[d.id]);
}

/** Stops the window from closing while documents have unsaved changes, and asks what to do. */
export function QuitDialog() {
  const { t } = useTranslation();
  const [unsaved, setUnsaved] = useState<string[]>([]);

  useEffect(() => {
    const unlisten = getCurrentWindow().onCloseRequested(async (event) => {
      // A comment that is still being typed counts as a change.
      for (const doc of useDocumentsStore.getState().docs) await settleEdits(doc.id);
      const names = unsavedDocs().map((d) => d.fileName);
      if (names.length === 0) return;
      event.preventDefault();
      setUnsaved(names);
    });
    return () => {
      void unlisten.then((stop) => {
        stop();
      });
    };
  }, []);

  const saveAll = async () => {
    setUnsaved([]);
    // One at a time: the first failure keeps the window open and shows why.
    for (const doc of unsavedDocs()) {
      if (!(await useDocumentsStore.getState().save(doc.id))) return;
    }
    await getCurrentWindow().destroy();
  };

  return (
    <ConfirmDialog
      open={unsaved.length > 0}
      title={t("quit.title")}
      confirmLabel={t("quit.confirm")}
      cancelLabel={t("quit.cancel")}
      saferLabel={t("quit.saveAll")}
      onConfirm={() => void getCurrentWindow().destroy()}
      onSafer={() => void saveAll()}
      onCancel={() => {
        setUnsaved([]);
      }}
    >
      <p className="m-0">{t("quit.body", { count: unsaved.length, names: unsaved.join(", ") })}</p>
    </ConfirmDialog>
  );
}
