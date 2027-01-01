type Candidate = HTMLElement | null | undefined;

export const focusFirst = (candidates: Candidate[]) => candidates.find((element) => element && element !== document.body && element.isConnected && element.offsetParent)?.focus();

export function focusTab(page: Element | null | undefined, otherwise?: Candidate) {
  const group = page?.querySelector(".ws-group[data-active]") ?? page?.querySelector(".ws-group");
  focusFirst([group?.querySelector<HTMLElement>(".xterm-helper-textarea, .cs-file-view"), group?.querySelector<HTMLElement>(".ws-tab-current [role=tab]"), otherwise]);
}
