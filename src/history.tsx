import { History as HistoryIcon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { errorMessage, listTasks, taskDetail } from './bridge';
import type { TaskDetail, TaskSummary } from './generated/contracts';

const date = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });

function formatTime(seconds: number) {
  const stamp = new Date(seconds * 1000);
  return Number.isNaN(stamp.getTime()) ? 'Time unavailable' : date.format(stamp);
}

export function TaskHistory() {
  const [items, setItems] = useState<TaskSummary[] | null>(null);
  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState<string | null>(null);
  const [detail, setDetail] = useState<TaskDetail | null>(null);
  const [listError, setListError] = useState('');
  const [detailError, setDetailError] = useState('');
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    let current = true;
    void listTasks().then(
      (tasks) => { if (current) setItems(tasks); },
      (failure: unknown) => { if (current) setListError(errorMessage(failure)); },
    );
    return () => { current = false; };
  }, []);

  useEffect(() => {
    if (selected === null) return;
    let current = true;
    void taskDetail({ id: selected })
      .then(
        (task) => {
          if (!current) return;
          setDetail(task);
          if (!task) setDetailError('This record is no longer available.');
        },
        (failure: unknown) => { if (current) setDetailError(errorMessage(failure)); },
      )
      .finally(() => { if (current) setLoading(false); });
    return () => { current = false; };
  }, [selected]);

  const filtered = items?.filter((task) => task.title.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase())).reverse();
  return (
    <>
      <header className="page-title">
        <h1>Task history</h1>
        <p>Read recent records from the existing local task database.</p>
      </header>
      <div className="two-column">
        <section className="panel field-stack" aria-labelledby="task-list">
          <h2 id="task-list">Recent tasks</h2>
          {items && items.length > 0 && (
            <>
              <label htmlFor="task-search">Search tasks</label>
              <input type="search" id="task-search" value={query} onChange={(event) => setQuery(event.currentTarget.value)} />
            </>
          )}
          {listError && <p className="error" role="alert">{listError}</p>}
          {!items && !listError && <p className="muted" role="status">Loading tasks…</p>}
          {items?.length === 0 && <div className="empty"><HistoryIcon size={23} aria-hidden />No saved tasks.</div>}
          {items && items.length > 0 && filtered?.length === 0 && <p className="muted">No tasks match that search.</p>}
          {filtered && filtered.length > 0 && (
            <ul className="history-list">
              {filtered.map((task) => (
                <li key={task.id}>
                  <button type="button" aria-pressed={selected === task.id} onClick={() => {
                    if (selected === task.id) return;
                    setDetail(null);
                    setDetailError('');
                    setLoading(true);
                    setSelected(task.id);
                  }}>
                    <strong>{task.title}</strong><span className="task-status">{task.status}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
        <section className="panel results" aria-labelledby="task-detail" aria-busy={loading}>
          <h2 id="task-detail">{detail?.task.title ?? 'Task details'}</h2>
          {detailError && <p className="error" role="alert">{detailError}</p>}
          {loading && <p className="muted" role="status">Loading task details…</p>}
          {selected === null && <div className="empty">Select a task to see its notes and activity.</div>}
          {detail && (
            <>
              {detail.notes.length > 0 && <ul className="note-lines">{detail.notes.map((note, index) => <li key={index}>{note}</li>)}</ul>}
              {detail.events.length > 0 && (
                <ol className="row-list">
                  {detail.events.map((event, index) => (
                    <li key={index}>
                      <div className="panel-heading"><strong>{event.kind.replaceAll('_', ' ')}</strong><time className="muted">{formatTime(event.created)}</time></div>
                      {event.text && <p>{event.text}</p>}
                    </li>
                  ))}
                </ol>
              )}
              {detail.notes.length === 0 && detail.events.length === 0 && <p className="muted">This task has no saved notes or activity.</p>}
            </>
          )}
        </section>
      </div>
    </>
  );
}
