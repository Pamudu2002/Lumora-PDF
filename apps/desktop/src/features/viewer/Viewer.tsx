import { useEffect } from "react";
import { AnnotateToolbar } from "@/features/annotate/AnnotateToolbar";
import { PropertiesPanel } from "@/features/annotate/PropertiesPanel";
import { useAnnotateShortcuts } from "@/features/annotate/useAnnotateShortcuts";
import { FieldPanel } from "@/features/forms/FieldPanel";
import { FillCopiesDialog } from "@/features/forms/FillCopiesDialog";
import { FormNotices } from "@/features/forms/FormNotices";
import { FormsToolbar } from "@/features/forms/FormsToolbar";
import { useDesignKeys } from "@/features/forms/useDesignKeys";
import { useFieldKeys } from "@/features/forms/useFieldKeys";
import { useForm } from "@/features/forms/useForm";
import { OrganizeToolbar } from "@/features/organize/OrganizeToolbar";
import { OrganizeView } from "@/features/organize/OrganizeView";
import { PrintDialog } from "@/features/print/PrintDialog";
import { Sidebar } from "@/features/sidebar/Sidebar";
import type { OpenDocument } from "@/lib/ipc";
import { useAnnotateStore } from "@/stores/annotate";
import { rememberView, useDocumentsStore } from "@/stores/documents";
import { useDialogStore } from "@/stores/dialogs";
import { useDesigning } from "@/stores/forms";
import { useSearchStore } from "@/stores/search";
import { useSettingsStore } from "@/stores/settings";
import { useUiStore } from "@/stores/ui";
import { DEFAULT_VIEW, useDocView, useViewerStore } from "@/stores/viewer";
import { DocumentView } from "./DocumentView";
import { ExternalLinkDialog } from "./ExternalLinkDialog";
import { FindBar } from "./FindBar";
import { PropertiesDialog } from "./PropertiesDialog";
import { isWidgetKeyTarget } from "./focus";
import { stepPage } from "./layout";
import { MainToolbar } from "./MainToolbar";
import { ViewToolbar } from "./ViewToolbar";
import { ZoomBar } from "./ZoomBar";

export interface ViewerProps {
  doc: OpenDocument;
}

/** The document screen: toolbars, sidebar, canvas with pages and the floating zoom bar. */
export function Viewer({ doc }: ViewerProps) {
  const init = useViewerStore((s) => s.init);
  const sidebarOpen = useUiStore((s) => s.sidebarOpen);
  useEffect(() => {
    init(doc.id);
  }, [doc.id, init]);
  useViewerShortcuts(doc.id);
  useForm(doc);
  useFieldKeys(doc.id);
  useDesignKeys(doc.id);
  const designing = useDesigning();
  // Before the page keys, so arrow keys move the selected annotation instead of turning pages.
  useAnnotateShortcuts(doc.id);
  usePageKeys(doc.id, doc.info.pageCount);
  useFind(doc.id);
  useRememberView(doc);
  const group = useAnnotateStore((s) => s.group);
  const propertiesOpen = useUiStore((s) => s.propertiesOpen);
  const findOpen = useSearchStore((s) => s.findOpen);
  const pageDarkMode = useSettingsStore((s) => s.pageDarkMode);

  return (
    <div className="flex h-full flex-col">
      <MainToolbar doc={doc} />
      {group === "annotate" ? <AnnotateToolbar docId={doc.id} /> : null}
      {group === "organize" ? <OrganizeToolbar doc={doc} /> : null}
      {group === "forms" ? <FormsToolbar doc={doc} /> : null}
      {group === "view" ? <ViewToolbar docId={doc.id} /> : null}
      <div className="relative flex min-h-0 flex-1">
        {group === "organize" ? (
          <OrganizeView doc={doc} />
        ) : (
          <>
            {sidebarOpen ? <Sidebar doc={doc} /> : null}
            <main className="flex min-w-0 flex-1 flex-col">
              {group === "annotate" ? null : <FormNotices docId={doc.id} />}
              <div className="relative min-h-0 flex-1">
                <DocumentView doc={doc} dark={pageDarkMode} />
                <ZoomBar docId={doc.id} pageCount={doc.info.pageCount} />
                {findOpen ? <FindBar docId={doc.id} /> : null}
                <ExternalLinkDialog />
              </div>
            </main>
          </>
        )}
        <PrintDialog doc={doc} />
        <PropertiesDialog doc={doc} />
        <FillCopiesDialog doc={doc} />
        {designing && propertiesOpen ? <FieldPanel docId={doc.id} /> : null}
        {group === "annotate" && propertiesOpen ? <PropertiesPanel docId={doc.id} /> : null}
      </div>
    </div>
  );
}

/** Ctrl+= / Ctrl++ zoom in, Ctrl+- zoom out, Ctrl+0 actual size, Ctrl+1 fit page, Ctrl+2 fit
 * width, Ctrl+Shift+= / Ctrl+Shift+- rotate the view, Ctrl+W close, Ctrl+D document properties, F4 sidebar. */
