import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { IpcError, discardRecoverable, listRecoverable, type RecoverableDocument } from "@/lib/ipc";
import { recoverDocument } from "./recoverDocument";

/** Offers the changes that were never saved because Lumora ended unexpectedly. */
export function RecoveryDialog() {
  const { t, i18n } = useTranslation();
  const [files, setFiles] = useState<RecoverableDocument[]>([]);
  const [problems, setProblems] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    listRecoverable()
      .then((found) => {
        if (!cancelled) setFiles(found);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const forget = (id: string) => {
    setFiles((before) => before.filter((f) => f.id !== id));
  };
  const recover = async (chosen: RecoverableDocument[]) => {
    // Out of the way of a password prompt.
    setBusy(true);
    for (const file of chosen) {
      try {
        await recoverDocument(file);
        forget(file.id);
      } catch (error) {
        const changed = error instanceof IpcError && error.kind === "changedOnDisk";
        const problem = t(changed ? "recovery.changed" : "recovery.failed");
        setProblems((before) => ({ ...before, [file.id]: problem }));
      }
    }
    setBusy(false);
  };
  const discard = async (id: string) => {
    await discardRecoverable(id).catch(() => undefined);
    forget(id);
  };
  const time = (seconds: number) =>
    new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" }).format(
      seconds * 1000,
    );
  const later = () => {
    setFiles([]);
  };

  return (
    <Dialog
      open={files.length > 0 && !busy}
      onOpenChange={(open) => {
        if (!open) later();
      }}
      title={t("recovery.title")}
      description={t("recovery.body")}
      size="lg"
      footer={
        <>
          <Button onClick={later}>{t("recovery.later")}</Button>
          <Button variant="primary" onClick={() => void recover(files)}>
            {t("recovery.recoverAll", { count: files.length })}
          </Button>
        </>
      }
    >
      <ul className="m-0 flex list-none flex-col gap-3 p-0">
        {files.map((file) => (
          <li key={file.id} className="flex items-center gap-2">
            <div className="flex min-w-0 flex-1 flex-col">
              <span className="truncate text-body text-ink" title={file.path}>
                {file.fileName}
              </span>
              <span className="text-label text-ink-muted">
                {t("recovery.savedAt", { time: time(file.savedAt) })}
              </span>
              {problems[file.id] ? (
                <span role="alert" className="text-label text-danger">
                  {problems[file.id]}
                </span>
              ) : null}
            </div>
            {/* First, so the dialog opens with the focus on it and not on Discard. */}
            <Button
              size="sm"
              aria-label={t("recovery.recoverFile", { name: file.fileName })}
              onClick={() => void recover([file])}
            >
              {t("recovery.recover")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              aria-label={t("recovery.discardFile", { name: file.fileName })}
              onClick={() => void discard(file.id)}
            >
              {t("recovery.discard")}
            </Button>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
