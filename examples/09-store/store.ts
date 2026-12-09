// module std.store
export type Store<S, A> = { readonly start: S; readonly update: (state: S, action: A) => S; readonly actions: readonly A[] };

export function create<S, A>(start: S, update: (state: S, action: A) => S): Store<S, A> {
  return { start, update, actions: [] };
}

export const state = <S, A>(store: Store<S, A>): S => store.actions.reduce(store.update, store.start);

export const history = <S, A>(store: Store<S, A>): S[] =>
  store.actions.reduce<S[]>((states, action) => [...states, store.update(states[states.length - 1], action)], [store.start]);

export const send = <S, A>(store: Store<S, A>, action: A): Store<S, A> => ({ ...store, actions: [...store.actions, action] });

export const rewound = <S, A>(store: Store<S, A>, step: number): Store<S, A> => ({ ...store, actions: store.actions.slice(0, step) });
