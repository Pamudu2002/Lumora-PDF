import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "@/app/App";
import { useDialogStore } from "@/stores/dialogs";
import { useDocumentsStore } from "@/stores/documents";
import { installTauriMocks } from "@/test/tauri";

const printers = [
  { name: "Microsoft Print to PDF", isDefault: false },
  { name: "Canon G2010 series", isDefault: true },
];

/** A three-page document; print_pages answers `outcome` and records each job. */
function mockBackend(outcome = "printed") {
  const jobs: unknown[] = [];
  installTauriMocks((cmd, args) => {
    if (cmd === "list_printers") return printers;
    if (cmd === "print_pages") {
      jobs.push((args as { job: unknown }).job);
      return outcome;
    }
    if (cmd === "open_document") {
      return {
        document: {
          id: 4,
          path: "C:\\docs\\print.pdf",
          fileName: "print.pdf",
          info: {
            pageCount: 3,
            title: null,
            author: null,
            isEncrypted: false,
            hasForms: false,
            pdfVersion: "1.7",
          },
          pageSizes: Array.from({ length: 3 }, () => ({ widthPt: 612, heightPt: 792 })),
          revision: 0,
        },
        view: { page: 0, zoom: null, zoomMode: null },
      };
    }
    return undefined;
  });
  return jobs;
}

const printImages = () => [...document.querySelectorAll<HTMLImageElement>("#lumora-print img")];

async function openPrintWindow() {
  render(<App />);
  await act(() => useDocumentsStore.getState().open("C:\\docs\\print.pdf"));
  fireEvent.keyDown(document.body, { key: "p", ctrlKey: true });
  const dialog = screen.getByRole("dialog", { name: "Print" });
  // Printers load asynchronously; the default one is chosen.
  await vi.waitFor(() => {
    expect(within(dialog).getByLabelText<HTMLSelectElement>("Printer").value).toBe(
      "Canon G2010 series",
    );
  });
  return dialog;
}

afterEach(() => {
  useDialogStore.setState({ open: null });
  useDocumentsStore.setState({ docs: [], activeId: null });
  vi.restoreAllMocks();
});

describe("PrintDialog", () => {
  it("prints straight to the chosen printer with the chosen settings", async () => {
    const jobs = mockBackend();
    const systemPrint = vi.spyOn(window, "print").mockImplementation(() => undefined);
    const dialog = await openPrintWindow();
    expect(
      within(dialog).getByRole("option", { name: "Canon G2010 series (default)" }),
    ).toBeDefined();

    fireEvent.change(within(dialog).getByLabelText("Copies"), { target: { value: "2" } });
    fireEvent.click(within(dialog).getByRole("radio", { name: "Landscape" }));
    fireEvent.click(within(dialog).getByRole("radio", { name: "Odd pages only" }));
    fireEvent.change(within(dialog).getByLabelText("Color"), { target: { value: "bw" } });
    fireEvent.change(within(dialog).getByLabelText("Print on both sides"), {
      target: { value: "longEdge" },
    });
    // Pages 1 and 3, two copies, both sides: 2 sheets.
    expect(within(dialog).getByText("Total: 2 sheets of paper")).toBeDefined();
    expect(within(dialog).getByRole("img", { name: "Page 1" }).className).toContain("grayscale");

    fireEvent.click(within(dialog).getByRole("button", { name: "Print" }));
    expect(within(dialog).getByText("Preparing page 1 of 2…")).toBeDefined();
    await vi.waitFor(() => {
      expect(printImages()).toHaveLength(2);
    });
    expect(printImages().map((img) => img.getAttribute("src"))).toEqual([
      expect.stringContaining("print/4/0/"),
      expect.stringContaining("print/4/2/"),
    ]);
    for (const img of printImages()) fireEvent.load(img);

    await vi.waitFor(() => {
      expect(jobs).toEqual([
        {
          printer: "Canon G2010 series",
          copies: 2,
          landscape: true,
          color: false,
          duplex: "longEdge",
        },
      ]);
    });
    await vi.waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(systemPrint).not.toHaveBeenCalled();
    expect(printImages()).toEqual([]);
  });

  it("says when the printer isn't available and lets the user try again", async () => {
    mockBackend("printerUnavailable");
    const dialog = await openPrintWindow();
    fireEvent.click(within(dialog).getByRole("radio", { name: "Current page (1)" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Print" }));
    await vi.waitFor(() => {
      expect(printImages()).toHaveLength(1);
    });
    for (const img of printImages()) fireEvent.load(img);
    expect(await within(dialog).findByRole("alert")).toHaveProperty(
      "textContent",
      "The printer isn't available. Check that it's on and connected, or choose another printer.",
    );
    expect(screen.getByRole("dialog", { name: "Print" })).toBeDefined();
    expect(within(dialog).getByRole("button", { name: "Print" })).toHaveProperty("disabled", false);
  });

  it("checks the page range, and can use the system print dialog instead", async () => {
    const jobs = mockBackend();
    const systemPrint = vi.spyOn(window, "print").mockImplementation(() => undefined);
    const dialog = await openPrintWindow();
    const range = within(dialog).getByRole("textbox", { name: "Pages to print" });
    fireEvent.change(range, { target: { value: "2-9" } });
    expect(within(dialog).getByText("No pages selected")).toBeDefined();
    fireEvent.click(within(dialog).getByRole("button", { name: "Print" }));
    expect(within(dialog).getByRole("alert").textContent).toContain("from 1 to 3");

    fireEvent.change(range, { target: { value: "3, 2" } });
    fireEvent.click(within(dialog).getByRole("button", { name: "Print using system dialog" }));
    await vi.waitFor(() => {
      expect(printImages()).toHaveLength(2);
    });
    for (const img of printImages()) fireEvent.load(img);
    await vi.waitFor(() => {
      expect(systemPrint).toHaveBeenCalledTimes(1);
    });
    act(() => {
      window.dispatchEvent(new Event("afterprint"));
    });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(jobs).toEqual([]);
  });

  it("stops and explains when a page can't be rendered", async () => {
    const jobs = mockBackend();
    const dialog = await openPrintWindow();
    fireEvent.click(within(dialog).getByRole("radio", { name: "Current page (1)" }));
    fireEvent.click(within(dialog).getByRole("button", { name: "Print" }));
    await vi.waitFor(() => {
      expect(printImages()).toHaveLength(1);
    });
    const [img] = printImages();
    if (!img) throw new Error("no print image");
    fireEvent.error(img);
    expect(
      within(dialog).getByText("Lumora couldn't prepare page 1 for printing. Try again."),
    ).toBeDefined();
    expect(jobs).toEqual([]);
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(printImages()).toEqual([]);
  });

  it("keeps the browser from printing the app on the home screen", () => {
    render(<App />);
    const event = new KeyboardEvent("keydown", { key: "p", ctrlKey: true, cancelable: true });
    window.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
