import { act, fireEvent, render, screen } from "@testing-library/react";
import { App } from "@/app/App";
import { useDialogStore } from "@/stores/dialogs";
import { useDocumentsStore } from "@/stores/documents";
import { useJobsStore } from "@/stores/jobs";
import { useMergeStore } from "@/stores/merge";
import { DEFAULT_THUMBNAIL_STEP, useOrganizeStore } from "@/stores/organize";
import { resetAnnotating, settle } from "./annotateScreen";

/** Starts each test with no documents, nothing selected and no dialogs or jobs. */
export function resetOrganizing() {
  resetAnnotating();
  useOrganizeStore.setState({
    selections: {},
    thumbnailStep: DEFAULT_THUMBNAIL_STEP,
    insertion: null,
  });
  useDialogStore.setState({ open: null });
  useJobsStore.setState({ running: null, outcome: null });
  useMergeStore.setState({ items: [] });
}

/** Opens the mocked document in the page grid. */
export async function openOrganizing(): Promise<void> {
  render(<App />);
  await act(() => useDocumentsStore.getState().open("C:\\files\\report.pdf"));
  fireEvent.click(await screen.findByRole("tab", { name: "Organize" }));
  await screen.findByRole("listbox", { name: "Pages" });
  await settle();
}

export const cell = (page: number) => screen.getByRole("option", { name: `Page ${page}` });

/** Pages that are selected, counting from 1. */
export const selectedPages = () =>
  screen
    .queryAllByRole("option", { selected: true })
    .map((option) => Number(option.getAttribute("aria-posinset")));
