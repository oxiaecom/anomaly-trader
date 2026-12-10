<script lang="ts">
    import { invoke } from '@tauri-apps/api/core';

    type Candle = {
        window_start_ms: number;
        open: string;
        high: string;
        low: string;
        close: string;
    };

    let candles = $state<Candle[] | null>(null);
    let pending = $state(false);
    let error = $state('');

    async function readCandles() {
        pending = true;
        error = '';
        candles = null;
        try {
            candles = await invoke<Candle[]>('read_candles');
        } catch (reason) {
            error = String(reason);
        } finally {
            pending = false;
        }
    }
</script>

<main>
    <h1>AnomalyTrader</h1>
    <h2>Stored candles</h2>
    <p>Polymarket contract 19 · 9 December 2026, 14:00–15:00 UTC</p>
    <button onclick={readCandles} disabled={pending}>
        {pending ? 'Reading…' : 'Read candles'}
    </button>

    {#if error}
        <p role="alert">{error}</p>
    {:else if candles?.length === 0}
        <p role="status">No candles are stored for this period.</p>
    {:else if candles}
        <table aria-label="Stored candles">
            <thead>
                <tr>
                    <th scope="col">Time (UTC)</th>
                    <th scope="col">Open</th>
                    <th scope="col">High</th>
                    <th scope="col">Low</th>
                    <th scope="col">Close</th>
                </tr>
            </thead>
            <tbody>
                {#each candles as candle (candle.window_start_ms)}
                    <tr>
                        <td>{new Date(candle.window_start_ms).toISOString().slice(11, 16)}</td>
                        <td>{candle.open}</td>
                        <td>{candle.high}</td>
                        <td>{candle.low}</td>
                        <td>{candle.close}</td>
                    </tr>
                {/each}
            </tbody>
        </table>
    {/if}
</main>

<style>
    :global(body) {
        color: #1c293c;
        background: #f5f7fa;
        font: 16px system-ui, sans-serif;
    }

    main {
        max-width: 44rem;
        margin: 2rem auto;
        padding: 0 1rem;
    }

    button {
        font: inherit;
        padding: 0.5rem 0.9rem;
    }

    table {
        width: 100%;
        margin-top: 1.5rem;
        border-collapse: collapse;
        font-variant-numeric: tabular-nums;
    }

    th, td {
        padding: 0.5rem;
        border-bottom: 1px solid #c9d1dc;
        text-align: right;
    }

    th:first-child, td:first-child {
        text-align: left;
    }
</style>
