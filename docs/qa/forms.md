# Forms: checks by hand

Automated tests fill in, save and open forms again in Lumora, and check that PDFium draws the values.
They can't run Acrobat, so go through this list before a release and whenever
`crates/lumora-engine/src/edit/forms/` changes.

## Files

`pnpm build:e2e && pnpm test:e2e` leaves these in `tests/e2e/test-results/`, all saved by the app:

- `filled-application.pdf`: a permit application with every kind of field
- `filled-invoice.pdf`: an invoice whose totals Lumora worked out
- `designed-form.pdf`: a flat form with fields that Lumora found, and one that was drawn

Also fill in and save two or three real forms, for example a tax form and a visa application. Don't
add them to the repository unless their license allows it.

## Lumora to other programs

| Check | Acrobat Reader | Chrome | Edge |
|---|---|---|---|
| The files open without a repair or error message | | | |
| Every value is there, also before a field is clicked | | | |
| Text size, alignment and the boxes of the national ID match Lumora | | | |
| The date, phone number and amounts keep their format when they are changed | | | |
| Changing a quantity in the invoice updates the totals | | | |
| The radio buttons work as one group; the list keeps both selected days | | | |
| Fields that Lumora made can be filled in, and Tab goes through them in order | | | |
| Closing without a change doesn't ask to save | | | |

## Other programs to Lumora

- Fill in `tests/corpus/generated/application-form.pdf` in Acrobat, save it and open it in Lumora:
  the values are the same.
- Export FDF and XFDF from Acrobat and import them in Lumora, then the other way round.
- Edit an exported CSV file in Excel, then fill copies from it: names with accents stay right, and
  each copy opens in Acrobat.
- A signed form: filling in a field that the signature allows doesn't make Acrobat call it invalid.
- A form with its own scripts shows the notice; an XFA form says to use Acrobat.

## In Lumora

- Fill in a whole form with the keyboard only, then with a screen reader: each field says its name,
  whether it is required, and why a value doesn't fit.
- Find fields on a scan and on a form from a word processor: the fields sit on their lines and boxes.
- Draw, move, resize and rename fields, undo everything, redo everything.
- Fill 500 copies from a table and cancel halfway: the app stays quick, and finished copies are whole.
