// The forms of the generated corpus: a government-style application, an invoice that calculates,
// and a form without fields. Used by generate-corpus.mjs.

const INK = "0.12 0.14 0.2";
const esc = (s) => s.replace(/([\\()])/g, "\\$1");
const at = (size, x, y, s, font = "F1") =>
  `BT /${font} ${size} Tf ${INK} rg ${x} ${y} Td (${esc(s)}) Tj ET\n`;
const box = (x, y, w, h) => `0.45 0.5 0.6 RG 0.75 w ${x} ${y} ${w} ${h} re S\n`;
const shade = (x, y, w, h) => `0.9 0.93 0.97 rg ${x} ${y} ${w} ${h} re f\n`;
const line = (x0, y0, x1, y1) => `0.45 0.5 0.6 RG 0.75 w ${x0} ${y0} m ${x1} ${y1} l S\n`;

const FLAG = {
  readOnly: 1,
  required: 1 << 1,
  multiline: 1 << 12,
  noToggleToOff: 1 << 14,
  radio: 1 << 15,
  combo: 1 << 17,
  edit: 1 << 18,
  multiSelect: 1 << 21,
  comb: 1 << 24,
};

/** Collects the pages, fields and scripts of one form. */
class FormDoc {
  constructor(Builder, title, pages) {
    this.pdf = new Builder();
    this.catalog = this.pdf.ref();
    this.tree = this.pdf.ref();
    this.fonts = {
      Helv: this.pdf.add(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
      ),
      HeBo: this.pdf.add(
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
      ),
    };
    this.info = this.pdf.add(`<< /Title (${title}) /Producer (Lumora corpus generator) >>`);
    this.pages = pages.map((page) => ({ ...page, ref: this.pdf.ref(), annots: [] }));
    this.fields = [];
    this.order = [];
  }

  widget(page, [x, y, w, h], entries, parent) {
    const up = parent ? ` /Parent ${parent} 0 R` : "";
    const ref = this.pdf.add(
      `<< /Type /Annot /Subtype /Widget /F 4 /P ${this.pages[page].ref} 0 R /Rect [${x} ${y} ${x + w} ${y + h}]${up} ${entries} >>`,
    );
    this.pages[page].annots.push(ref);
    return ref;
  }

  script(key, code, inStream = false) {
    const js = inStream ? `${this.pdf.stream("", code)} 0 R` : `(${esc(code)})`;
    return `/${key} << /S /JavaScript /JS ${js} >>`;
  }

  /** A text, combo or list field that is its own widget. */
  field(page, rect, name, { type = "Tx", flags = 0, extra = "", scripts = "", parent } = {}) {
    const actions = scripts ? ` /AA << ${scripts} >>` : "";
    const ref = this.widget(
      page,
      rect,
      `/FT /${type} /T (${name}) /Ff ${flags} /DA (/Helv 0 Tf 0 g)${actions} ${extra}`,
      parent,
    );
    if (!parent) this.fields.push(ref);
    return ref;
  }

  /** The two looks of a button, as other programs draw them. */
  looks(state, size, round) {
    const c = size / 2;
    const r = c - 0.75;
    const k = r * 0.5523;
    const outline = round
      ? `${c + r} ${c} m ${c + r} ${c + k} ${c + k} ${c + r} ${c} ${c + r} c ${c - k} ${c + r} ${c - r} ${c + k} ${c - r} ${c} c ${c - r} ${c - k} ${c - k} ${c - r} ${c} ${c - r} c ${c + k} ${c - r} ${c + r} ${c - k} ${c + r} ${c} c s\n`
      : `0.5 0.5 ${size - 1} ${size - 1} re S\n`;
    const mark = round
      ? `0 g ${c - 2} ${c - 2} 4 4 re f\n`
      : `1.4 w 2.5 ${c} m ${c - 1} 2.8 l ${size - 2.5} ${size - 2.8} l S\n`;
    const dict = `/Type /XObject /Subtype /Form /BBox [0 0 ${size} ${size}]`;
    const off = this.pdf.stream(dict, `0.3 G ${outline}`);
    const on = this.pdf.stream(dict, `0.3 G ${outline}${mark}`);
    return `/AP << /N << /${state} ${on} 0 R /Off ${off} 0 R >> >>`;
  }

