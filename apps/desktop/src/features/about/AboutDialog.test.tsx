import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { TooltipProvider } from "@radix-ui/react-tooltip";
import { settle } from "@/test/annotateScreen";
import { installTauriMocks } from "@/test/tauri";
import { useDialogStore } from "@/stores/dialogs";
import { AboutDialog } from "./AboutDialog";

const button = (name: string) => screen.getAllByRole("button", { name })[0] as HTMLElement;

async function openAbout() {
  installTauriMocks((cmd) => (cmd === "plugin:app|version" ? "1.2.3" : undefined));
  render(
    <TooltipProvider>
      <AboutDialog />
    </TooltipProvider>,
  );
  act(() => {
    useDialogStore.getState().show("about");
  });
  await settle();
}

beforeEach(() => {
  useDialogStore.setState({ open: null });
});
afterEach(() => {
  vi.unstubAllGlobals();
});

it("shows the version and what Lumora does with data", async () => {
  await openAbout();
  expect(await screen.findByText("Version 1.2.3")).toBeTruthy();
  fireEvent.click(button("Privacy"));
  expect(screen.getByRole("heading", { name: "Your files stay on this device" })).toBeTruthy();
  fireEvent.click(button("Back"));
  expect(await screen.findByText("Version 1.2.3")).toBeTruthy();
});

it("shows the licenses that ship with the app", async () => {
  const headers = { "Content-Type": "text/plain" };
  vi.stubGlobal("fetch", () => Promise.resolve(new Response("MIT License", { headers })));
  await openAbout();
  fireEvent.click(button("Licenses"));
  expect(await screen.findByText("MIT License")).toBeTruthy();
});

it("says so when a development build has no license texts", async () => {
  const headers = { "Content-Type": "text/html" };
  vi.stubGlobal("fetch", () => Promise.resolve(new Response("<html>", { headers })));
  await openAbout();
  fireEvent.click(button("Licenses"));
  expect(await screen.findByText(/aren't part of this development build/)).toBeTruthy();
});
