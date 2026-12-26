import type {ComponentType, ReactElement, ReactNode} from 'react';
import {createContext, useContext, useMemo} from 'react';

import type {
  CertainIdsOf,
  ErrorRouteComponent,
  RouteEntry,
  RouteErrorPage,
  Wrapper,
} from '@kodogu/desktop-routing/router';
import {BoundScreens, boundRouteErrorPage} from '@kodogu/desktop-routing/router';

const bound: unique symbol = Symbol('bound to the context of its package');

// A component that brings the context of its package with it, so that it renders outside the router, where no Provider
// is. Only `bindComponent` makes one: a component that needs a Provider around it is not one.
export type BoundComponent<TProps extends object> = ComponentType<TProps> & {readonly [bound]: true};

// The context of a package of the desktop app: what its hooks and components use, built by the package's build
// function from the dependencies that the startup gives it.
//
// React calls components, so a component cannot take what it uses as a constructor argument the way a part in Rust
// does; this is the one place where it takes it out. `bindScreens` returns the package's screens together with the
// Provider of its context, and the router takes only bound screens, so a screen is never shown without the context.
// `bindComponent` does the same for a component that is rendered outside the router, such as the page of the error
// boundary around it; its result has a type of its own, which such a place asks for. A test or a story builds a context
// of its own and renders in it with `ContextProvider`.
export type PackageContext<T> = {
  usePackageContext: () => T;
  bindScreens: <const TEntries extends readonly RouteEntry[]>(
    context: T,
    ...entries: TEntries
  ) => BoundScreens<CertainIdsOf<TEntries>>;
  bindRouteErrorPage: (context: T, Page: ErrorRouteComponent) => RouteErrorPage;
  bindComponent: <TProps extends object>(context: T, Component: ComponentType<TProps>) => BoundComponent<TProps>;
  ContextProvider: (props: {context: T; children?: ReactNode}) => ReactElement;
};

export function definePackageContext<T>(packageName: string): PackageContext<T> {
  // The value is wrapped so that a missing Provider is told apart from a context that is `undefined`.
  const Context = createContext<{value: T} | undefined>(undefined);

  const usePackageContext = (): T => {
    const provided = useContext(Context);
    if (provided === undefined) {
      throw new Error(`The context of ${packageName} was not provided: render its screens through the router`);
    }
    return provided.value;
  };

  function ContextProvider({context, children}: {context: T; children?: ReactNode}): ReactElement {
    const provided = useMemo(() => ({value: context}), [context]);
    return <Context value={provided}>{children}</Context>;
  }

  const providerOf = (context: T): Wrapper => {
    function PackageContextProvider({children}: {children?: ReactNode}): ReactElement {
      return <ContextProvider context={context}>{children}</ContextProvider>;
    }
    return PackageContextProvider;
  };

  const bindScreens = <const TEntries extends readonly RouteEntry[]>(
    context: T,
    ...entries: TEntries
  ): BoundScreens<CertainIdsOf<TEntries>> => BoundScreens.of(entries, providerOf(context));

  const bindRouteErrorPage = (context: T, Page: ErrorRouteComponent): RouteErrorPage =>
    boundRouteErrorPage(Page, providerOf(context));

  const bindComponent = <TProps extends object>(
    context: T,
    Component: ComponentType<TProps>,
  ): BoundComponent<TProps> => {
    function BoundToContext(props: TProps): ReactElement {
      return (
        <ContextProvider context={context}>
          <Component {...props} />
        </ContextProvider>
      );
    }
    return Object.assign(BoundToContext, {[bound]: true} as const);
  };

  return {usePackageContext, bindScreens, bindRouteErrorPage, bindComponent, ContextProvider};
}
