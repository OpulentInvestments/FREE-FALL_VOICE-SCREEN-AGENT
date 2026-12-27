import { describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { changeNotes, errorMessage, listNotes, listTasks, previewCommands, taskDetail } from './bridge';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

describe('desktop command bridge', () => {
  it('keeps the arguments for preview and notes at the invoke boundary', async () => {
    const invokeMock = vi.mocked(invoke);
    invokeMock.mockResolvedValue([]);
    await previewCommands('press ctrl+t');
    await listNotes();
    await listTasks();
    await taskDetail({ id: '9007199254740993' });
    await changeNotes({ action: 'add', app: 'Mail', text: 'Use plain text.' });
    expect(invokeMock.mock.calls).toEqual([
      ['preview_commands', { request: { source: 'press ctrl+t' } }],
      ['list_notes', undefined],
      ['list_tasks', undefined],
      ['task_detail', { request: { id: '9007199254740993' } }],
      ['change_notes', { change: { action: 'add', app: 'Mail', text: 'Use plain text.' } }],
    ]);
  });

  it('shows Rust errors and replaces unstructured failures with a useful message', () => {
    expect(errorMessage({ code: 'conflict', message: 'Mail already has that note' })).toBe('Mail already has that note');
    expect(errorMessage(null)).toContain('Try again.');
  });
});
