<script lang="ts">
  import Button from '../components/Button.svelte';
  import { router } from '../router.svelte';
  import { session } from '../session.svelte';
</script>

<h1 id="page-title" tabindex="-1">This page isn't available</h1>
<p>It doesn't exist, or your role or the license doesn't include it.</p>
<Button variant="secondary" onclick={() => router.go(session.info?.menu[0]?.key ?? '')}>
  Go to the first page
</Button>
