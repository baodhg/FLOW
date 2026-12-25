export function scheduleUpdateChecks(check: () => void): () => void {
  check();
  const timer = setInterval(check, 24 * 60 * 60 * 1000);
  return () => clearInterval(timer);
}
