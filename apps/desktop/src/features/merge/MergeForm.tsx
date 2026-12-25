import { open, save } from "@tauri-apps/plugin-dialog";
import { Plus } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { settleEdits } from "@/features/annotate/saveChanges";
import { mergeFiles } from "@/lib/ipc";
import { fileNameOf, siblingPath } from "@/lib/paths";
import { useDocumentsStore } from "@/stores/documents";
import { useJobsStore } from "@/stores/jobs";
import { mergeParts, useMergeStore } from "@/stores/merge";
import { MergeList } from "./MergeList";

export interface MergeFormProps {
  onClose: () => void;
}

/** The files to merge and where the result goes. */
export function MergeForm({ onClose }: MergeFormProps) {
  const { t } = useTranslation();
  const items = useMergeStore((s) => s.items);
  const add = useMergeStore((s) => s.add);
  const [bookmarks, setBookmarks] = useState(true);
  const running = useJobsStore((s) => s.running !== null);
  const run = useJobsStore((s) => s.run);
  const finish = useJobsStore((s) => s.finish);
  const openDocument = useDocumentsStore((s) => s.open);
  const ready = items.length > 0 && items.every((item) => item.state === "ready");
  // One picture can become a PDF; one PDF would only be a copy.
  const enough = items.length > 1 || items[0]?.isPicture === true;
  const pages = items.reduce((sum, item) => sum + item.pageCount, 0);

  const choose = async () => {
    const paths = await open({
      multiple: true,
      directory: false,
      filters: [{ name: t("merge.pdfOrPicture"), extensions: ["pdf", "png", "jpg", "jpeg"] }],
    });
    if (paths) add(paths);
  };

  const merge = async () => {
    const first = items[0];
    if (!first) return;
    const path = await save({
      defaultPath: siblingPath(first.path, `${t("merge.fileName")}.pdf`),
      filters: [{ name: t("edit.pdfFiles"), extensions: ["pdf"] }],
    });
    if (path === null) return;
    onClose();
    for (const { docId } of items) if (docId !== null) await settleEdits(docId);
    const done = await run(t("merge.running"), (job) =>
      mergeFiles(job, mergeParts(items, bookmarks), path),
    );
    if (!done) return;
    finish({
      ok: true,
      message: t("merge.done", { count: items.length, file: fileNameOf(path) }),
    });
    await openDocument(path);
  };

  return (
    <>
      <div className="flex min-h-0 flex-col gap-3 px-5 pb-4">
        <MergeList items={items} />
        <div className="flex items-center gap-4">
          <Button onClick={() => void choose()}>
            <Plus size={16} strokeWidth={1.75} aria-hidden />
            {t("merge.add")}
          </Button>
          <label className="flex cursor-pointer items-center gap-2 text-body">
            <input
              type="checkbox"
              checked={bookmarks}
              className="m-0 size-4 accent-brand"
              onChange={(e) => {
                setBookmarks(e.target.checked);
              }}
            />
            {t("merge.bookmarks")}
          </label>
          <span className="flex-1 text-right text-label text-ink-muted">
            {pages > 0 ? t("merge.total", { count: pages }) : null}
          </span>
        </div>
      </div>
      <div className="flex justify-end gap-2 border-t border-line px-5 py-3">
        <Button onClick={onClose}>{t("merge.cancel")}</Button>
        <Button
          variant="primary"
          disabled={!ready || !enough || running}
          onClick={() => void merge()}
        >
          {t("merge.merge")}
        </Button>
      </div>
    </>
  );
}
