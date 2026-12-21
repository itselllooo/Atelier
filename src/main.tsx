import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
// First, so that each component's own styles win over the general ones.
import './styles/index.css';
import { App } from './App';
import { startMotion } from './lib/motion';
import { startTheme } from './lib/theme';

startTheme();
startMotion();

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
