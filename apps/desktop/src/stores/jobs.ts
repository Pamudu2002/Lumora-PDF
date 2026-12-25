import { create } from "zustand";
import { i18n } from "@/i18n";
import { jobErrorMessage } from "@/lib/errors";
import { IpcError, cancelJob } from "@/lib/ipc";

/** Long work on files that is running, such as a merge. */
export interface RunningJob {
  id: number;
  /** What it does, e.g. "Merging files". */
  label: string;
  /** From 0 to 1; null until it is known. */
  progress: number | null;
  cancelling: boolean;
}

/** How a job ended, shown until dismissed. */
export interface JobOutcome {
  ok: boolean;
  message: string;
  /** A file it made, which can be opened. */
  path?: string;
}

interface JobsState {
  /** One at a time: each may need all of the disk and processor. */
  running: RunningJob | null;
  outcome: JobOutcome | null;
  /**
   * Runs `work` with a job number and shows its progress. Resolves to its result, or to null when
   * it failed (which is shown), was cancelled, or another job is still running.
   */
  run: <T>(label: string, work: (jobId: number) => Promise<T>) => Promise<{ result: T } | null>;
  cancel: () => void;
  report: (jobId: number, done: number, total: number) => void;
  finish: (outcome: JobOutcome) => void;
  dismiss: () => void;
}

let lastId = 0;

/** Merges, splits and other work on files. */
export const useJobsStore = create<JobsState>()((set, get) => ({
  running: null,
  outcome: null,

  run: async (label, work) => {
    if (get().running) {
      set({ outcome: { ok: false, message: i18n.t("jobs.busy") } });
      return null;
    }
    lastId += 1;
    const id = lastId;
    set({ running: { id, label, progress: null, cancelling: false }, outcome: null });
    try {
      return { result: await work(id) };
    } catch (error) {
      if (!(error instanceof IpcError && error.kind === "cancelled")) {
        set({ outcome: { ok: false, message: jobErrorMessage(error) } });
      }
      return null;
    } finally {
      set({ running: null });
    }
  },

  cancel: () => {
    const { running } = get();
    if (!running) return;
    set({ running: { ...running, cancelling: true } });
    void cancelJob(running.id).catch(() => undefined);
  },

  report: (jobId, done, total) => {
    const { running } = get();
    if (running?.id !== jobId || total <= 0) return;
    set({ running: { ...running, progress: Math.min(1, done / total) } });
  },

  finish: (outcome) => {
    set({ outcome });
  },

  dismiss: () => {
    set({ outcome: null });
  },
}));