  check(page, x, y, name, extra = "") {
    this.fields.push(
      this.widget(
        page,
        [x, y, 12, 12],
        `/FT /Btn /T (${name}) /AS /Off /MK << /CA (4) >> ${this.looks("Yes", 12, false)} ${extra}`,
      ),
    );
  }

  radio(name, buttons, extra = "") {
    const parent = this.pdf.ref();
    const kids = buttons.map(({ page, x, y, state }) =>
      this.widget(page, [x, y, 12, 12], `/AS /Off ${this.looks(state, 12, true)}`, parent),
    );
    this.pdf.set(
      parent,
      `<< /FT /Btn /T (${name}) /Ff ${FLAG.radio | FLAG.noToggleToOff} /V /Off /Kids [${refs(kids)}] ${extra} >>`,
    );
    this.fields.push(parent);
  }

  finish(formEntries = "") {
    for (const page of this.pages) {
      const content = this.pdf.stream("", page.content);
      const rotate = page.rotate ? ` /Rotate ${page.rotate}` : "";
      const annots = page.annots.length > 0 ? ` /Annots [${refs(page.annots)}]` : "";
      this.pdf.set(
        page.ref,
        `<< /Type /Page /Parent ${this.tree} 0 R /MediaBox [0 0 595 842]${rotate} /Contents ${content} 0 R /Resources << /Font << /F1 ${this.fonts.Helv} 0 R /F2 ${this.fonts.HeBo} 0 R >> >>${annots} >>`,
      );
    }
    this.pdf.set(
      this.tree,
      `<< /Type /Pages /Kids [${refs(this.pages.map((p) => p.ref))}] /Count ${this.pages.length} >>`,
    );
    const form =
      this.fields.length > 0
        ? ` /AcroForm << /Fields [${refs(this.fields)}] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv ${this.fonts.Helv} 0 R /HeBo ${this.fonts.HeBo} 0 R >> >> ${formEntries} >>`
        : "";
    this.pdf.set(this.catalog, `<< /Type /Catalog /Pages ${this.tree} 0 R${form} >>`);
    return { pdf: this.pdf, catalog: this.catalog, info: this.info };
  }
}

const refs = (list) => list.map((ref) => `${ref} 0 R`).join(" ");

