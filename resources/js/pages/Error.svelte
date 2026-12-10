<script lang="ts">
    let { error }: { error: { status: number; message: string } } = $props();
</script>

<svelte:head>
    <title>{error.status}</title>
</svelte:head>

<main class="mx-auto max-w-2xl px-6 py-20">
    <h1 class="text-3xl font-semibold">{error.status}</h1>
    <p class="mt-4 text-slate-600">{error.message}</p>
</main>
