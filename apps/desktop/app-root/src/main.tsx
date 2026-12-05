import '@radix-ui/themes/styles.css';
import '@kodogu/desktop-foundation/main.css';

import {StrictMode} from 'react';
import {createRoot} from 'react-dom/client';

import {QueryErrorResetBoundary} from '@tanstack/react-query';
import {RouterProvider} from '@tanstack/react-router';

import {invoke} from '@tauri-apps/api/core';
import {ErrorBoundary} from 'react-error-boundary';

import {assemble} from './assemble';

const {router, AppErrorPage} = assemble({invoke});

const root = document.getElementById('root');
if (!root) {
  throw new Error('#root element not found in index.html');
}
createRoot(root).render(
  <StrictMode>
    <QueryErrorResetBoundary>
      {({reset}) => (
        <ErrorBoundary
          fallbackRender={({error, resetErrorBoundary}) => (
            <AppErrorPage
              error={error instanceof Error ? error : new Error(String(error))}
              reset={resetErrorBoundary}
            />
          )}
          onReset={reset}
        >
          <RouterProvider router={router} />
        </ErrorBoundary>
      )}
    </QueryErrorResetBoundary>
  </StrictMode>,
);
