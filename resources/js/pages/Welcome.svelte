<script lang="ts">
    let { name }: { name: string } = $props();
</script>

<svelte:head>
    <title>{name}</title>
</svelte:head>

<main class="mx-auto max-w-2xl px-6 py-20">
    <h1 class="text-4xl font-semibold tracking-tight">{name}</h1>
    <p class="mt-4 text-lg text-slate-600">
        Open-source trading research platform for exploring market anomalies and testing trading hypotheses.
    </p>
</main>
