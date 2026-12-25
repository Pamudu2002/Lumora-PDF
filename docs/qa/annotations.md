# Annotations: checks in other PDF programs

Automated tests check that Lumora writes and reads every annotation type and that PDFium draws the
saved file as expected. They can't run Acrobat, Chrome or Edge, so go through this list by hand
before a release and whenever `crates/lumora-engine/src/edit/` changes.

## Make the test file

`pnpm build:e2e && pnpm test:e2e` leaves `tests/e2e/test-results/every-annotation.pdf`: a page with
a rectangle, ellipse, line, arrow, polygon, connected lines, drawing, note, text box and stamp, saved
by the app. Open it in Lumora, add the rest, and save:

- a highlight, underline, strike-out and squiggly underline, one of them over two lines
- a picture stamp (a PNG with transparent parts)
- a shape with a fill and 50% opacity
- a reply to the note, then set the note to Accepted
- a highlight on a page that the file itself rotates (`tests/corpus/generated/` has some)

## Lumora to other programs

| Check | Acrobat Reader | Chrome | Edge |
|---|---|---|---|
| The file opens without a repair or error message | | | |
| Highlights let the text show through; lines sit under or through the text | | | |
| Shapes, arrow heads, drawings and stamps look as they do in Lumora | | | |
| Fill, line width and opacity match | | | |
| The text box has the same font, line breaks and alignment | | | |
| The note's icon is in the right place, and its text opens | | | |
| Annotations on the rotated page are the right way up | | | |
| The picture stamp keeps its transparent parts | | | |
| The Comments list shows author, text, reply and the Accepted status | | n/a | n/a |
| Moving an annotation and saving works; Lumora then shows the change | | | |
| Printing with comments prints every annotation | | | |

## Acrobat to Lumora

Make each type in Acrobat, save, and open the file in Lumora.

| Type | Looks right | Can be moved, recolored and deleted |
|---|---|---|
| Highlight, underline, strike-out | | recolor and delete only |
| Sticky note, with a reply and a status | | |
| Text box | | |
| Pencil drawing | | |
| Rectangle, oval, line, arrow, polygon, connected lines | | |
| Stamp (Lumora doesn't recolor other programs' stamps) | | |

Then export the comments as XFDF from Acrobat and import them into a clean copy of the file in
Lumora, and the other way round.

## Results

| Date | Lumora | Acrobat Reader | Chrome | Edge | Result |
|---|---|---|---|---|---|
| | | | | | Not done yet |
