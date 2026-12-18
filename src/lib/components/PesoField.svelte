<script lang="ts">
  import TextField from './TextField.svelte';

  /**
   * An amount in pesos, typed as text. It does no arithmetic and no parsing: it only keeps out
   * characters an amount can't have (anything but digits, commas and one decimal point). The
   * command that receives the text parses it with `Money::parse` in Rust and returns a refusal
   * to show in `error` (decision 0001). Amounts to display come from Rust already formatted.
   */
  interface Props {
    label: string;
    /** The text as typed, for example `1,234.50`. */
    value?: string;
    hint?: string;
    error?: string;
    autofocus?: boolean;
  }

  let { label, value = $bindable(''), hint, error, autofocus = false }: Props = $props();

  /** Characters an amount can hold. */
  const ALLOWED = /^[0-9.,]*$/;

  /** Keeps digits, commas and the first decimal point; drops anything else. */
  function clean(text: string): string {
    let seenPoint = false;
    let result = '';
    for (const char of text) {
      if (char === '.') {
        if (seenPoint) continue;
        seenPoint = true;
        result += char;
      } else if (/[0-9,]/.test(char)) {
        result += char;
      }
    }
    return result;
  }

  function beforeInput(event: InputEvent) {
    const data = event.data;
    if (data === null || !event.inputType.startsWith('insert')) {
      return;
    }
    const input = event.target as HTMLInputElement;
    const start = input.selectionStart ?? input.value.length;
    const end = input.selectionEnd ?? start;
    const remaining = input.value.slice(0, start) + input.value.slice(end);
    if (!ALLOWED.test(data) || (data.includes('.') && remaining.includes('.'))) {
      event.preventDefault();
    }
  }

  function afterInput() {
    // A paste or drop arrives without `data`; clean what landed.
    const cleaned = clean(value);
    if (cleaned !== value) {
      value = cleaned;
    }
  }
</script>

<TextField
  {label}
  bind:value
  {hint}
  {error}
  {autofocus}
  prefix="₱"
  inputmode="decimal"
  autocomplete="off"
  maxlength={20}
  onbeforeinput={beforeInput}
  oninput={afterInput}
/>
