import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/Button";
import { SegmentedControl } from "@/components/ui/SegmentedControl";
import { cn } from "@/lib/cn";
import { listPrinters, printPages, type OpenDocument, type PrinterInfo } from "@/lib/ipc";
import { useDocView } from "@/stores/viewer";
import { selectPages, sheetCount, type PageChoice } from "./printImages";
import { PrintPages } from "./PrintPages";
import { PrintPreview } from "./PrintPreview";

type Duplex = "oneSided" | "longEdge" | "shortEdge";

/**
 * A print run: the pages, their 300 dpi images loading in the print-only container, and where
 * the run goes once they are ready — straight to the printer, or the system print dialog.
 */
interface Run {
  pages: number[];
  loaded: number;
  failedPage: number | null;
  via: "printer" | "system";
}

const FIELD =
  "h-control rounded-md border border-line-strong bg-surface px-2 text-body text-ink outline-none focus:border-focus disabled:opacity-45";

export interface PrintFormProps {
  doc: OpenDocument;
  onClose: () => void;
}

/** Lumora's print window: printer and job settings on the left, a preview on the right. */
export function PrintForm({ doc, onClose }: PrintFormProps) {
  const { t } = useTranslation();
  const { currentPage } = useDocView(doc.id);
  const id = useId();
  const pageCount = doc.info.pageCount;
  const firstSize = doc.pageSizes[currentPage] ?? doc.pageSizes[0];

  const [printers, setPrinters] = useState<PrinterInfo[] | null>(null);
  const [printer, setPrinter] = useState("");
  const [copies, setCopies] = useState(1);
  const [landscape, setLandscape] = useState(
    firstSize ? firstSize.widthPt > firstSize.heightPt : false,
  );
  const [choice, setChoice] = useState<PageChoice>("all");
  const [rangeText, setRangeText] = useState("");
  const [rangeError, setRangeError] = useState(false);
  const [color, setColor] = useState(true);
  const [duplex, setDuplex] = useState<Duplex>("oneSided");
  const [run, setRun] = useState<Run | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    listPrinters()
      .then((list) => {
        if (cancelled) return;
        setPrinters(list);
        setPrinter((current) => current || (list.find((p) => p.isDefault) ?? list[0])?.name || "");
      })
      .catch(() => {
        if (!cancelled) setPrinters([]);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const pages = selectPages(choice, pageCount, currentPage, rangeText);
  const busy = run !== null && run.failedPage === null;

  // All page images are ready: print them.
  const ready = run !== null && run.failedPage === null && run.loaded >= run.pages.length;
  const via = run?.via;
  useEffect(() => {
    if (!ready) return undefined;
    if (via === "system") {
      const finish = () => {
        setRun(null);
        onClose();
      };
      window.addEventListener("afterprint", finish, { once: true });
      // Let the last image paint before printing.
      const timer = setTimeout(() => {
        window.print();
      }, 50);
      return () => {
        clearTimeout(timer);
        window.removeEventListener("afterprint", finish);
      };
    }
    let cancelled = false;
    const timer = setTimeout(() => {
      printPages({ printer, copies, landscape, color, duplex })
        .then((outcome) => {
          if (cancelled) return;
          if (outcome === "printed") {
            setRun(null);
            onClose();
            return;
          }
          setRun(null);
          setProblem(
            outcome === "printerUnavailable"
              ? t("print.printerUnavailable")
              : t("print.printFailed"),
          );
        })
        .catch(() => {
          if (cancelled) return;
          setRun(null);
          setProblem(t("print.printFailed"));
        });
    }, 50);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
    // The settings are fixed while a run is in progress (the form is disabled).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ready, via]);

  const start = (target: Run["via"]) => {
    if (!pages || pages.length === 0) {
      setRangeError(true);
      return;
    }
    setRangeError(false);
    setProblem(null);
    setRun({ pages, loaded: 0, failedPage: null, via: target });
  };

  const pageOptions: { value: PageChoice; label: string }[] = [
    { value: "all", label: t("print.all", { count: pageCount }) },
    { value: "current", label: t("print.current", { page: currentPage + 1 }) },
    { value: "odd", label: t("print.odd") },
    { value: "even", label: t("print.even") },
  ];

  // Every image is ready and the job is on its way to the printer.
  const sending = ready && via === "printer";
  let status: string | null = null;
  if (run?.failedPage !== null && run?.failedPage !== undefined) {
    status = t("print.failed", { page: run.failedPage + 1 });
  } else if (sending) {
    status = t("print.sending");
  } else if (run) {
    status = t("print.preparing", {
      done: Math.min(run.loaded + 1, run.pages.length),
      total: run.pages.length,
    });
  }

  return (
    <>
      <div className="grid h-[min(560px,calc(100vh-200px))] min-h-0 grid-cols-[300px_1fr] border-t border-line">
        <fieldset
          disabled={busy}
          className="m-0 flex min-h-0 min-w-0 flex-col gap-4 overflow-y-auto border-0 border-r border-line p-5"
        >
          <div className="flex flex-col gap-1.5">
            <label htmlFor={`${id}-printer`} className="text-label font-medium text-ink">
              {t("print.printer")}
            </label>
            <select
              id={`${id}-printer`}
              value={printer}
              disabled={!printers || printers.length === 0}
              className={cn(FIELD, "w-full")}
              onChange={(e) => {
                setPrinter(e.target.value);
                setProblem(null);
              }}
            >
              {printers === null ? <option value="">{t("print.findingPrinters")}</option> : null}
              {printers?.length === 0 ? <option value="">{t("print.noPrinters")}</option> : null}
              {printers?.map((p) => (
                <option key={p.name} value={p.name}>
                  {p.isDefault ? t("print.defaultPrinter", { name: p.name }) : p.name}
                </option>
              ))}
            </select>
          </div>

          <div className="flex flex-col gap-1.5">
            <label htmlFor={`${id}-copies`} className="text-label font-medium text-ink">
              {t("print.copies")}
            </label>
            <input
              id={`${id}-copies`}
              type="number"
              min={1}
              max={999}
              value={copies}
              className={cn(FIELD, "w-24 px-3")}
              onChange={(e) => {
                const n = Math.round(Number(e.target.value));
                setCopies(Number.isFinite(n) ? Math.min(Math.max(n, 1), 999) : 1);
              }}
            />
          </div>

          <div className="flex flex-col gap-1.5">
            <span className="text-label font-medium text-ink">{t("print.layout")}</span>
            <SegmentedControl<"portrait" | "landscape">
              label={t("print.layout")}
              value={landscape ? "landscape" : "portrait"}
              options={[
                { value: "portrait", label: t("print.portrait") },
                { value: "landscape", label: t("print.landscape") },
              ]}
              onValueChange={(v) => {
                setLandscape(v === "landscape");
              }}
            />
          </div>

          <fieldset className="m-0 flex flex-col gap-2 border-0 p-0">
            <legend className="mb-1.5 p-0 text-label font-medium text-ink">
              {t("print.pages")}
            </legend>
            {pageOptions.map((option) => (
              <label
                key={option.value}
                className="flex cursor-pointer items-center gap-2 text-body"
              >
                <input
                  type="radio"
                  name={`${id}-pages`}
                  checked={choice === option.value}
                  className="accent-brand"
                  onChange={() => {
                    setChoice(option.value);
                    setRangeError(false);
                  }}
                />
                {option.label}
              </label>
            ))}
            <div className="flex items-center gap-2">
              <input
                type="radio"
                name={`${id}-pages`}
                aria-label={t("print.range")}
                checked={choice === "range"}
                className="accent-brand"
                onChange={() => {
                  setChoice("range");
                }}
              />
              <input
                type="text"
                aria-label={t("print.rangeLabel")}
                placeholder={t("print.rangePlaceholder")}
                value={rangeText}
                aria-invalid={rangeError}
                aria-describedby={rangeError ? `${id}-error` : undefined}
                className={cn(FIELD, "w-full px-3 aria-invalid:border-danger")}
                onFocus={() => {
                  setChoice("range");
                }}
                onChange={(e) => {
                  setRangeText(e.target.value);
                  setChoice("range");
                  setRangeError(false);
                }}
                onKeyDown={(e) => {
                  if (e.key === "Enter") start("printer");
                }}
              />
            </div>
            {rangeError ? (
              <p id={`${id}-error`} role="alert" className="m-0 text-label text-danger">
                {t("print.rangeInvalid", { count: pageCount })}
              </p>
            ) : null}
          </fieldset>

          <div className="flex flex-col gap-1.5">
            <label htmlFor={`${id}-color`} className="text-label font-medium text-ink">
              {t("print.color")}
            </label>
            <select
              id={`${id}-color`}
              value={color ? "color" : "bw"}
              className={cn(FIELD, "w-full")}
              onChange={(e) => {
                setColor(e.target.value === "color");
              }}
            >
              <option value="color">{t("print.colorColor")}</option>
              <option value="bw">{t("print.colorBlackWhite")}</option>
            </select>
          </div>

          <div className="flex flex-col gap-1.5">
            <label htmlFor={`${id}-duplex`} className="text-label font-medium text-ink">
              {t("print.bothSides")}
            </label>
            <select
              id={`${id}-duplex`}
              value={duplex}
              className={cn(FIELD, "w-full")}
              onChange={(e) => {
                const value = e.target.value;
                if (value === "oneSided" || value === "longEdge" || value === "shortEdge") {
                  setDuplex(value);
                }
              }}
            >
              <option value="oneSided">{t("print.oneSided")}</option>
              <option value="longEdge">{t("print.longEdge")}</option>
              <option value="shortEdge">{t("print.shortEdge")}</option>
            </select>
          </div>
        </fieldset>

        <PrintPreview doc={doc} pages={pages} landscape={landscape} color={color} />
      </div>

      <div className="flex items-center gap-3 border-t border-line px-5 py-3">
        <div className="min-w-0 flex-1" aria-live="polite">
          {problem ? (
            <p role="alert" className="m-0 text-label text-danger">
              {problem}
            </p>
          ) : status ? (
            <div className="flex flex-col gap-1">
              <p
                className={cn(
                  "m-0 text-label",
                  run?.failedPage !== null ? "text-danger" : "text-ink-muted",
                )}
              >
                {status}
              </p>
              {run && run.failedPage === null && !sending ? (
                <div className="h-1 w-48 overflow-hidden rounded-pill bg-surface-sunken">
                  <div
                    className="h-full bg-brand transition-[width] duration-[120ms]"
                    style={{ width: `${(run.loaded / run.pages.length) * 100}%` }}
                  />
                </div>
              ) : null}
            </div>
          ) : pages && pages.length > 0 ? (
            <p className="m-0 text-label text-ink-muted">
              {t("print.sheets", {
                count: sheetCount(pages.length, copies, duplex !== "oneSided"),
              })}
            </p>
          ) : null}
        </div>
        <Button
          variant="ghost"
          disabled={busy || pageCount === 0}
          onClick={() => {
            start("system");
          }}
        >
          {t("print.systemDialog")}
        </Button>
        <Button
          onClick={() => {
            setRun(null);
            onClose();
          }}
        >
          {t("print.cancel")}
        </Button>
        <Button
          variant="primary"
          disabled={busy || !printer || pageCount === 0}
          onClick={() => {
            start("printer");
          }}
        >
          {t("print.print")}
        </Button>
      </div>

      {run ? (
        <PrintPages
          doc={doc}
          pages={run.pages}
          loaded={run.loaded}
          onLoad={() => {
            setRun((r) => (r ? { ...r, loaded: r.loaded + 1 } : r));
          }}
          onError={(page) => {
            setRun((r) => (r ? { ...r, failedPage: page } : r));
          }}
        />
      ) : null}
    </>
  );
}
