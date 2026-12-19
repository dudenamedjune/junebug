export type Cell<T> = {
  readonly read: () => T;
  readonly put: (value: T) => T;
};

// Wasm imports call back into the host and cannot return a replacement value.
// This slot is the one place a host value is replaced.
export const cell = <T>(initial: T): Cell<T> => {
  const slot = [initial];
  const read = (): T => {
    const value = slot.at(0);
    if (value === undefined) {
      return initial;
    }
    return value;
  };
  const put = (value: T): T => {
    slot.splice(0, 1, value);
    return value;
  };
  return { read, put };
};
