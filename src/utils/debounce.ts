export interface Debounced<A extends unknown[]> {
  (...args: A): void;
  cancel(): void;
  flush(...args: A): void;
}

export function debounce<A extends unknown[]>(fn: (...args: A) => void, wait: number): Debounced<A> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const debounced = ((...args: A) => {
    if (timer !== undefined) clearTimeout(timer);
    timer = setTimeout(() => {
      timer = undefined;
      fn(...args);
    }, wait);
  }) as Debounced<A>;
  debounced.cancel = () => {
    if (timer !== undefined) {
      clearTimeout(timer);
      timer = undefined;
    }
  };
  debounced.flush = (...args: A) => {
    debounced.cancel();
    fn(...args);
  };
  return debounced;
}
