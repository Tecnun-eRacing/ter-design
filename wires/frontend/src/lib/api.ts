// Typed fetch wrappers for the backend REST API.
import type {
  Connector,
  CreateConnector,
  CreateHarness,
  CreateNode,
  CreateWire,
  Harness,
  HarnessFull,
  ImportNodes,
  MeResp,
  Node,
  PatchConnector,
  PatchHarness,
  PatchNode,
  PatchPin,
  PatchWire,
  Pin,
  RevisionResp,
  Uuid,
  Wire,
} from './types';

export class ApiError extends Error {
  status: number;
  constructor(status: number, message: string) {
    super(message);
    this.status = status;
  }
}

let unauthorizedHandler: (() => void) | null = null;
/** Called on any 401 response (except the login call itself). */
export function onUnauthorized(fn: () => void) {
  unauthorizedHandler = fn;
}

async function request<T>(method: string, path: string, body?: unknown, opts: { noAuthRedirect?: boolean } = {}): Promise<T> {
  const init: RequestInit = { method, credentials: 'same-origin', headers: {} };
  if (body !== undefined) {
    (init.headers as Record<string, string>)['Content-Type'] = 'application/json';
    init.body = JSON.stringify(body);
  }
  let res: Response;
  try {
    res = await fetch(path, init);
  } catch (e) {
    throw new ApiError(0, 'Network error: ' + (e instanceof Error ? e.message : String(e)));
  }
  if (res.status === 401 && !opts.noAuthRedirect) {
    unauthorizedHandler?.();
  }
  const text = await res.text();
  let data: unknown = null;
  if (text) {
    try {
      data = JSON.parse(text);
    } catch {
      data = text;
    }
  }
  if (!res.ok) {
    let msg = `${res.status} ${res.statusText}`;
    if (data && typeof data === 'object' && 'error' in data && typeof (data as { error: unknown }).error === 'string') {
      msg = (data as { error: string }).error;
    } else if (typeof data === 'string' && data.length < 300) {
      msg = data || msg;
    }
    if (res.status === 403 && !msg) msg = 'Read-only access';
    throw new ApiError(res.status, msg);
  }
  return data as T;
}

const enc = encodeURIComponent;

export const api = {
  // auth
  login: (password: string) => request<MeResp>('POST', '/api/login', { password }, { noAuthRedirect: true }),
  me: () => request<MeResp>('GET', '/api/me', undefined, { noAuthRedirect: true }),
  logout: () => request<unknown>('POST', '/api/logout', undefined, { noAuthRedirect: true }),

  // harnesses
  listHarnesses: () => request<Harness[]>('GET', '/api/harnesses'),
  createHarness: (b: CreateHarness) => request<Harness>('POST', '/api/harnesses', b),
  getHarness: (id: Uuid) => request<Harness>('GET', `/api/harnesses/${enc(id)}`),
  patchHarness: (id: Uuid, b: PatchHarness) => request<Harness>('PATCH', `/api/harnesses/${enc(id)}`, b),
  deleteHarness: (id: Uuid) => request<unknown>('DELETE', `/api/harnesses/${enc(id)}`),
  duplicateHarness: (id: Uuid) => request<Harness>('POST', `/api/harnesses/${enc(id)}/duplicate`),
  full: (id: Uuid) => request<HarnessFull>('GET', `/api/harnesses/${enc(id)}/full`),
  revision: (id: Uuid) => request<RevisionResp>('GET', `/api/harnesses/${enc(id)}/revision`),
  importHarness: (exported: unknown) => request<Harness>('POST', '/api/harnesses/import', exported),
  exportUrl: (id: Uuid) => `/api/harnesses/${enc(id)}/export`,
  wiresCsvUrl: (id: Uuid) => `/api/harnesses/${enc(id)}/wires.csv`,

  // nodes
  createNode: (harnessId: Uuid, b: CreateNode) => request<Node>('POST', `/api/harnesses/${enc(harnessId)}/nodes`, b),
  patchNode: (id: Uuid, b: PatchNode) => request<Node>('PATCH', `/api/nodes/${enc(id)}`, b),
  deleteNode: (id: Uuid) => request<unknown>('DELETE', `/api/nodes/${enc(id)}`),
  importNodes: (harnessId: Uuid, b: ImportNodes) => request<Node[]>('POST', `/api/harnesses/${enc(harnessId)}/nodes/import`, b),

  // connectors / pins
  createConnector: (nodeId: Uuid, b: CreateConnector) => request<Connector>('POST', `/api/nodes/${enc(nodeId)}/connectors`, b),
  patchConnector: (id: Uuid, b: PatchConnector) => request<Connector>('PATCH', `/api/connectors/${enc(id)}`, b),
  deleteConnector: (id: Uuid) => request<unknown>('DELETE', `/api/connectors/${enc(id)}`),
  patchPin: (id: Uuid, b: PatchPin) => request<Pin>('PATCH', `/api/pins/${enc(id)}`, b),

  // wires
  createWire: (harnessId: Uuid, b: CreateWire) => request<Wire>('POST', `/api/harnesses/${enc(harnessId)}/wires`, b),
  patchWire: (id: Uuid, b: PatchWire) => request<Wire>('PATCH', `/api/wires/${enc(id)}`, b),
  deleteWire: (id: Uuid) => request<unknown>('DELETE', `/api/wires/${enc(id)}`),
};