/** A permit application: groups of fields, every kind of field, and a page that is turned. */
export function application(Builder) {
  const label = (x, y, s) => at(8, x, y, s);
  let c = shade(40, 780, 515, 28) + at(15, 50, 788, "Application for a parking permit", "F2");
  c += at(9, 40, 762, "Form P-12. Fill in all fields marked with *.");
  c += at(11, 40, 738, "1. Applicant", "F2");
  const line1 = [
    [40, 700, 250, 18, "First name *"],
    [305, 700, 250, 18, "Last name *"],
    [40, 660, 160, 18, "Date of birth (dd/mm/yyyy) *"],
    [215, 660, 180, 18, "National ID *"],
    [410, 660, 145, 18, "Phone"],
    [40, 590, 355, 48, "Address *"],
    [410, 620, 145, 18, "Country"],
  ];
  for (const [x, y, w, h, s] of line1) c += box(x, y, w, h) + label(x, y + h + 3, s);
  c += at(11, 40, 560, "2. Permit", "F2");
  c += label(40, 540, "Kind of permit *");
  for (const [i, s] of ["Resident", "Business", "Visitor"].entries()) {
    c += at(10, 58 + i * 110, 523, s);
  }
  c += label(40, 505, "Days needed");
  c += box(40, 430, 160, 72);
  c += at(10, 238, 488, "I have a disabled badge") + at(10, 238, 466, "Send news by post");
  c += label(220, 445, "Office use only") + box(220, 424, 175, 18);
  c += at(9, 40, 390, "I declare that the information above is complete and correct.");
  let d = at(11, 60, 780, "3. Remarks and signature", "F2");
  d += label(60, 763, "Remarks") + box(60, 640, 475, 120);
  d += label(60, 583, "Signature") + box(60, 520, 240, 60);

  const doc = new FormDoc(Builder, "Application for a parking permit", [
    { content: c },
    { content: d, rotate: 90 },
  ]);
  const { pdf } = doc;
  const group = pdf.ref();
  const inGroup = (rect, name, options = {}) =>
    doc.field(0, rect, name, { parent: group, ...options });
  const kids = [
    inGroup([40, 700, 250, 18], "first", { flags: FLAG.required, extra: "/TU (First name)" }),
    inGroup([305, 700, 250, 18], "last", { flags: FLAG.required, extra: "/TU (Last name)" }),
    inGroup([40, 660, 160, 18], "birth", {
      flags: FLAG.required,
      extra: "/TU (Date of birth)",
      scripts:
        doc.script("K", 'AFDate_KeystrokeEx("dd/mm/yyyy");') +
        doc.script("F", 'AFDate_FormatEx("dd/mm/yyyy");'),
    }),
    inGroup([215, 660, 180, 18], "id", {
      flags: FLAG.required | FLAG.comb,
      extra: "/TU (National ID) /MaxLen 10",
    }),
    inGroup([410, 660, 145, 18], "phone", {
      extra: "/TU (Phone)",
      scripts: doc.script("K", "AFSpecial_Keystroke(2);") + doc.script("F", "AFSpecial_Format(2);"),
    }),
    inGroup([40, 590, 355, 48], "address", {
      flags: FLAG.required | FLAG.multiline,
      extra: "/TU (Address)",
    }),
    inGroup([410, 620, 145, 18], "country", {
      type: "Ch",
      flags: FLAG.combo | FLAG.edit,
      extra:
        "/TU (Country) /Opt [[(lk) (Sri Lanka)] [(in) (India)] [(de) (Germany)] [(fr) (France)]] /V (lk) /DV (lk)",
    }),
  ];
  pdf.set(group, `<< /T (applicant) /Kids [${refs(kids)}] >>`);
  doc.fields.push(group);
  doc.radio(
    "permit",
    ["Resident", "Business", "Visitor"].map((state, i) => ({
      page: 0,
      x: 40 + i * 110,
      y: 520,
      state,
    })),
    "/TU (Kind of permit)",
  );
  const days = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
  doc.field(0, [40, 430, 160, 72], "days", {
    type: "Ch",
    flags: FLAG.multiSelect,
    extra: `/TU (Days needed) /DA (/Helv 9 Tf 0 g) /Opt [${days.map((d2) => `(${d2})`).join(" ")}]`,
  });
  doc.check(0, 220, 485, "badge", "/TU (I have a disabled badge)");
  doc.check(0, 220, 463, "news", "/TU (Send news by post) /V /Yes /DV /Yes /AS /Yes");
  doc.field(0, [220, 424, 175, 18], "office", {
    flags: FLAG.readOnly,
    extra: "/V (Received)",
  });
  doc.field(1, [60, 640, 475, 120], "remarks", {
    flags: FLAG.multiline,
    extra: "/TU (Remarks) /MK << /R 90 >>",
  });
  doc.field(1, [60, 520, 240, 60], "signature", { type: "Sig" });
  // The fields have no looks of their own: viewers are asked to draw them.
  return doc.finish("/NeedAppearances true");
}

