import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "@/app/App";
import { resetAnnotating, settle } from "@/test/annotateScreen";
import { RECOVERABLE, mockAnnotatedDocument } from "@/test/annotationBackend";
import { useDocumentsStore } from "@/stores/documents";

const dialog = () => screen.findByRole("dialog", { name: "Recover unsaved changes?" });
const gone = () => {
  expect(screen.queryByRole("dialog", { name: "Recover unsaved changes?" })).toBeNull();
};

describe("recovering unsaved changes", () => {
  beforeEach(resetAnnotating);

  it("isn't offered when there is nothing to recover", async () => {
    mockAnnotatedDocument();
    render(<App />);
    await settle();
    gone();
  });

  it("opens the file and puts its changes back", async () => {
    const backend = mockAnnotatedDocument();
    backend.answer("list_recoverable", [RECOVERABLE]);
    render(<App />);
    await dialog();
    const recover = screen.getByRole("button", { name: "Recover notes.pdf" });
    // Pressing Enter by reflex must not throw the changes away.
    expect(document.activeElement).toBe(recover);
    fireEvent.click(recover);
    await settle();
    expect(backend.lastArgs("recover_changes")).toEqual({ id: "1-1", docId: 1 });
    expect(screen.getByRole("img", { name: "Unsaved changes" })).toBeDefined();
    gone();
  });

  it("asks for a password first when the file needs one", async () => {
    const backend = mockAnnotatedDocument();
    backend.answer("list_recoverable", [RECOVERABLE]);
    backend.fail("open_document", "passwordRequired");
    render(<App />);
    await dialog();
    fireEvent.click(screen.getByRole("button", { name: "Recover changes" }));
    await screen.findByRole("alertdialog", { name: "Enter the password" });
    gone();
    // Giving up on the password brings the choice back.
    useDocumentsStore.getState().cancelPassword();
    await dialog();
    expect(screen.getByText(/couldn't bring these changes back/)).toBeDefined();
  });

  it("explains when the file has changed, and discards on request", async () => {
    const backend = mockAnnotatedDocument();
    backend.answer("list_recoverable", [RECOVERABLE]);
    backend.fail("recover_changes", "changedOnDisk");
    render(<App />);
    await dialog();
    fireEvent.click(screen.getByRole("button", { name: "Recover notes.pdf" }));
    expect(await screen.findByText(/This file has changed since/)).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Discard changes to notes.pdf" }));
    await settle();
    expect(backend.lastArgs("discard_recoverable")).toEqual({ id: "1-1" });
    gone();
  });
});
