import { StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, WidgetType } from "@codemirror/view";

export type TextfoldLevel = "full" | "brief" | "key" | "takeaway" | "topic";

export const TEXTFOLD_LEVELS: readonly TextfoldLevel[] = ["full", "brief", "key", "takeaway", "topic"];

export interface TextfoldSection {
  id: string;
  heading: string;
  levels: Partial<Record<TextfoldLevel, string>>;
}

export interface TextfoldDocument {
  sections: TextfoldSection[];
}

export interface TextfoldState {
  doc: TextfoldDocument | null;
  sectionLevels: Record<string, TextfoldLevel>;
}

export const setTextfoldDoc = StateEffect.define<TextfoldDocument | null>();
export const setSectionLevel = StateEffect.define<{ sectionId: string; level: TextfoldLevel }>();
export const setAllLevels = StateEffect.define<TextfoldLevel>();

/** Parse a `textfold` `/api/doc` JSON payload into normalized sections (lossless, read-only). */
export function parseTextfoldDocument(raw: unknown): TextfoldDocument | null {
  if (!raw || typeof raw !== "object") return null;
  const obj = raw as Record<string, unknown>;
  const rawSections = Array.isArray(obj.sections) ? obj.sections : null;
  if (!rawSections) return null;

  const sections: TextfoldSection[] = [];
  for (let i = 0; i < rawSections.length; i++) {
    const entry = rawSections[i];
    if (!entry || typeof entry !== "object") continue;
    const rec = entry as Record<string, unknown>;
    const id = typeof rec.id === "string" && rec.id.trim() ? rec.id : `sec_${i}`;
    const heading = typeof rec.heading === "string" ? rec.heading : typeof rec.title === "string" ? rec.title : "";
    const levels: Partial<Record<TextfoldLevel, string>> = {};
    const lvlObj = rec.levels && typeof rec.levels === "object" ? (rec.levels as Record<string, unknown>) : rec;
    for (const lvl of TEXTFOLD_LEVELS) {
      if (typeof lvlObj[lvl] === "string") levels[lvl] = lvlObj[lvl] as string;
    }
    sections.push({ id, heading, levels });
  }
  return { sections };
}

/** Find the 1-based line number of a markdown heading matching `headingText`. */
export function findHeadingLine(docText: string, headingText: string): number | null {
  const target = headingText.trim().toLowerCase();
  if (!target) return null;
  const lines = docText.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const cleaned = lines[i]!.replace(/^#+\s*/, "").trim().toLowerCase();
    if (cleaned === target) return i + 1;
  }
  return null;
}

class TextfoldWidget extends WidgetType {
  constructor(
    private readonly section: TextfoldSection,
    private readonly activeLevel: TextfoldLevel,
  ) {
    super();
  }

  override eq(other: TextfoldWidget): boolean {
    return this.section.id === other.section.id && this.activeLevel === other.activeLevel;
  }

  override toDOM(view: EditorView): HTMLElement {
    const wrap = document.createElement("div");

    const bar = document.createElement("div");
    bar.className = "textfold-bar";

    const label = document.createElement("span");
    label.textContent = "textfold:";
    bar.append(label);

    for (const lvl of TEXTFOLD_LEVELS) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = `tf-level${this.activeLevel === lvl ? " selected" : ""}`;
      btn.textContent = lvl;
      btn.addEventListener("click", () => {
        view.dispatch({ effects: setSectionLevel.of({ sectionId: this.section.id, level: lvl }) });
      });
      bar.append(btn);
    }
    wrap.append(bar);

    if (this.activeLevel !== "full") {
      const summaryText = this.section.levels[this.activeLevel];
      if (summaryText) {
        const summary = document.createElement("div");
        summary.className = "textfold-summary";
        summary.textContent = summaryText;
        wrap.append(summary);
      }
    }

    return wrap;
  }
}

export const textfoldStateField = StateField.define<TextfoldState>({
  create: () => ({ doc: null, sectionLevels: {} }),
  update(value, tr) {
    let next = value;
    for (const effect of tr.effects) {
      if (effect.is(setTextfoldDoc)) {
        next = { doc: effect.value, sectionLevels: {} };
      } else if (effect.is(setSectionLevel)) {
        next = {
          ...next,
          sectionLevels: { ...next.sectionLevels, [effect.value.sectionId]: effect.value.level },
        };
      } else if (effect.is(setAllLevels) && next.doc) {
        const updated: Record<string, TextfoldLevel> = {};
        for (const sec of next.doc.sections) updated[sec.id] = effect.value;
        next = { ...next, sectionLevels: updated };
      }
    }
    return next;
  },
});

const textfoldDecorations = EditorView.decorations.compute([textfoldStateField], (state) => {
  const tf = state.field(textfoldStateField);
  if (!tf.doc || tf.doc.sections.length === 0) return Decoration.none;

  const fullText = state.doc.toString();
  const widgets: Array<{ pos: number; deco: Decoration }> = [];

  for (const section of tf.doc.sections) {
    const lineNo = findHeadingLine(fullText, section.heading);
    if (!lineNo || lineNo > state.doc.lines) continue;
    const line = state.doc.line(lineNo);
    const activeLevel = tf.sectionLevels[section.id] ?? "full";
    widgets.push({
      pos: line.to,
      deco: Decoration.widget({
        widget: new TextfoldWidget(section, activeLevel),
        block: true,
        side: 1,
      }),
    });
  }

  widgets.sort((a, b) => a.pos - b.pos);
  return Decoration.set(widgets.map((w) => w.deco.range(w.pos)));
});

/** CodeMirror 6 extension rendering inline `textfold` 5-level section switchers without mutating canonical `.md` bytes. */
export function textfoldExtension(): Extension {
  return [textfoldStateField, textfoldDecorations];
}
