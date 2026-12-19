<script module lang="ts">
  /** A marker the dist/ check looks for, to prove this widget never ships. */
  export const DEV_ONLY_MARKER = 'btd-dev-only-sample-widget';
</script>

<script lang="ts">
  /**
   * Development builds only (decision 0009): a widget with no data, behind the debug-only test
   * feature in Rust, so the widget host can be tried with a widget present. Release builds
   * contain neither the Rust widget nor this file.
   */
</script>

<p data-marker={DEV_ONLY_MARKER}>This sample shows where a summary will appear. It has no data.</p>