/** An invoice with number formats, and totals worked out with the scripts Acrobat writes. */
export function invoice(Builder) {
  const rows = 4;
  const top = 600;
  let c = at(20, 40, 780, "Invoice", "F2") + at(9, 40, 762, "Northwind Traders, 12 Harbour Road");
  const heads = [
    [40, 235, "Description"],
    [275, 60, "Quantity"],
    [335, 100, "Unit price"],
    [435, 120, "Amount"],
  ];
  for (const [x, y, s] of [
    [40, 726, "Number"],
    [180, 726, "Date"],
    [320, 726, "Customer"],
  ]) {
    c += at(8, x, y, s);
  }
  c += shade(40, top, 515, 20);
  for (const [x, , s] of heads) c += at(9, x + 4, top + 6, s, "F2");
  for (let i = 0; i <= rows; i++) c += line(40, top - i * 22, 555, top - i * 22);
  for (const x of [40, 275, 335, 435, 555]) c += line(x, top + 20, x, top - rows * 22);
  c += line(40, top + 20, 555, top + 20);
  const sums = top - rows * 22 - 30;
  for (const [i, s] of ["Subtotal", "Tax rate", "Tax", "Total"].entries()) {
    c += at(10, 360, sums - i * 22 + 5, s, i === 3 ? "F2" : "F1");
  }
  const doc = new FormDoc(Builder, "Invoice", [{ content: c }]);
  const right = "/Q 2 /MK << /BC [0.75 0.78 0.84] >>";
  const plain = "/MK << /BC [0.75 0.78 0.84] >>";
  const number = (args) =>
    doc.script("F", `AFNumber_Format(${args});`) + doc.script("K", `AFNumber_Keystroke(${args});`);
  const money = '2, 0, 0, 0, "$", true';
  doc.field(0, [40, 704, 120, 18], "number", { flags: FLAG.required, extra: plain });
  doc.field(0, [180, 704, 120, 18], "date", {
    extra: plain,
    scripts:
      doc.script("K", 'AFDate_KeystrokeEx("mmm d, yyyy");') +
      doc.script("F", 'AFDate_FormatEx("mmm d, yyyy");'),
  });
  doc.field(0, [320, 704, 235, 18], "customer", { extra: plain });
  const calculated = [];
  for (let i = 1; i <= rows; i++) {
    const y = top - i * 22 + 2;
    doc.field(0, [42, y, 231, 18], `item${i}`);
    doc.field(0, [277, y, 56, 18], `quantity${i}`, {
      extra: "/Q 1",
      scripts:
        number('0, 0, 0, 0, "", true') + doc.script("V", "AFRange_Validate(true, 0, false, 0);"),
    });
    doc.field(0, [337, y, 96, 18], `price${i}`, { extra: "/Q 2", scripts: number(money) });
    calculated.push(
      doc.field(0, [437, y, 116, 18], `amount${i}`, {
        flags: FLAG.readOnly,
        extra: "/Q 2",
        scripts:
          number(money) +
          doc.script(
            "C",
            `/** BVCALC quantity${i}*price${i} EVCALC **/ event.value = getField("quantity${i}").value * getField("price${i}").value;`,
          ),
      }),
    );
  }
  const amounts = calculated.map((_, i) => `"amount${i + 1}"`).join(", ");
  calculated.push(
    doc.field(0, [435, sums, 120, 18], "subtotal", {
      flags: FLAG.readOnly,
      extra: right,
      // Long scripts are often kept in streams.
      scripts:
        number(money) + doc.script("C", `AFSimple_Calculate("SUM", new Array (${amounts}));`, true),
    }),
  );
  doc.field(0, [435, sums - 22, 120, 18], "rate", {
    extra: `${right} /V (0.08) /DV (0.08)`,
    scripts:
      doc.script("F", "AFPercent_Format(1, 0);") +
      doc.script("K", "AFPercent_Keystroke(1, 0);") +
      doc.script("V", "AFRange_Validate(true, 0, true, 1);"),
  });
  calculated.push(
    doc.field(0, [435, sums - 44, 120, 18], "tax", {
      flags: FLAG.readOnly,
      extra: right,
      scripts:
        number(money) +
        doc.script("C", 'AFSimple_Calculate("PRD", new Array ("subtotal", "rate"));'),
    }),
    doc.field(0, [435, sums - 66, 120, 18], "total", {
      flags: FLAG.readOnly,
      extra: `${right} /DA (/HeBo 0 Tf 0 g)`,
      scripts:
        number(money) +
        doc.script("C", 'AFSimple_Calculate("SUM", new Array ("subtotal", "tax"));'),
    }),
  );
  return doc.finish(`/CO [${refs(calculated)}] /NeedAppearances true`);
}

/** A form that is only drawn, for finding places for fields. */
export function flat(Builder) {
  let c = at(16, 40, 780, "Membership form", "F2") + line(40, 768, 555, 768);
  c += at(10, 40, 735, "Name") + box(130, 729, 250, 20);
  c += at(10, 40, 705, "E-mail") + box(130, 699, 250, 20);
  c += at(10, 40, 668, "Date of birth:") + line(110, 665, 250, 665);
  c += at(10, 40, 640, "City: ______________________  Postcode: __________");
  c += at(10, 40, 610, "Membership");
  for (const [i, s] of ["Adult", "Student", "Senior"].entries()) {
    c += box(130 + i * 90, 607, 11, 11) + at(10, 147 + i * 90, 609, s);
  }
  c += at(10, 40, 575, "Comments") + box(40, 490, 515, 78);
  c += line(40, 430, 240, 430) + at(8, 42, 419, "Signature");
  c += box(300, 400, 255, 34) + at(7, 304, 424, "Office use");
  for (const y of [360, 340, 320]) c += line(40, y, 440, y);
  for (const x of [40, 160, 440]) c += line(x, 360, x, 320);
  c += at(9, 44, 347, "Bank") + at(9, 44, 327, "Account");
  return new FormDoc(Builder, "Membership form", [{ content: c }]).finish();
}
