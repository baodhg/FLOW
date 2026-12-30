export type Action = { label: string; run: () => void };

const LOOK: Partial<CSSStyleDeclaration> = {
  position: "fixed",
  inset: "auto 12px 12px 12px",
  zIndex: "2147483647",
  padding: "10px 14px",
  borderRadius: "8px",
  background: "#1f1f1f",
  color: "#ffffff",
  font: "13px/1.5 ui-monospace, monospace",
  whiteSpace: "pre-wrap",
  maxHeight: "40vh",
  overflow: "auto",
};

let shown: HTMLElement | undefined;

export function say(text: string | null, action?: Action): void {
  shown?.remove();
  shown = undefined;
  if (text === null) return;
  shown = document.createElement("div");
  shown.setAttribute("role", "status");
  Object.assign(shown.style, LOOK);
  shown.append(text);
  if (action) {
    const button = document.createElement("button");
    button.textContent = action.label;
    button.style.marginLeft = "12px";
    button.onclick = action.run;
    shown.append(button);
  }
  document.body.append(shown);
}
