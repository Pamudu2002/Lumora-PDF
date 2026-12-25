import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { App } from "@/app/App";
import { settle } from "@/test/annotateScreen";
import { resetOrganizing } from "@/test/organizeScreen";
import { failWith, mockPagedDocument } from "@/test/pagesBackend";
import { startMerge } from "./startMerge";

const names = () =>
  screen.getAllByRole("listitem").map((row) => /\w+\.(pdf|png)/.exec(row.textContent)?.[0]);
const mergeButton = () => screen.getByRole("button", { name: "Merge files" });

beforeEach(resetOrganizing);

async function openMerge(paths: string[]) {
  render(<App />);
  act(() => {
    startMerge(paths);
  });
  await settle();
}

it("merges files in the order they are put in and opens the result", async () => {
  const backend = mockPagedDocument();
  backend.answer("plugin:dialog|save", "C:\\files\\Merged.pdf");
  await openMerge(["C:\\files\\a.pdf", "C:\\files\\b.pdf", "C:\\files\\c.png", "C:\\x.txt"]);
  expect(names()).toEqual(["a.pdf", "b.pdf", "c.png"]);
  expect(screen.getByText("9 pages in total")).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Move c.png up" }));
  fireEvent.click(screen.getByRole("button", { name: "Remove a.pdf" }));
  expect(names()).toEqual(["c.png", "b.pdf"]);
  fireEvent.click(mergeButton());
  await settle();
  expect(backend.lastArgs("merge_files")).toMatchObject({
    target: "C:\\files\\Merged.pdf",
    parts: [
      { source: { type: "file", path: "C:\\files\\c.png", password: null }, bookmark: "c" },
      { source: { type: "file", path: "C:\\files\\b.pdf", password: null }, bookmark: "b" },
    ],
  });
  expect(backend.lastArgs("open_document")).toMatchObject({ path: "C:\\files\\Merged.pdf" });
  expect(screen.getByText("2 files merged into Merged.pdf.")).toBeTruthy();
});

it("asks for the password of a protected file", async () => {
  const backend = mockPagedDocument();
  const denied = failWith("passwordRequired");
  const wrong = failWith("wrongPassword");
  backend.answer(
    "inspect_file",
    ({ path, password }: { path: string; password: string | null }) => {
      if (path.endsWith("a.pdf") || password === "right") return { pageCount: 1, isPicture: false };
      return password === null ? denied() : wrong();
    },
  );
  await openMerge(["C:\\a.pdf", "C:\\locked.pdf"]);
  expect(mergeButton().hasAttribute("disabled")).toBe(true);
  const unlock = async (password: string) => {
    fireEvent.change(screen.getByLabelText("Password for locked.pdf"), {
      target: { value: password },
    });
    fireEvent.click(screen.getByRole("button", { name: "Unlock" }));
    await settle();
  };
  await unlock("nope");
  expect(screen.getByText("That password is incorrect.")).toBeTruthy();
  await unlock("right");
  expect(mergeButton().hasAttribute("disabled")).toBe(false);
});

it("needs two PDFs, and files it can read", async () => {
  const backend = mockPagedDocument();
  await openMerge(["C:\\a.pdf"]);
  expect(mergeButton().hasAttribute("disabled")).toBe(true);
  backend.answer("inspect_file", failWith("malformed"));
  act(() => {
    startMerge(["C:\\a.pdf", "C:\\b.pdf"]);
  });
  await settle();
  expect(screen.getAllByText("Lumora can't read this file")).toHaveLength(2);
  expect(mergeButton().hasAttribute("disabled")).toBe(true);
});
