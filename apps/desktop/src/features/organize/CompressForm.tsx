import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { RadioList } from "@/components/ui/RadioList";
import { settleEdits } from "@/features/annotate/saveChanges";
import { jobErrorMessage } from "@/lib/errors";
import {
  compressDocument,
  discardCompressed,
  saveCompressed,
  type CompressPreset,
  type Compressed,
  type OpenDocument,
} from "@/lib/ipc";
import { baseName, fileNameOf, siblingPath } from "@/lib/paths";
import { useJobsStore } from "@/stores/jobs";
import { CompressResult } from "./CompressResult";

const PRESETS: readonly CompressPreset[] = ["highQuality", "balanced", "smallest"];

export interface CompressFormProps {
  doc: OpenDocument;
  onClose: () => void;
}

/** Picks a preset, compresses, then offers to save the copy. */
export function CompressForm({ doc, onClose }: CompressFormProps) {
  const { t } = useTranslation();
  const [preset, setPreset] = useState<CompressPreset>("balanced");
  const [result, setResult] = useState<Compressed | null>(null);
  const [started, setStarted] = useState(false);
  const running = useJobsStore((s) => s.running);
  const run = useJobsStore((s) => s.run);
  const cancel = useJobsStore((s) => s.cancel);
  const finish = useJobsStore((s) => s.finish);

  // Closing the dialog stops the work and drops a copy that wasn't saved.
  useEffect(
    () => () => {
      void discardCompressed(doc.id).catch(() => undefined);
    },
    [doc.id],
  );
  useEffect(
    () => () => {
      if (started) useJobsStore.getState().cancel();
    },
    [started],
  );

  const start = async () => {
    setStarted(true);
    await settleEdits(doc.id);
    const done = await run(t("compress.running"), (job) => compressDocument(job, doc.id, preset));
    setStarted(false);
    if (done) setResult(done.result);
  };

  const keep = async () => {
    const name = t("compress.fileName", { name: baseName(doc.fileName) });
    const path = await save({
      defaultPath: siblingPath(doc.path, `${name}.pdf`),
      filters: [{ name: t("edit.pdfFiles"), extensions: ["pdf"] }],
    });
    if (path === null) return;
    try {
      await saveCompressed(doc.id, path);
      finish({ ok: true, message: t("compress.done", { file: fileNameOf(path) }), path });
    } catch (error) {
      finish({ ok: false, message: jobErrorMessage(error) });
    }
    onClose();
  };

  const smaller = result !== null && result.after < result.before;
  return (
    <>
      <div className="flex min-h-0 flex-col gap-4 overflow-y-auto px-5 pb-4">
        {started ? (
          <div className="flex flex-col gap-2 py-6">
            <p role="status" className="m-0 text-body">
              {t("jobs.working", { label: t("compress.running") })}
            </p>
            <ProgressBar label={t("compress.running")} value={running?.progress ?? null} />
          </div>
        ) : result ? (
          <CompressResult result={result} />
        ) : (
          <>
            <RadioList
              label={t("compress.preset")}
              value={preset}
              options={PRESETS.map((value) => ({
                value,
                label: t(`compress.presets.${value}`),
                hint: t(`compress.hints.${value}`),
              }))}
              onValueChange={setPreset}
            />
            <p className="m-0 text-label text-ink-muted">{t("compress.signed")}</p>
          </>
        )}
      </div>
      <div className="flex justify-end gap-2 border-t border-line px-5 py-3">
        {result ? (
          <Button
            onClick={() => {
              setResult(null);
            }}
          >
            {t("compress.back")}
          </Button>
        ) : (
          <Button onClick={started ? cancel : onClose}>{t("compress.cancel")}</Button>
        )}
        {result ? (
          <Button variant="primary" disabled={!smaller} onClick={() => void keep()}>
            {t("compress.save")}
          </Button>
        ) : (
          <Button variant="primary" disabled={running !== null} onClick={() => void start()}>
            {t("compress.compress")}
          </Button>
        )}
      </div>
    </>
  );
}
