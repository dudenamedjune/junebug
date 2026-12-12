/** One replaceable slot. Wasm import callbacks are synchronous, so the log lives here. */
export type Cell<T> = {
  readonly read: () => T;
  readonly put: (value: T) => void;
};

export const cell = <T>(initial: T): Cell<T> => {
  const slot = [initial];
  return {
    read: () => slot[0] ?? initial,
    put: (value: T) => {
      slot.splice(0, 1, value);
    },
  };
};
