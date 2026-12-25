import { act, fireEvent, render, screen } from "@testing-library/react";
import { App } from "@/app/App";
import { useDocumentsStore } from "@/stores/documents";
import { useFormsStore } from "@/stores/forms";
import { useUiStore } from "@/stores/ui";
import { settle } from "./annotateScreen";
import { resetOrganizing } from "./organizeScreen";

/** Starts each test with no documents, and with the hints and tools of a first launch. */
export function resetForms() {
  resetOrganizing();
  useUiStore.setState({ highlightFields: true, formHintSeen: false });
  useFormsStore.setState({
    forms: {},
    revisions: {},
    pending: {},
    rejected: {},
    active: null,
    focusRequest: null,
    noticesSeen: {},
    designing: false,
    tool: null,
    group: null,
    selected: null,
    moving: null,
  });
}

/** Opens the mocked form in the Forms group. It is shown at 1 px per point. */
export async function openForm(): Promise<void> {
  render(<App />);
  await act(() => useDocumentsStore.getState().open("C:\\files\\form.pdf"));
  fireEvent.click(await screen.findByRole("tab", { name: "Forms" }));
  await settle();
}

/** Picks an item of a toolbar menu. */
export async function pickFromMenu(menu: string, item: string): Promise<void> {
  fireEvent.keyDown(screen.getByRole("button", { name: menu }), { key: "Enter" });
  fireEvent.click(await screen.findByRole("menuitem", { name: item }));
  await settle();
}