function useViewerShortcuts(docId: number) {
  const zoomStep = useViewerStore((s) => s.zoomStep);
  const setZoom = useViewerStore((s) => s.setZoom);
  const setZoomMode = useViewerStore((s) => s.setZoomMode);
  const rotate = useViewerStore((s) => s.rotate);
  const close = useDocumentsStore((s) => s.close);
  const toggleSidebar = useUiStore((s) => s.toggleSidebar);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "F4" && !e.ctrlKey && !e.altKey && !e.metaKey) {
        e.preventDefault();
        toggleSidebar();
        return;
      }
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      // Ctrl+Shift+= / Ctrl+Shift+- rotate the view (as in other PDF readers).
      if (e.shiftKey && (e.code === "Equal" || e.code === "Minus")) {
        e.preventDefault();
        rotate(docId, e.code === "Equal" ? 1 : -1);
        return;
      }
      const actions: Record<string, () => void> = {
        "=": () => {
          zoomStep(docId, 1);
        },
        "+": () => {
          zoomStep(docId, 1);
        },
        "-": () => {
          zoomStep(docId, -1);
        },
        "0": () => {
          setZoom(docId, 1);
        },
        "1": () => {
          setZoomMode(docId, "fitPage");
        },
        "2": () => {
          setZoomMode(docId, "fitWidth");
        },
        w: () => void close(docId),
        d: () => {
          useDialogStore.getState().show("properties");
        },
      };
      const action = actions[e.key.toLowerCase()];
      if (action) {
        e.preventDefault();
        action();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [docId, zoomStep, setZoom, setZoomMode, rotate, close, toggleSidebar]);
}

/**
 * Page navigation keys: PageUp / PageDown go to the previous / next page (a spread in two-page
 * layouts), Home / End to the first / last page. In single-page and two-page layouts the left
 * and right arrows turn pages too. Keys typed into fields, menus and lists are left alone.
 */
function usePageKeys(docId: number, pageCount: number) {
  const goToPage = useViewerStore((s) => s.goToPage);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.altKey || e.shiftKey || e.metaKey || pageCount === 0) return;
      // The page grid has its own use for these keys.
      if (useAnnotateStore.getState().group === "organize") return;
      if (e.defaultPrevented || isWidgetKeyTarget(e.target)) return;
      const view = useViewerStore.getState().views[docId] ?? DEFAULT_VIEW;
      const step = (dir: 1 | -1) =>
        stepPage(pageCount, view.layout, view.coverPage, view.currentPage, dir);
      const paged = view.layout !== "continuous";
      let target: number | null = null;
      if (e.key === "Home") target = 0;
      else if (e.key === "End") target = pageCount - 1;
      else if (e.ctrlKey) return;
      else if (e.key === "PageDown" || (paged && e.key === "ArrowRight")) target = step(1);
      else if (e.key === "PageUp" || (paged && e.key === "ArrowLeft")) target = step(-1);
      if (target === null) return;
      e.preventDefault();
      if (target !== view.currentPage || e.key === "Home" || e.key === "End") {
        goToPage(docId, target);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [docId, pageCount, goToPage]);
}

/**
 * Find: Ctrl+F opens the find bar, F3 / Shift+F3 go to the next / previous match, and the view
 * scrolls to each match as it becomes current. The search is cleared when the document closes.
 */
function useFind(docId: number) {
  const openFind = useSearchStore((s) => s.openFind);
  const step = useSearchStore((s) => s.step);
  const goToPage = useViewerStore((s) => s.goToPage);
  const activeNonce = useSearchStore((s) => s.searches[docId]?.activeNonce ?? 0);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "f") {
        e.preventDefault();
        openFind();
      } else if (e.key === "F3" && !e.ctrlKey && !e.altKey && !e.metaKey) {
        e.preventDefault();
        const page = useViewerStore.getState().views[docId]?.currentPage ?? 0;
        if (useSearchStore.getState().searches[docId]) step(docId, e.shiftKey ? -1 : 1, page);
        else openFind();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
    };
  }, [docId, openFind, step]);

  // Finding shows the pages; the page grid hides them.
  const findOpen = useSearchStore((s) => s.findOpen);
  const organizing = useAnnotateStore((s) => s.group === "organize");
  useEffect(() => {
    if (findOpen) {
      const { group, setGroup } = useAnnotateStore.getState();
      if (group === "organize") setGroup("view");
    }
  }, [findOpen]);
  useEffect(() => {
    if (organizing) useSearchStore.getState().closeFind(docId);
  }, [organizing, docId]);

  useEffect(() => {
    const hit = useSearchStore.getState().searches[docId]?.active;
    const rect = hit?.rects[0];
    if (!hit || activeNonce === 0) return;
    goToPage(
      docId,
      hit.page,
      rect ? { x: rect.x + rect.width / 2, y: rect.y, ifHidden: true } : undefined,
    );
  }, [docId, activeNonce, goToPage]);
}

/** How long the page and zoom must stay put before they are saved for next time. */
const REMEMBER_DELAY_MS = 1000;

/** Saves the page and zoom shortly after they change, so the file reopens where it was left. */
function useRememberView(doc: OpenDocument) {
  const { currentPage, zoom, zoomMode } = useDocView(doc.id);
  useEffect(() => {
    const timer = setTimeout(() => {
      rememberView(doc);
    }, REMEMBER_DELAY_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [doc, currentPage, zoom, zoomMode]);
}
