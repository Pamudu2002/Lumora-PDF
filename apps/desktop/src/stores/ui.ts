import { create } from "zustand";
import { persist } from "zustand/middleware";

export type SidebarTab = "thumbnails" | "outline" | "comments" | "search";

interface UiState {
  sidebarOpen: boolean;
  sidebarTab: SidebarTab;
  /** The properties panel on the right, shown while annotating. */
  propertiesOpen: boolean;
  toggleSidebar: () => void;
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
