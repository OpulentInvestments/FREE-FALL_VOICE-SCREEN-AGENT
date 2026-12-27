import { invoke } from '@tauri-apps/api/core';
import type { AppNotes, NotesChange, PreviewRequest, PreviewRow, TaskDetail, TaskRequest, TaskSummary } from './generated/contracts';
import type { ModelAnswer, ModelProvider, ModelStatus, PlanAction, PlanStatus, UsagePeriods, VoiceProvider, VoiceStatus } from './generated/contracts';

export type ProviderKey = 'fireworks' | 'deepseek' | 'sarvam';

interface Commands {
  preview_commands: { request: { request: PreviewRequest }; response: PreviewRow[] };
  list_notes: { request: undefined; response: AppNotes[] };
  list_tasks: { request: undefined; response: TaskSummary[] };
  task_detail: { request: { request: TaskRequest }; response: TaskDetail | null };
  change_notes: { request: { change: NotesChange }; response: AppNotes[] };
  plan_status: { request: undefined; response: PlanStatus };
  plan_action: { request: { action: PlanAction }; response: PlanStatus };
  local_usage: { request: undefined; response: UsagePeriods };
  model_status: { request: undefined; response: ModelStatus };
  save_provider_key: { request: { provider: ProviderKey; key: string | null }; response: void };
  ask_model: { request: { provider: ModelProvider; text: string; requestId: number }; response: ModelAnswer };
  stop_model: { request: undefined; response: void };
  voice_status: { request: undefined; response: VoiceStatus };
  start_voice: { request: { provider: VoiceProvider }; response: void };
  finish_voice: { request: { provider: VoiceProvider; language: string }; response: string };
  stop_voice: { request: undefined; response: void };
  hide_main: { request: undefined; response: void };
}

function call<K extends keyof Commands>(command: K, args: Commands[K]['request']) {
  return invoke<Commands[K]['response']>(command, args);
}

export const previewCommands = (source: string) => call('preview_commands', { request: { source } });
export const listNotes = () => call('list_notes', undefined);
export const listTasks = () => call('list_tasks', undefined);
export const taskDetail = (request: TaskRequest) => call('task_detail', { request });
export const changeNotes = (change: NotesChange) => call('change_notes', { change });
export const planStatus = () => call('plan_status', undefined);
export const planAction = (action: PlanAction) => call('plan_action', { action });
export const localUsage = () => call('local_usage', undefined);
export const modelStatus = () => call('model_status', undefined);
export const saveProviderKey = (provider: ProviderKey, key: string | null) => call('save_provider_key', { provider, key });
export const askModel = (provider: ModelProvider, text: string, requestId: number) => call('ask_model', { provider, text, requestId });
export const stopModel = () => call('stop_model', undefined);
export const voiceStatus = () => call('voice_status', undefined);
export const startVoice = (provider: VoiceProvider) => call('start_voice', { provider });
export const finishVoice = (provider: VoiceProvider, language: string) => call('finish_voice', { provider, language });
export const stopVoice = () => call('stop_voice', undefined);
export const hideMain = () => call('hide_main', undefined);

export function wasCancelled(error: unknown): boolean {
  return typeof error === 'object' && error !== null && 'code' in error && error.code === 'cancelled';
}

export function errorMessage(error: unknown): string {
  if (typeof error === 'object' && error !== null && 'message' in error && typeof error.message === 'string') {
    return error.message;
  }
  return 'The desktop operation could not finish. Try again.';
}
