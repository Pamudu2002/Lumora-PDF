import { open } from "@tauri-apps/plugin-dialog";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Notice } from "@/components/ui/Notice";
import { Select } from "@/components/ui/Select";
import { settleEdits } from "@/features/annotate/saveChanges";
import { fillFromTable, inspectFormTable, type OpenDocument, type TableSummary } from "@/lib/ipc";
import { baseName, fileNameOf } from "@/lib/paths";
import { useFormsStore } from "@/stores/forms";
import { useJobsStore } from "@/stores/jobs";

/** Column names listed before "and 5 more". */
const LISTED = 5;

export interface FillCopiesFormProps {
  doc: OpenDocument;
  onClose: () => void;
}

/** Which table, how its columns match the form, and what to call the copies. */
export function FillCopiesForm({ doc, onClose }: FillCopiesFormProps) {
  const { t } = useTranslation();
  const id = useId();
  const form = useFormsStore((s) => s.forms[doc.id]);
  const run = useJobsStore((s) => s.run);
  const finish = useJobsStore((s) => s.finish);
  const [table, setTable] = useState<{ path: string; summary: TableSummary } | null>(null);
  const [unreadable, setUnreadable] = useState(false);
  const [nameColumn, setNameColumn] = useState("");

  const choose = async () => {
    const path = await open({
      multiple: false,
      directory: false,
      filters: [{ name: t("forms.formats.csv"), extensions: ["csv"] }],
    });
    if (typeof path !== "string") return;
    setNameColumn("");
    try {
      setTable({ path, summary: await inspectFormTable(path) });
      setUnreadable(false);
    } catch {
      setTable(null);
      setUnreadable(true);
    }
  };

  const names = new Set(form?.fields.map((f) => f.name));
  const { columns = [], rowCount = 0, sample = [] } = table?.summary ?? {};
  const unknown = columns.filter((column) => !names.has(column));
  const ready = table !== null && rowCount > 0 && unknown.length < columns.length;
  const example = nameColumn === "" ? "" : (sample[0]?.[Number(nameColumn)] ?? "").trim();

  const start = async () => {
    if (!table) return;
    const folder = await open({ directory: true, multiple: false });
    if (folder === null) return;
    onClose();
    await settleEdits(doc.id);
    const copies = {
      table: table.path,
      folder,
      name: baseName(doc.fileName),
      nameColumn: nameColumn === "" ? null : Number(nameColumn),
    };
    const done = await run(t("fillCopies.running"), (job) => fillFromTable(job, doc.id, copies));
    if (!done) return;
    const { length } = done.result;
    const message = t("fillCopies.done", { count: length, folder: fileNameOf(folder) });
    finish({ ok: true, message });
  };

  return (
    <form
      className="flex min-h-0 flex-col"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready) void start();
      }}
    >
      <div className="flex min-h-0 flex-col gap-4 overflow-y-auto px-5 pb-4">
        <div className="flex items-center gap-3">
          <Button onClick={() => void choose()}>{t("fillCopies.choose")}</Button>
          <span className="min-w-0 truncate text-body text-ink-muted" title={table?.path}>
            {table ? fileNameOf(table.path) : t("fillCopies.noTable")}
          </span>
        </div>
        {unreadable ? <Notice tone="danger">{t("fillCopies.unreadable")}</Notice> : null}
        {table ? (
          <>
            <p role="status" className="m-0 text-body font-semibold">
              {t("fillCopies.count", { count: rowCount })}
            </p>
            {unknown.length > 0 ? (
              <Notice tone="warning">
                {unknown.length === columns.length
                  ? t("fillCopies.noMatch")
                  : t("fillCopies.unmatched", {
                      count: unknown.length,
                      columns: unknown.slice(0, LISTED).join(", "),
                    })}
              </Notice>
            ) : null}
            <label className="flex flex-col gap-1.5" htmlFor={id}>
              <span className="text-label font-medium text-ink-muted">{t("fillCopies.name")}</span>
              <Select
                id={id}
                className="h-control"
                value={nameColumn}
                options={[
                  {
                    value: "",
                    label: t("fillCopies.numbered", { name: baseName(doc.fileName) }),
                  },
                  ...columns.map((label, i) => ({ value: String(i), label })),
                ]}
                onValueChange={setNameColumn}
              />
              {example ? (
                <span className="text-caption text-ink-muted">
                  {t("fillCopies.example", { name: example })}
                </span>
              ) : null}
            </label>
          </>
        ) : null}
      </div>
      <div className="flex justify-end gap-2 border-t border-line px-5 py-3">
        <Button onClick={onClose}>{t("split.cancel")}</Button>
        <Button type="submit" variant="primary" disabled={!ready}>
          {t("fillCopies.start")}
        </Button>
      </div>
    </form>
  );
}
