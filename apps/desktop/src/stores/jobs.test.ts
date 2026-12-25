import { beforeEach, expect, it } from "vitest";
import { failWith, mockPagedDocument } from "@/test/pagesBackend";
import { extractPages } from "@/lib/ipc";
import { useJobsStore } from "./jobs";

const state = useJobsStore.getState;

beforeEach(() => {
  useJobsStore.setState({ running: null, outcome: null });
});

it("shows progress of the job that runs, and only that one", async () => {
  let finish: () => void = () => undefined;
  const done = state().run(
    "Merging files",
    () => new Promise<void>((resolve) => (finish = resolve)),
  );
  const id = state().running?.id ?? 0;
  expect(state().running?.progress).toBeNull();
  state().report(id + 1, 9, 10);
  expect(state().running?.progress).toBeNull();
  state().report(id, 1, 4);
  expect(state().running?.progress).toBe(0.25);

  expect(await state().run("Splitting", () => Promise.resolve())).toBeNull();
  expect(state().outcome?.ok).toBe(false);
  finish();
  expect(await done).not.toBeNull();
  expect(state().running).toBeNull();
});

it("says why a job failed, but not that it was cancelled", async () => {
  const backend = mockPagedDocument();
  const extract = () => state().run("Extracting", (id) => extractPages(id, 1, [0], "C:\\a.pdf"));
  backend.answer("extract_pages", failWith("cancelled"));
  expect(await extract()).toBeNull();
  expect(state().outcome).toBeNull();
  backend.answer("extract_pages", failWith("malformed"));
  expect(await extract()).toBeNull();
  expect(state().outcome?.message).toMatch(/damaged/);
});

it("asks the backend to stop", async () => {
  const backend = mockPagedDocument();
  void state().run("Merging files", () => new Promise<void>(() => undefined));
  state().cancel();
  expect(state().running?.cancelling).toBe(true);
  await Promise.resolve();
  expect(backend.lastArgs("cancel_job")).toEqual({ jobId: state().running?.id });
});
