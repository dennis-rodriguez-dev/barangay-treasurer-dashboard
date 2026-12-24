<script lang="ts">
  import type { MenuEntry } from '../api/commands';

  interface Props {
    /** The pages this user may open, decided in Rust. */
    menu: MenuEntry[];
    current: string;
  }

  let { menu, current }: Props = $props();
</script>

<nav class="sidebar" aria-label="Main menu">
  <p class="title">Barangay Treasurer Dashboard</p>
  <ul>
    {#each menu as entry (entry.key)}
      <li>
        <a href="#/{entry.key}" aria-current={entry.key === current ? 'page' : undefined}>
          {entry.label}
        </a>
      </li>
    {/each}
  </ul>
</nav>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    background: var(--sidebar-bg);
    color: var(--sidebar-text);
    position: relative;
    overflow-y: auto;
  }
  .title {
    margin: 0;
    padding: 1rem 1.1rem;
    font-weight: 700;
    line-height: 1.3;
    border-bottom: 1px solid #344264;
  }
  ul {
    margin: 0;
    padding: 0.5rem 0;
    list-style: none;
  }
  a {
    display: block;
    padding: 0.55rem 1.1rem;
    color: var(--sidebar-text);
    text-decoration: none;
  }
  a:hover {
    background: var(--sidebar-active);
  }
  a[aria-current='page'] {
    background: var(--sidebar-active);
    border-left: 4px solid var(--focus);
    padding-left: calc(1.1rem - 4px);
    font-weight: 600;
  }
  a:focus-visible {
    outline-offset: -3px;
  }
</style>
