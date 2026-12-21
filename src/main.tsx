import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App';
import { startTheme } from './lib/theme';
import './styles/index.css';

startTheme();

if (import.meta.env.PROD) {
  // The browser's own menu ("Reload", "Print") makes no sense in an app, but
  // copy and paste in text fields does.
  document.addEventListener('contextmenu', (event) => {
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
  });
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
