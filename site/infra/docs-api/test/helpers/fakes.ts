import { TransactWriteItemsCommand } from "@aws-sdk/client-dynamodb";

type Item = Readonly<Record<string, number>>;
type NumAttr = { readonly N?: string };
type Update = {
  readonly Key?: { readonly pk?: { readonly S?: string } };
  readonly UpdateExpression?: string;
  readonly ConditionExpression?: string;
  readonly ExpressionAttributeNames?: Readonly<Record<string, string>>;
  readonly ExpressionAttributeValues?: Readonly<Record<string, NumAttr>>;
};

export type MemoryDynamo = {
  readonly send: (command: TransactWriteItemsCommand) => Promise<Record<string, never>>;
  readonly items: Map<string, Item>;
  readonly calls: TransactWriteItemsCommand[];
  readonly throwNext: (error: unknown) => void;
};

const isUpdate = (value: unknown): value is Update => typeof value === "object" && value !== null;

const updatesOf = (command: TransactWriteItemsCommand): readonly Update[] =>
  (command.input.TransactItems ?? []).flatMap((item) => (isUpdate(item.Update) ? [item.Update] : []));

const named = (token: string, names: Update["ExpressionAttributeNames"]): string =>
  token.startsWith("#") ? (names?.[token] ?? token) : token;

const numberOf = (values: Update["ExpressionAttributeValues"], token: string): number => Number(values?.[token]?.N ?? "0");

const additions = (update: Update): readonly { readonly attr: string; readonly value: number }[] => {
  const clause = update.UpdateExpression?.split(" SET ")[0]?.replace(/^ADD\s+/, "") ?? "";
  return clause
    .split(",")
    .map((part) => part.trim().split(/\s+/))
    .flatMap((parts) => {
      const [raw, token] = parts;
      return raw !== undefined && token !== undefined ? [{ attr: named(raw, update.ExpressionAttributeNames), value: numberOf(update.ExpressionAttributeValues, token) }] : [];
    });
};

const watched = (update: Update): string =>
  update.ConditionExpression?.includes("#count") === true ? named("#count", update.ExpressionAttributeNames) : "committedMicros";

const holds = (item: Item | undefined, update: Update): boolean => {
  if (update.ConditionExpression === undefined) {
    return true;
  }
  const current = item?.[watched(update)];
  if (current === undefined) {
    return true;
  }
  const limit = numberOf(update.ExpressionAttributeValues, ":limit");
  return update.ConditionExpression.includes("<=") ? current <= limit : current < limit;
};

const nextItem = (item: Item | undefined, update: Update): Item => {
  const added = additions(update).reduce<Item>((acc, entry) => ({ ...acc, [entry.attr]: (acc[entry.attr] ?? 0) + entry.value }), { ...(item ?? {}) });
  if (update.UpdateExpression?.includes("expiresAt") !== true || added.expiresAt !== undefined) {
    return added;
  }
  return { ...added, expiresAt: numberOf(update.ExpressionAttributeValues, ":ttl") };
};

const cancel = (reasons: readonly { readonly Code: string }[]): Error => {
  const error = new Error("cancelled");
  error.name = "TransactionCanceledException";
  return Object.assign(error, { CancellationReasons: reasons });
};

const apply = (items: Map<string, Item>, updates: readonly Update[]): void => {
  const planned = updates.map((update) => {
    const pk = update.Key?.pk?.S ?? "";
    const current = items.get(pk);
    return { pk, update, current, ok: holds(current, update) };
  });
  if (planned.some((row) => !row.ok)) {
    throw cancel(planned.map((row) => ({ Code: row.ok ? "None" : "ConditionalCheckFailed" })));
  }
  for (const row of planned) {
    items.set(row.pk, nextItem(row.current, row.update));
  }
};

export const memoryDynamo = (): MemoryDynamo => {
  const items = new Map<string, Item>();
  const calls: TransactWriteItemsCommand[] = [];
  let fault: unknown;
  return {
    items,
    calls,
    throwNext: (error) => {
      fault = error;
    },
    send: async (command) => {
      calls.push(command);
      if (fault !== undefined) {
        const error = fault;
        fault = undefined;
        throw error;
      }
      apply(items, updatesOf(command));
      return {};
    },
  };
};

export type MemorySsm = {
  readonly send: (command: { readonly input: { readonly Name?: string } }) => Promise<{ readonly Parameter?: { readonly Value?: string } }>;
  readonly calls: number;
  readonly failNext: (error: unknown) => void;
  readonly set: (value: string | undefined) => void;
};

export const memorySsm = (initial: string | undefined): MemorySsm => {
  let value = initial;
  let calls = 0;
  let fault: unknown;
  return {
    get calls() {
      return calls;
    },
    set: (next) => {
      value = next;
    },
    failNext: (error) => {
      fault = error;
    },
    send: async () => {
      calls += 1;
      if (fault !== undefined) {
        const error = fault;
        fault = undefined;
        throw error;
      }
      return value === undefined ? {} : { Parameter: { Value: value } };
    },
  };
};
