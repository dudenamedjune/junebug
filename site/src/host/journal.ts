import { cell } from "./cell";

export type Journal = {
  readonly note: (text: string) => void;
  readonly read: () => readonly string[];
};

export const openJournal = (): Journal => {
  const notes = cell<readonly string[]>([]);
  const note = (text: string): void => {
    notes.put([...notes.read(), text]);
  };
  const read = (): readonly string[] => notes.read();
  return { note, read };
};
