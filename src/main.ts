import { mount } from 'svelte';
import './app.css';
import App from './App.svelte';

async function start(): Promise<void> {
  // UI tests only (`vite --mode e2e`): replace the Rust commands with a synthetic stand-in.
  // Vite removes this branch from every other build; a CI check confirms it is not in dist/.
  if (import.meta.env.MODE === 'e2e') {
    await import('./test-support/mock-commands');
  }
  mount(App, { target: document.getElementById('app')! });
}

void start();
