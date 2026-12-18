<script lang="ts">
  import { session } from '../session.svelte';
</script>

<h1 id="page-title" tabindex="-1">Dashboard</h1>
<p>
  Welcome, <strong>{session.info?.user.fullName}</strong>. You are signed in as
  {session.info?.user.roleName}.
</p>
