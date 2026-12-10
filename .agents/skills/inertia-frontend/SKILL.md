---
name: inertia-frontend
description: Builds Inertia v3, Svelte 5, TypeScript, and Tailwind frontend pages and forms in a Laravel for Rust application. Use when creating or editing files under resources/js/, resources/css/, resources/views/, or wiring Inertia responses and shared props.
---

# Inertia Frontend (Svelte 5 + TypeScript + Vite Plus)

Consult `<docs>/inertia.md` (via `node .agents/skills/writing-laravel-rust-apps/scripts/docs-path.mjs`) for Laravel for Rust's server-side Inertia integration (rendering, deferred/live props, flash data, error pages, SSR, and testing). For client-side Inertia v3 APIs (`@inertiajs/svelte`, `<Form>`, `useForm`, persistent layouts, manual visits, scroll management), you can also consult the official Inertia docs at [Laravel’s Inertia documentation](https://laravel.com/inertia/docs/client-side-setup). Use the installed `<docs>/inertia.md` for version-specific Rust APIs.

## Layout

- `resources/js/app.ts` — Inertia client entry point.
- `resources/js/pages/` — Page components matching `inertia::render("Posts/Index", ...)` → `resources/js/pages/Posts/Index.svelte`.
- `resources/js/pages/Error.svelte` — Custom Inertia error page.
- `resources/views/app.html` — Root HTML template.
- `resources/css/app.css` — Tailwind CSS v4 entry point.
- `src/http/middleware/handle_inertia_requests.rs` — Shared props, root view, error page, and asset versioning.

Put reusable components in `resources/js/components/`, layouts in `resources/js/layouts/`, and shared types in `resources/js/types/`. Keep types used by only one page in the page file.

## Backend-to-Frontend Conventions

- Render pages from `web` routes using `inertia::render("Resource/Page", props! { ... })`. Inertia routes must run `HandleInertiaRequests` (registered on the `web` middleware group in `src/app.rs`).
- Pass only the props the page needs—avoid dumping sensitive columns (like password hashes or tokens) into serialized props.
- Use `HandleInertiaRequests::share` for shared props, such as an authenticated user summary or the app name.
- For a one-time message after a form submission, call `inertia::flash` before returning the redirect. Read the message from `usePage().flash` and check its type before rendering it, for example with `typeof toast === 'string'`.
- The starter's `props.status` comes from session flash, such as a notice set with `Redirect::with` before Inertia middleware runs. See `inertia.md#expired-pages` in the installed docs for that pattern.
- Return `redirect!(...)` or `Redirect::to(...)` after `POST`/`PUT`/`PATCH`/`DELETE` handlers so Inertia follows the redirect cleanly. Validation errors automatically redirect back with errors attached to the form.

## Svelte 5, Inertia v3 and Tailwind v4 Conventions

- Type page props with Svelte 5’s `$props()` to match the Rust `props! { ... }` payload.
- Use Inertia’s `<Link>` component for internal links to preserve client-side navigation.
- Prefer Inertia's `<Form>` component from `@inertiajs/svelte` for form submissions (it handles CSRF, validation errors, `processing`, and resets cleanly). Use `useForm` for programmatic submission and access state such as `form.processing` and `form.errors` through the reactive form object.
- Use Inertia’s `<Deferred>` component or handle the initial `undefined` state when rendering deferred props.
- Configure Tailwind CSS v4 theme tokens in `resources/css/app.css` with `@import "tailwindcss";` and `@theme` (do not create a `tailwind.config.js`). Avoid deprecated v3 utilities (`bg-opacity-*` → `bg-blue-500/50`, `flex-shrink-*` → `shrink-*`, `flex-grow-*` → `grow-*`), prefer `gap-*` over margins for spacing between siblings, and match existing `dark:` variants if the app supports dark mode.
- If SSR is enabled, keep initial server and client renders identical—pass timestamps, locale, or random values from Rust props, or initialize browser-only state in Svelte’s `onMount`.
- If frontend changes aren't appearing or you hit a Vite manifest error, run `npm run build` (or ensure `npm run dev` is running).

## Verification Commands

```sh
npm run types:check   # Svelte and TypeScript type check (svelte-check)
npm run check         # Vite Plus lint/format check
npm run build         # Production frontend build
npm run build:ssr     # Production client + SSR build
```
