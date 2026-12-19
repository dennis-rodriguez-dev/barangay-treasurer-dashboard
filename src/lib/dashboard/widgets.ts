import type { Component } from 'svelte';

/**
 * The component for each widget key that Rust may list (`treasurer_core::Widget`, decision
 * 0009). Rust decides which widgets a user sees; this only says how each one is drawn. A key
 * that is not here is skipped, so an older screen never breaks on a newer list. Each later
 * milestone adds its widget's component here, with its Rust `Widget`.
 */
type WidgetLoader = () => Promise<{ default: Component }>;

const loaders: Record<string, WidgetLoader> = {};

if (import.meta.env.DEV) {
  // Development builds only: release builds drop this branch and the file.
  loaders['development-sample'] = () => import('./DevSampleWidget.svelte');
}

/** The loader for a widget's component, or undefined if this build doesn't know the key. */
export function widgetLoader(key: string): WidgetLoader | undefined {
  return Object.hasOwn(loaders, key) ? loaders[key] : undefined;
}
