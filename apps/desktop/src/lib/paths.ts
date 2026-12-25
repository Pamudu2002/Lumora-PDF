// File paths as the system writes them, with either kind of slash.

/** The name of a file, with its extension. */
export function fileNameOf(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** A file name without its extension. */
export function baseName(fileName: string): string {
  return fileName.replace(/\.[^.\\/]+$/, "");
}

/** The path of a file called `fileName` in the same folder as `path`. */
export function siblingPath(path: string, fileName: string): string {
  return path.slice(0, path.length - fileNameOf(path).length) + fileName;
}
