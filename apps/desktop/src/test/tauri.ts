import { mockConvertFileSrc, mockIPC, mockWindows } from "@tauri-apps/api/mocks";

interface EventPluginInternals {
  unregisterListener?: (event: string, eventId: number) => void;
}

/** Replies of commands that every document or the app itself asks for. */
const DEFAULT_REPLIES: Record<string, unknown> = {
  list_recoverable: [],
  get_annotations: [],
  get_comments: [],
  get_form: { fields: [], needsScripts: false, xfaOnly: false },
};

/**
 * Installs Tauri mocks for tests that run outside Tauri: the main window, Windows-style
 * `convertFileSrc`, events, and an IPC handler (a command it returns nothing for
 * gets an empty reply).
 */
export function installTauriMocks(
  handler: (cmd: string, args?: unknown) => unknown = () => undefined,
) {
  mockWindows("main");
  mockConvertFileSrc("windows");
  mockIPC((cmd, args) => handler(cmd, args) ?? DEFAULT_REPLIES[cmd], { shouldMockEvents: true });
  // The event mock has no unregisterListener, which `unlisten()` calls on unmount.
  const w = window as unknown as { __TAURI_EVENT_PLUGIN_INTERNALS__?: EventPluginInternals };
  w.__TAURI_EVENT_PLUGIN_INTERNALS__ ??= {};
  w.__TAURI_EVENT_PLUGIN_INTERNALS__.unregisterListener ??= () => undefined;
}
