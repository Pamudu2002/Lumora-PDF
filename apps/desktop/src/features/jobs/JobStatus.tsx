import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { Notice } from "@/components/ui/Notice";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { useDialogStore } from "@/stores/dialogs";
import { useDocumentsStore } from "@/stores/documents";
import { useJobsStore } from "@/stores/jobs";
import { useJobEvents } from "./useJobEvents";

/** Progress of a merge, split or extraction in the corner of the window, then how it ended. */
export function JobStatus() {
  const { t } = useTranslation();
  useJobEvents();
  const running = useJobsStore((s) => s.running);
  const outcome = useJobsStore((s) => s.outcome);
  const cancel = useJobsStore((s) => s.cancel);
  const dismiss = useJobsStore((s) => s.dismiss);
  const open = useDocumentsStore((s) => s.open);
  // The compress dialog shows its progress itself.
  const compressing = useDialogStore((s) => s.open === "compress");

  if (running && !compressing) {
    return (
      <section
        aria-label={t("jobs.status")}
        className="fixed right-4 bottom-24 z-30 flex w-80 flex-col gap-2 rounded-lg border border-line bg-surface-raised p-3 text-body text-ink shadow-popover"
      >
        <div className="flex items-center gap-2">
          <span role="status" className="min-w-0 flex-1 truncate font-medium">
            {running.cancelling
              ? t("jobs.cancelling")
              : t("jobs.working", { label: running.label })}
          </span>
          <Button size="sm" variant="ghost" disabled={running.cancelling} onClick={cancel}>
            {t("jobs.cancel")}
          </Button>
        </div>
        <ProgressBar label={running.label} value={running.progress} />
      </section>
    );
  }
  if (!outcome) return null;
  const { ok, message, path } = outcome;
  return (
    <div className="fixed right-4 bottom-24 z-30 w-96 max-w-[calc(100vw-32px)] rounded-lg bg-surface-raised shadow-popover">
      <Notice
        tone={ok ? "success" : "danger"}
        action={
          <span className="flex flex-none gap-1">
            {path === undefined ? null : (
              <Button
                size="sm"
                onClick={() => {
                  dismiss();
                  void open(path);
                }}
              >
                {t("jobs.openFile")}
              </Button>
            )}
            <Button size="sm" variant="ghost" onClick={dismiss}>
              {t("jobs.dismiss")}
            </Button>
          </span>
        }
      >
        <span className="break-words">{message}</span>
      </Notice>
    </div>
  );
}
