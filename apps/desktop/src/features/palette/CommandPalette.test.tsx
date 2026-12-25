import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { App } from "@/app/App";
import { settle } from "@/test/annotateScreen";
import { cell, openOrganizing, resetOrganizing, selectedPages } from "@/test/organizeScreen";
import { mockPagedDocument } from "@/test/pagesBackend";

const toggle = () => fireEvent.keyDown(window, { key: "k", ctrlKey: true });
const field = () => screen.getByRole("combobox", { name: "Search commands" });
const type = (value: string) => fireEvent.change(field(), { target: { value } });
const labels = () =>
  [...screen.getByRole("listbox", { name: "Matching commands" }).children].map(
    (row) => row.firstElementChild?.textContent,
  );

beforeEach(resetOrganizing);

it("opens and closes with Ctrl+K and lists only what works without a document", () => {
  mockPagedDocument();
  render(<App />);
  toggle();
  expect(labels()).toContain("Merge files");
  expect(labels()).not.toContain("Split document");
  toggle();
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("finds a command and runs it with Enter", async () => {
  mockPagedDocument();
  await openOrganizing();
  toggle();
  type("split");
  expect(labels()).toEqual(["Split document"]);
  fireEvent.keyDown(field(), { key: "Enter" });
  await settle();
  expect(screen.getByRole("dialog", { name: "Split document" })).toBeTruthy();
  // Another dialog is open, so the palette stays away.
  toggle();
  expect(screen.getByRole("dialog", { name: "Split document" })).toBeTruthy();
});

it("moves through the list with the arrow keys", async () => {
  mockPagedDocument();
  await openOrganizing();
  toggle();
  type("rotate");
  const active = () =>
    document.getElementById(field().getAttribute("aria-activedescendant") ?? "")?.textContent;
  const first = active();
  fireEvent.keyDown(field(), { key: "ArrowDown" });
  expect(active()).not.toBe(first);
  fireEvent.keyDown(field(), { key: "ArrowUp" });
  expect(active()).toBe(first);
});

it("offers page commands once pages are selected", async () => {
  const backend = mockPagedDocument();
  await openOrganizing();
  toggle();
  type("delete selected");
  expect(screen.getByRole("status").textContent).toBe("No commands match.");
  toggle();
  fireEvent.pointerDown(cell(2), { button: 0, pointerId: 1 });
  fireEvent.pointerUp(cell(2), { button: 0, pointerId: 1 });
  expect(selectedPages()).toEqual([2]);
  toggle();
  type("delete selected");
  fireEvent.click(screen.getByRole("option", { name: /Delete selected pages/ }));
  await waitFor(() => {
    expect(backend.pages()).toEqual(["1", "3", "4", "5", "6"]);
  });
});
