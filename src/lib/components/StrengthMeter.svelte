<script lang="ts">
  import { passwordStrength } from '../password-strength';

  interface Props {
    password: string;
  }

  let { password }: Props = $props();

  const strength = $derived(passwordStrength(password));
</script>

<div class="meter" data-level={strength.level}>
  <div class="bars" aria-hidden="true">
    {#each [1, 2, 3, 4] as bar (bar)}
      <span class:on={strength.level >= bar}></span>
    {/each}
  </div>
  <small aria-live="polite">
    {#if strength.label}<strong>{strength.label}.</strong>{/if}
    {strength.hint}
  </small>
</div>

<style>
  .meter {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }
  .bars {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 0.25rem;
  }
  .bars span {
    height: 0.3rem;
    border-radius: 2px;
    background: #e5e7eb;
  }
  [data-level='1'] .on {
    background: #b91c1c;
  }
  [data-level='2'] .on {
    background: #b45309;
  }
  [data-level='3'] .on {
    background: #15803d;
  }
  [data-level='4'] .on {
    background: #166534;
  }
  small {
    color: var(--text-muted);
  }
</style>
