import { invoke } from '@tauri-apps/api/core';
import type { AppNotes, NotesChange, PreviewRequest, PreviewRow, TaskDetail, TaskRequest, TaskSummary } from './generated/contracts';

interface Commands {
  preview_commands: { request: { request: PreviewRequest }; response: PreviewRow[] };
  list_notes: { request: undefined; response: AppNotes[] };
  list_tasks: { request: undefined; response: TaskSummary[] };
  task_detail: { request: { request: TaskRequest }; response: TaskDetail | null };
  change_notes: { request: { change: NotesChange }; response: AppNotes[] };
}

function call<K extends keyof Commands>(command: K, args: Commands[K]['request']) {
  return invoke<Commands[K]['response']>(command, args);
}

export const previewCommands = (source: string) => call('preview_commands', { request: { source } });
export const listNotes = () => call('list_notes', undefined);
export const listTasks = () => call('list_tasks', undefined);
export const taskDetail = (request: TaskRequest) => call('task_detail', { request });
export const changeNotes = (change: NotesChange) => call('change_notes', { change });

export function errorMessage(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string') {
    return error.message;
  }
  return 'The desktop operation could not finish. Try again.';
}
