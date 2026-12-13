const STEP: Readonly<Record<string, number>> = { ArrowRight: 1, ArrowLeft: -1 };

export const moveTab = <T extends string>(ids: readonly T[], current: T, key: string): T | null => {
  const step = STEP[key];
  if (step === undefined) {
    return null;
  }
  const index = ids.indexOf(current);
  const next = ids[(index + step + ids.length) % ids.length];
  return next ?? null;
};
