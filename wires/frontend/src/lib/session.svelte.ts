// Global app session state (role) + toasts.
import type { Role } from './types';

export const session = $state<{ role: Role | null; checked: boolean }>({ role: null, checked: false });

export function canEdit(): boolean {
  return session.role === 'edit';
}

export interface Toast {
  id: number;
  kind: 'error' | 'info';
  text: string;
}

export const toasts = $state<{ list: Toast[] }>({ list: [] });
let toastSeq = 1;

export function toast(text: string, kind: 'error' | 'info' = 'info', ms = 4000) {
  const id = toastSeq++;
  toasts.list.push({ id, kind, text });
  setTimeout(() => dismissToast(id), ms);
}

export function dismissToast(id: number) {
  const i = toasts.list.findIndex((t) => t.id === id);
  if (i >= 0) toasts.list.splice(i, 1);
}

/** Show an error toast for anything thrown by the api. */
export function toastError(e: unknown) {
  const msg = e instanceof Error ? e.message : String(e);
  toast(msg, 'error', Math.min(30000, 6000 + msg.length * 30));
}
