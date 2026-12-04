import type {invoke} from '@tauri-apps/api/core';

// Calls a command of the Rust side. The startup gives Tauri's `invoke`; a test gives a function that records the call.
export type Invoke = typeof invoke;
