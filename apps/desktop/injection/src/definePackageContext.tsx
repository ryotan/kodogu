import type {ComponentType, ReactElement, ReactNode} from 'react';
import {createContext, useContext, useMemo} from 'react';

import type {RouteId, ScreenMap} from '@kodogu/desktop-routing/router';
import {BoundScreens} from '@kodogu/desktop-routing/router';

// The context of a package of the desktop app: what its hooks and components use, built by the package's build
// function from the dependencies that the startup gives it.
//
// React calls components, so a component cannot take what it uses as a constructor argument the way a part in Rust
// does; this is the one place where it takes it out. `bindScreens` returns the package's screens together with the
// Provider of its context, and the router takes only bound screens, so a screen is never shown without the context.
// `bindComponent` does the same for a component that is rendered outside the router, such as the page of the error
// boundary around it. A test or a story builds a context of its own and renders in it with `ContextProvider`.
export type PackageContext<T> = {
  usePackageContext: () => T;
  bindScreens: <TId extends RouteId>(context: T, screens: ScreenMap<TId>) => BoundScreens<TId>;
  bindComponent: <TProps extends object>(context: T, Component: ComponentType<TProps>) => ComponentType<TProps>;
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

  const bindScreens = <TId extends RouteId>(context: T, screens: ScreenMap<TId>): BoundScreens<TId> =>
    new BoundScreens(screens, function PackageContextProvider({children}: {children?: ReactNode}): ReactElement {
      return <ContextProvider context={context}>{children}</ContextProvider>;
    });

  const bindComponent = <TProps extends object>(
    context: T,
    Component: ComponentType<TProps>,
  ): ComponentType<TProps> => {
    function BoundComponent(props: TProps): ReactElement {
      return (
        <ContextProvider context={context}>
          <Component {...props} />
        </ContextProvider>
      );
    }
    return BoundComponent;
  };

  return {usePackageContext, bindScreens, bindComponent, ContextProvider};
}
