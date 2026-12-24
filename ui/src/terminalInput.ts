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
