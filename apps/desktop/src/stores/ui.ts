import { create } from "zustand";
import { persist } from "zustand/middleware";

export type SidebarTab = "thumbnails" | "outline" | "comments" | "search";

interface UiState {
  sidebarOpen: boolean;
  sidebarTab: SidebarTab;
  /** The properties panel on the right, shown while annotating. */
  propertiesOpen: boolean;
  /** Shows on the pages where form fields are. */
  highlightFields: boolean;
  /** True once the reader has closed the hint about form fields. */
  formHintSeen: boolean;
  toggleSidebar: () => void;
  toggleHighlightFields: () => void;
  hideFormHint: () => void;
  setPropertiesOpen: (open: boolean) => void;
  /** Opens the sidebar on a tab. */
  showSidebarTab: (tab: SidebarTab) => void;
}

/** Window layout state (sidebar). Remembered between sessions. */
export const useUiStore = create<UiState>()(
  persist(
    (set) => ({
      sidebarOpen: true,
      sidebarTab: "thumbnails",
      propertiesOpen: true,
      highlightFields: true,
      formHintSeen: false,
      toggleHighlightFields: () => {
        set((s) => ({ highlightFields: !s.highlightFields }));
      },
      hideFormHint: () => {
        set({ formHintSeen: true });
      },
      setPropertiesOpen: (open) => {
        set({ propertiesOpen: open });
      },
      toggleSidebar: () => {
        set((s) => ({ sidebarOpen: !s.sidebarOpen }));
      },
      showSidebarTab: (tab) => {
        set({ sidebarOpen: true, sidebarTab: tab });
      },
    }),
    { name: "lumora.ui", version: 1 },
  ),
);
