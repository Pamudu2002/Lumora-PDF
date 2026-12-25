import { useEffect } from "react";
import { onJobProgress } from "@/lib/ipc";
import { useJobsStore } from "@/stores/jobs";

/** Passes the progress of jobs to the store. */
export function useJobEvents() {
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    onJobProgress(({ jobId, done, total }) => {
      useJobsStore.getState().report(jobId, done, total);
    })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);
}
