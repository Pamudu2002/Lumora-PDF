import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Select } from "@/components/ui/Select";
import { TextField } from "@/components/ui/TextField";
import { settleEdits } from "@/features/annotate/saveChanges";
import { splitDocument, type OpenDocument, type SplitBy, type SplitGroup } from "@/lib/ipc";
import { parsePageGroups } from "@/lib/pageRange";
import { baseName, fileNameOf } from "@/lib/paths";
import { useJobsStore } from "@/stores/jobs";
import { nameSplitFiles } from "./splitFiles";
import { useSplitPlan } from "./useSplitPlan";

type Mode = "pages" | "ranges" | "bookmarks" | "size";
const MODES: readonly Mode[] = ["pages", "ranges", "bookmarks", "size"];
/** Files listed before "and 5 more". */
const LISTED = 6;
const MEGABYTE = 1024 * 1024;

export interface SplitFormProps {
  doc: OpenDocument;
  onClose: () => void;
}

/** How to split, and the files that would make. */
export function SplitForm({ doc, onClose }: SplitFormProps) {
  const { t } = useTranslation();
  const { pageCount } = doc.info;
  const [mode, setMode] = useState<Mode>("pages");
  const [count, setCount] = useState("1");
  const [ranges, setRanges] = useState("");
  const [megabytes, setMegabytes] = useState("5");
  const run = useJobsStore((s) => s.run);
  const finish = useJobsStore((s) => s.finish);

  const by = splitBy(mode, count, megabytes);
  const planned = useSplitPlan(doc, by);
  const typed = mode === "ranges" ? parsePageGroups(ranges, pageCount) : null;
  const groups: SplitGroup[] | null =
    mode === "ranges" ? (typed ?? []).map((pages) => ({ pages, title: null })) : planned;
  const files = groups ? nameSplitFiles(groups, baseName(doc.fileName)) : [];
  // One file with every page would only be a copy.
  const isCopy = files.length === 1 && files[0]?.pages.length === pageCount;

  const start = async () => {
    const folder = await open({ directory: true, multiple: false });
    if (folder === null) return;
    onClose();
    await settleEdits(doc.id);
    const done = await run(t("split.running"), (job) => splitDocument(job, doc.id, files, folder));
    if (!done) return;
    const message = t("split.done", { count: done.result.length, folder: fileNameOf(folder) });
    finish({ ok: true, message });
  };

  return (
    <form
      className="flex min-h-0 flex-col"
      onSubmit={(e) => {
        e.preventDefault();
        if (files.length > 0 && !isCopy) void start();
      }}
    >
      <div className="flex min-h-0 flex-col gap-4 overflow-y-auto px-5 pb-4">
        <div className="flex flex-col gap-1.5">
          <span className="text-label font-medium text-ink-muted">{t("split.by")}</span>
          <Select
            label={t("split.by")}
            value={mode}
            className="h-control"
            options={MODES.map((value) => ({ value, label: t(`split.modes.${value}`) }))}
            onValueChange={setMode}
          />
        </div>
        {mode === "pages" ? (
          <TextField
            label={t("split.count")}
            inputMode="numeric"
            className="w-28 tabular-nums"
            value={count}
            onValueChange={setCount}
          />
        ) : null}
        {mode === "ranges" ? (
          <TextField
            label={t("split.ranges")}
            placeholder={t("split.rangesPlaceholder")}
            value={ranges}
            error={ranges !== "" && !typed ? t("split.rangesInvalid", { count: pageCount }) : null}
            onValueChange={setRanges}
          />
        ) : null}
        {mode === "size" ? (
          <TextField
            label={t("split.size")}
            hint={t("split.sizeHint")}
            inputMode="decimal"
            className="w-28 tabular-nums"
            value={megabytes}
            onValueChange={setMegabytes}
          />
        ) : null}
        <SplitResult
          working={groups === null}
          names={files.map((file) => file.name)}
          problem={
            mode === "bookmarks" && files.length === 0
              ? t("split.noBookmarks")
              : isCopy
                ? t("split.oneFile")
                : null
          }
        />
      </div>
      <div className="flex justify-end gap-2 border-t border-line px-5 py-3">
        <Button onClick={onClose}>{t("split.cancel")}</Button>
        <Button type="submit" variant="primary" disabled={files.length === 0 || isCopy}>
          {t("split.split")}
        </Button>
      </div>
    </form>
  );
}

function splitBy(mode: Mode, count: string, megabytes: string): SplitBy | null {
  if (mode === "bookmarks") return { type: "bookmarks" };
  if (mode === "pages") {
    const pages = Number(count);
    return Number.isInteger(pages) && pages >= 1 && pages <= 100_000
      ? { type: "pages", count: pages }
      : null;
  }
  if (mode === "size") {
    const bytes = Math.round(Number(megabytes.replace(",", ".")) * MEGABYTE);
    return bytes >= 1024 && bytes < 4096 * MEGABYTE ? { type: "size", maxBytes: bytes } : null;
  }
  return null;
}

interface SplitResultProps {
  working: boolean;
  names: readonly string[];
  problem: string | null;
}

function SplitResult({ working, names, problem }: SplitResultProps) {
  const { t } = useTranslation();
  if (working || problem) {
    return (
      <p role="status" className="m-0 text-body text-ink-muted">
        {working ? t("split.working") : problem}
      </p>
    );
  }
  if (names.length === 0) return null;
  return (
    <div role="status" className="flex flex-col gap-1">
      <span className="text-body font-semibold">{t("split.result", { count: names.length })}</span>
      <ul className="m-0 flex list-none flex-col gap-0.5 p-0 text-label text-ink-muted">
        {names.slice(0, LISTED).map((name, i) => (
          <li key={i} className="truncate">
            {name}.pdf
          </li>
        ))}
        {names.length > LISTED ? (
          <li>{t("split.more", { count: names.length - LISTED })}</li>
        ) : null}
      </ul>
    </div>
  );
}
