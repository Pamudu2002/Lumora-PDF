# Page tools: checks by hand

Automated tests cover the page tools in Lumora itself, and CI has qpdf check the files it writes. Go
through this list before a release and whenever `crates/lumora-engine/src/edit/` changes, with real
documents: one with bookmarks, one with a form, a scan, and one with landscape pages.

## Files open in other programs

Make each file, then open it in Acrobat Reader, Chrome and Edge. None may show an error or offer to
repair the file.

| File | Acrobat Reader | Chrome | Edge |
|---|---|---|---|
| Pages reordered, turned and deleted, then saved | | | |
| A blank page, pages of another PDF and a photo inserted | | | |
| Pages cropped; Acrobat's page size matches what Lumora shows | | | |
| 20 files with about 1,000 pages merged: finished in under 10 s, bookmarks lead to the right pages | | | |
| Two copies of the same form merged: filling in one doesn't change the other | | | |
| Split by bookmarks: file names and pages match | | | |
| A scan compressed with each preset: text stays readable, colors stay right | | | |

## In Lumora

- Drag pages near the top and bottom edge of a long document: it scrolls, and the line shows where
  they go.
- Drop several PDFs from File Explorer on the home screen: the merge window opens with all of them.
- Cancel a large merge halfway: no file is left behind.
- Do ten different page changes, undo all of them, redo all of them: pages, bookmarks and comments
  are as before.
- Ctrl+K: every command does what its name says, with and without an open document.

## Installer

On a clean Windows 11 machine:

- Install and answer **Yes** to opening PDF files: "Open with" in File Explorer lists Lumora PDF.
- Uninstall, install again and answer **No**: it isn't listed, and PDFs still open in the app that
  opened them before.
- Install a newer version over it: it doesn't ask again and keeps the answer.
- Uninstall: no `Lumora` entry is left under "Open with", and other PDF apps still work.
- A signed build shows no "unknown publisher" warning.
