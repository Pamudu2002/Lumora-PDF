import { i18n } from "@/i18n";
import { IpcError, type EngineErrorKind } from "@/lib/ipc";

/** Error kinds with their own message when opening a file; anything else gets the fallback. */
const OPEN_ERROR_KINDS = [
  "malformed",
  "fileNotFound",
  "io",
  "passwordRequired",
  "wrongPassword",
  "unsupportedSecurity",
  "libraryLoad",
] as const satisfies readonly EngineErrorKind[];

type OpenErrorKind = (typeof OPEN_ERROR_KINDS)[number];

function isOpenErrorKind(kind: EngineErrorKind): kind is OpenErrorKind {
  return (OPEN_ERROR_KINDS as readonly EngineErrorKind[]).includes(kind);
}

/** A friendly message for an error thrown while opening a file (brand voice: what happened, what to do). */
export function openErrorMessage(error: unknown): string {
  if (error instanceof IpcError && isOpenErrorKind(error.kind)) {
    return i18n.t(`errors.${error.kind}`);
  }
  return i18n.t("errors.fallback");
}

/** Error kinds with their own message when changing or saving a document. */
const EDIT_ERROR_KINDS = [
  "notEditable",
  "changedOnDisk",
  "save",
] as const satisfies readonly EngineErrorKind[];

/** A friendly message for an error thrown while changing or saving a document. */
export function editErrorMessage(error: unknown): string {
  const kind = error instanceof IpcError ? error.kind : null;
  const known = EDIT_ERROR_KINDS.find((k) => k === kind);
  return known ? i18n.t(`editErrors.${known}`) : i18n.t("editErrors.fallback");
}

/** Error kinds with their own message when making new files. */
const JOB_ERROR_KINDS = [
  "malformed",
  "fileNotFound",
  "passwordRequired",
  "wrongPassword",
  "unsupportedSecurity",
  "notEditable",
  "changedOnDisk",
  "save",
] as const satisfies readonly EngineErrorKind[];

/** A friendly message for an error thrown while merging, splitting, extracting or compressing. */
export function jobErrorMessage(error: unknown): string {
  const kind = error instanceof IpcError ? error.kind : null;
  const known = JOB_ERROR_KINDS.find((k) => k === kind);
  return known ? i18n.t(`jobs.errors.${known}`) : i18n.t("jobs.errors.fallback");
}
