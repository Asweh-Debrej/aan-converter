import React from 'react';
import ReactDOM from 'react-dom/client';
import { RouterProvider } from '@tanstack/react-router';
import { Toaster } from 'sonner';

import './styles/globals.css';
import { router } from './router';
import { initTheme } from './lib/theme';
import { useSettingsStore } from './stores/settings-store';

initTheme();

// Boot settings store from backend before rendering so the UI starts in the
// user's chosen theme without flashing.
void useSettingsStore.getState().hydrate();

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <RouterProvider router={router} />
    <Toaster richColors closeButton position="bottom-right" />
  </React.StrictMode>
);
