import type {
  ConvertRequest,
  ConvertResponse,
  WorkerRequestMessage,
  WorkerResponseMessage,
} from '../types';

type PendingRequest = {
  resolve: (value: ConvertResponse) => void;
  reject: (reason: Error) => void;
  timer: ReturnType<typeof setTimeout>;
};

const WORKER_TIMEOUT_MS = 30_000;

let workerInstance: Worker | null = null;
const pending = new Map<string, PendingRequest>();
let counter = 0;

function ensureWorker(): Worker {
  if (!workerInstance) {
    workerInstance = new Worker(new URL('../workers/converter.worker.ts', import.meta.url), {
      type: 'module',
    });

    workerInstance.onmessage = (event: MessageEvent<WorkerResponseMessage>) => {
      const msg = event.data;
      if (!msg || !msg.id) return;
      const entry = pending.get(msg.id);
      if (!entry) return;
      clearTimeout(entry.timer);
      pending.delete(msg.id);
      if (msg.ok && msg.data) {
        entry.resolve(msg.data);
      } else {
        entry.reject(new Error(msg.error || 'Unknown conversion error'));
      }
    };

    workerInstance.onerror = (event: ErrorEvent) => {
      const error = new Error(event.message || 'Web Worker crashed during pipeline conversion');
      for (const [id, entry] of pending.entries()) {
        clearTimeout(entry.timer);
        entry.reject(error);
        pending.delete(id);
      }
      workerInstance?.terminate();
      workerInstance = null;
    };
  }
  return workerInstance;
}

export function convertPipelineInWorker(request: ConvertRequest): Promise<ConvertResponse> {
  return new Promise<ConvertResponse>((resolve, reject) => {
    const id = `conv-${Date.now()}-${++counter}`;
    const worker = ensureWorker();

    const timer = setTimeout(() => {
      pending.delete(id);
      workerInstance?.terminate();
      workerInstance = null;
      reject(new Error('Pipeline conversion timed out after 30 seconds.'));
    }, WORKER_TIMEOUT_MS);

    pending.set(id, { resolve, reject, timer });

    const message: WorkerRequestMessage = {
      id,
      type: 'convert',
      payload: request,
    };
    worker.postMessage(message);
  });
}

export function resetConverterWorker(): void {
  for (const [, entry] of pending.entries()) {
    clearTimeout(entry.timer);
    entry.reject(new Error('Conversion cancelled'));
  }
  pending.clear();
  workerInstance?.terminate();
  workerInstance = null;
}
