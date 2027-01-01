### Glossary

| Term | What it means |
| :--- | :--- |
| **YNAB** | *You Need A Budget* — a popular zero-based budgeting app that inspires bujit's workflow. |
| **PWA** | *Progressive Web App* — a website you can install on an iPhone's Home Screen so it launches and behaves like a regular app. |
| **WASM** | *WebAssembly* — lets us run compiled Rust code inside the browser at near-native speed. |
| **Web Worker** | A background thread in the browser so heavy math and storage work don't freeze the screen or scrolling. |
| **IndexedDB** | Built-in browser storage that lets the iPhone save your budget and offline transactions locally. |
| **gRPC-Web** | A browser-friendly version of gRPC so the iPhone app can talk directly to our Rust server over standard HTTPS. |
| **Protobuf** | *Protocol Buffers* — a compact format for defining the data and API messages shared between client and server. |

---

# bujit — PRD & Architecture Design Doc

## 1. Overview

**bujit** is a personal, self-hosted zero-based budgeting app inspired by YNAB. It is designed for single-user personal use (no user accounts or multi-user features for now) and may be open-sourced later.

The two main goals are:
1. **Native-like feel on iPhone:** Installed as a PWA on iOS Safari, it needs to feel fast and smooth—no laggy taps, janky scrolling, or waiting on the network.
2. **Full offline support:** You should be able to open the app in a store with no cell signal, check a category balance, and log a transaction immediately. Changes sync automatically once you're back online.

At a high level, we'll build a **Svelte 5** PWA for the UI, a **Rust** backend backed by **PostgreSQL**, and a **shared Rust library** compiled to WASM so both the server and the iPhone run the exact same budgeting math. Everything runs in **Podman** containers.

---

## 2. Terminology

* **Zero-based budgeting:** Every dollar you have is given a job (assigned to a category) until your unassigned balance hits $0.
* **Ready to Assign:** The pool of unallocated money available to distribute across your budget categories.
* **Rollover:** Unspent money left in a category at the end of a month carries forward into the next month (while overspending is handled explicitly according to cash vs. credit card rules).
* **Local-first:** The app reads and writes to local storage on your phone first so every action is instant, then syncs changes to the server in the background.

---

## 3. Detailed Design

### Project Layout
The repo is organized into three top-level folders managed by a root `Cargo.toml` workspace and `compose.yml`:
* `client/` — Svelte 5 + TypeScript + Tailwind CSS PWA.
* `server/` — Rust gRPC-Web server + PostgreSQL database layer.
* `shared/` — Shared budgeting engine (`budget-core`), its browser wrapper (`budget-wasm`), and API contracts (`proto/`).

### Shared Budgeting Engine (`shared/budget-core` & `shared/budget-wasm`)
* All money is stored as whole-cent integers (`i64`) to avoid floating-point rounding bugs.
* `budget-core` is pure Rust with no database or network code. It handles accounts, categories, transactions, splits, transfers, Ready to Assign, monthly rollovers, and overspending rules.
* `budget-wasm` wraps `budget-core` with `wasm-bindgen` so the PWA can run the exact same engine inside a **Web Worker**.

### Client PWA (`client/`)
* **UI:** Built with Svelte 5 (no Virtual DOM overhead) and Tailwind CSS, using virtualized lists for long transaction histories and GPU-composited animations for smooth iOS scrolling.
* **Offline & Speed:** On startup, the Web Worker loads your saved budget snapshot from **IndexedDB** into `budget-wasm` memory. Because a personal budget is only a few megabytes, every calculation and search runs in microseconds without touching the UI thread.
* **Sync:** New transactions and budget edits are applied locally right away and added to an offline queue. When online, the worker pushes queued changes and pulls updates from the server over gRPC-Web (`connect-es`).
* **iOS Polish:** Includes a Web App Manifest, Service Worker for offline app-shell caching, safe-area inset handling, and mobile-friendly inputs (like a fast numeric keypad for transaction entry).

### Server & Database (`server/` & `shared/proto/`)
* **API:** Defined in `shared/proto/bujit.proto` and served by Rust using `tonic` + `tonic-web` (so iOS Safari can connect directly without an Envoy proxy).
* **Storage:** PostgreSQL accessed via `sqlx` (which checks SQL queries at compile time and manages migrations).
* **Runtime:** Containerized with Podman via `compose.yml` for local dev and single-stack self-hosting.

---

## 4. Security

Because this is a single-user personal app with no multi-user accounts yet, security focuses on protecting your financial data in transit and at rest:
* **Network isolation & HTTPS:** iOS PWAs and Service Workers require HTTPS. The server should run behind HTTPS on a private network (e.g., home LAN or Tailscale/WireGuard). If ever exposed publicly, it should sit behind a reverse proxy with authentication (or a simple shared secret token) before any public access is enabled.
* **Safe database queries:** Using `sqlx` parameterized queries prevents SQL injection by default.
* **Data durability:** PostgreSQL is the source of truth; regular database backups protect against phone loss or browser storage eviction.
* **Secrets:** Database credentials and config live in environment variables (never committed to git).

---

## 5. Testing Plan

* **Core Math Unit Tests (`shared/budget-core`):** Fast `cargo test` unit tests covering the tricky budgeting edge cases—Ready to Assign, backdated transactions, split categories, transfers, negative rollovers, and cash vs. credit card overspending.
* **Server Integration Tests (`server/`):** Automated Rust tests running against a test PostgreSQL instance to verify migrations, gRPC-Web endpoints, and sync behavior.
* **Client & Offline Tests (`client/`):**
  * Type-checking (`svelte-check`) and WASM build checks in CI.
  * End-to-end browser tests (e.g., Playwright) covering adding/editing transactions while offline, reloading the page, and syncing once reconnected.
