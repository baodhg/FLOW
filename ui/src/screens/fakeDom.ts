type Listener = (event: Record<string, unknown>) => void;

class FakeNode {
  parentNode: FakeElement | null = null;
  readonly nodeType: number;
  readonly nodeName: string;
  readonly ownerDocument: unknown;

  constructor(nodeType: number, nodeName: string, ownerDocument: unknown) {
    this.nodeType = nodeType;
    this.nodeName = nodeName;
    this.ownerDocument = ownerDocument;
  }

  get nextSibling(): FakeNode | null {
    const siblings: FakeNode[] = this.parentNode?.childNodes ?? [];
    return siblings[siblings.indexOf(this) + 1] ?? null;
  }
}

class FakeText extends FakeNode {
  nodeValue: string;

  constructor(text: string, ownerDocument: unknown) {
    super(3, "#text", ownerDocument);
    this.nodeValue = text;
  }

  get textContent(): string {
    return this.nodeValue;
  }
}

export class FakeElement extends FakeNode {
  readonly childNodes: (FakeElement | FakeText)[] = [];
  readonly attributes = new Map<string, string>();
  readonly style = {};
  readonly namespaceURI = "http://www.w3.org/1999/xhtml";
  readonly listeners: [type: string, listener: Listener, isCapture: boolean][] = [];

  constructor(tag: string, ownerDocument: unknown) {
    super(1, tag.toUpperCase(), ownerDocument);
  }

  get tagName(): string {
    return this.nodeName;
  }

  get firstChild(): FakeElement | FakeText | null {
    return this.childNodes[0] ?? null;
  }

  get lastChild(): FakeElement | FakeText | null {
    return this.childNodes.at(-1) ?? null;
  }

  get textContent(): string {
    return this.childNodes.map((child) => child.textContent).join("");
  }

  set textContent(text: string) {
    for (const child of this.childNodes.splice(0)) child.parentNode = null;
    if (text) this.appendChild(new FakeText(text, this.ownerDocument));
  }

  setAttribute(name: string, value: string): void {
    this.attributes.set(name, String(value));
  }

  removeAttribute(name: string): void {
    this.attributes.delete(name);
  }

  appendChild<Child extends FakeElement | FakeText>(child: Child): Child {
    return this.insertBefore(child, null);
  }

  insertBefore<Child extends FakeElement | FakeText>(child: Child, before: FakeElement | FakeText | null): Child {
    child.parentNode?.removeChild(child);
    this.childNodes.splice(before ? this.childNodes.indexOf(before) : this.childNodes.length, 0, child);
    child.parentNode = this;
    return child;
  }

  removeChild<Child extends FakeElement | FakeText>(child: Child): Child {
    this.childNodes.splice(this.childNodes.indexOf(child), 1);
    child.parentNode = null;
    return child;
  }

  addEventListener(type: string, listener: Listener, options?: boolean | { capture?: boolean }): void {
    this.listeners.push([type, listener, typeof options === "object" ? !!options.capture : !!options]);
  }

  removeEventListener(): void {}

  find(tag: string, text: string): FakeElement {
    const all = (element: FakeElement): FakeElement[] => [element, ...element.childNodes.flatMap((child) => (child instanceof FakeElement ? all(child) : []))];
    const found = all(this).find((element) => element.tagName === tag.toUpperCase() && element.textContent === text);
    if (!found) throw new Error(`no ${tag} named ${text} in: ${this.textContent}`);
    return found;
  }
}

class FakeDocument extends FakeElement {
  readonly documentElement: FakeElement;
  readonly defaultView = globalThis;
  readonly activeElement = null;

  constructor() {
    super("#document", null);
    Object.defineProperty(this, "nodeType", { value: 9 });
    this.documentElement = new FakeElement("html", this);
  }

  createElement(tag: string): FakeElement {
    return new FakeElement(tag, this);
  }

  createElementNS(_namespace: string, tag: string): FakeElement {
    return new FakeElement(tag, this);
  }

  createTextNode(text: string): FakeText {
    return new FakeText(text, this);
  }

  click(target: FakeElement): void {
    const path: FakeElement[] = [];
    for (let at: FakeElement | null = target; at; at = at.parentNode) path.push(at);
    const event = { type: "click", target, button: 0, bubbles: true, timeStamp: Date.now(), preventDefault: () => undefined, stopPropagation: () => undefined };
    for (const isCapture of [true, false]) {
      for (const element of path) {
        for (const [type, listener, wantsCapture] of element.listeners) {
          if (type === "click" && wantsCapture === isCapture) listener(event);
        }
      }
    }
  }
}

export function installFakeDom(): FakeDocument {
  const page = new FakeDocument();
  Object.assign(globalThis, {
    window: globalThis,
    document: page,
    HTMLIFrameElement: class {},
    matchMedia: () => ({ matches: false, addEventListener: () => undefined, removeEventListener: () => undefined }),
  });
  return page;
}
