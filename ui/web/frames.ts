export type Frame = { kind: number; id: number; index: number; payload: Uint8Array };

export const KIND = { channelJson: 0, channelBytes: 1, answerJson: 2, answerBytes: 3, failure: 4, page: 5 } as const;

const HEAD = 13;

export function frameReader(): (chunk: Uint8Array) => Frame[] {
  let held = new Uint8Array(0);
  return (chunk) => {
    const joined = new Uint8Array(held.length + chunk.length);
    joined.set(held);
    joined.set(chunk, held.length);
    const view = new DataView(joined.buffer);
    const frames: Frame[] = [];
    let at = 0;
    while (joined.length - at >= HEAD) {
      const end = at + HEAD + view.getUint32(at);
      if (end > joined.length) break;
      frames.push({ kind: view.getUint8(at + 4), id: view.getUint32(at + 5), index: view.getUint32(at + 9), payload: joined.slice(at + HEAD, end) });
      at = end;
    }
    held = joined.slice(at);
    return frames;
  };
}

export function inOrder<Message>(deliver: (message: Message) => void): (index: number, message: Message) => void {
  const early = new Map<number, Message>();
  let next = 0;
  return (index, message) => {
    early.set(index, message);
    while (early.has(next)) {
      const ready = early.get(next) as Message;
      early.delete(next);
      next += 1;
      deliver(ready);
    }
  };
}
