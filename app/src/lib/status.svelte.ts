// The message on the right of the status bar. Clears itself after 8 s.
let timer: ReturnType<typeof setTimeout> | undefined;

export const status = $state({ message: "" });

export function setStatus(message: string) {
  status.message = message;
  clearTimeout(timer);
  timer = setTimeout(() => (status.message = ""), 8000);
}
