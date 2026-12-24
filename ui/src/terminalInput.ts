export function orderedInput(send: (input: string) => Promise<unknown>, onFailure: (reason: unknown) => void): (input: string) => void {
  let pending = "";
  let isSending = false;
  const flush = async () => {
    isSending = true;
    try {
      while (pending) {
        const input = pending;
        pending = "";
        await send(input);
      }
    } catch (reason) {
      pending = "";
      onFailure(reason);
    } finally {
      isSending = false;
    }
  };
  return (input) => {
    pending += input;
    if (!isSending) void flush();
  };
}

const MODIFIERS = ["Shift", "Control", "Alt", "Meta", "CapsLock", "Fn"];
const SCROLL_KEYS = ["PageUp", "PageDown", "Home", "End"];

type KeyPress = Pick<KeyboardEvent, "key" | "repeat" | "metaKey" | "ctrlKey" | "shiftKey">;

export function startsAgain({ key, repeat, metaKey, ctrlKey, shiftKey }: KeyPress): boolean {
  return !repeat && !metaKey && !ctrlKey && !MODIFIERS.includes(key) && !(shiftKey && SCROLL_KEYS.includes(key));
}
