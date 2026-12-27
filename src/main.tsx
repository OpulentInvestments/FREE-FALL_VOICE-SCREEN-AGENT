import { ArrowRight, Braces, FileText, History as HistoryIcon, NotebookPen } from 'lucide-react';
import { StrictMode, useEffect, useState } from 'react';
import type { FormEvent } from 'react';
import { createRoot } from 'react-dom/client';
import { changeNotes, errorMessage, listNotes, previewCommands } from './bridge';
import type { AppNotes, NotesChange, PreviewRow } from './generated/contracts';
import mark from './mark.png';
import { TaskHistory } from './history';
import { Button } from './ui/button';
import './styles.css';

type Screen = 'preview' | 'notes' | 'history';

function App() {
  const [screen, setScreen] = useState<Screen>('preview');
  const [notesVisited, setNotesVisited] = useState(false);
  const [notesChanged, setNotesChanged] = useState(false);
  return (
    <div className="desktop">
      <a className="skip-link" href="#workspace">Skip to content</a>
      <aside className="sidebar">
        <div className="brand"><img src={mark} alt="" width="34" height="34" /><span>Xenode Ease</span></div>
        <nav aria-label="Workspace">
          <button type="button" aria-current={screen === 'preview' ? 'page' : undefined} onClick={() => setScreen('preview')}><Braces size={17} aria-hidden />Command preview</button>
          <button type="button" aria-current={screen === 'notes' ? 'page' : undefined} onClick={() => { setNotesVisited(true); setScreen('notes'); }}><NotebookPen size={17} aria-hidden />App notes</button>
          <button type="button" aria-current={screen === 'history' ? 'page' : undefined} onClick={() => setScreen('history')}><HistoryIcon size={17} aria-hidden />Task history</button>
        </nav>
      </aside>
      <main id="workspace" className="workspace" tabIndex={-1}>
        <div hidden={screen !== 'preview'}><Preview /></div>
        {notesVisited && <div hidden={screen !== 'notes'}><Notes changed={notesChanged} onChange={() => setNotesChanged(true)} /></div>}
        {screen === 'history' && <TaskHistory />}
      </main>
    </div>
  );
}

function Preview() {
  const [source, setSource] = useState('');
  const [rows, setRows] = useState<PreviewRow[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError('');
    setBusy(true);
    setRows(null);
    try {
      setRows(await previewCommands(source));
    } catch (failure) {
      setError(errorMessage(failure));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <header className="page-title">
        <h1>Command preview</h1>
        <p>Check Windows command lines locally before they are run. This preview posts no input.</p>
      </header>
      <div className="two-column">
        <form className="panel field-stack" onSubmit={(event) => { void submit(event); }}>
          <label htmlFor="command-source">Command lines</label>
          <textarea id="command-source" className="command-input" spellCheck={false} rows={10} value={source} onChange={(event) => setSource(event.currentTarget.value)} placeholder={'One command per line\n\npress ctrl+shift+tab\nscroll 640 360 0 -480'} required disabled={busy} />
          <div className="actions"><Button type="submit" disabled={busy || source.trim() === ''}>{busy ? 'Checking…' : 'Preview commands'}<ArrowRight size={16} aria-hidden /></Button></div>
        </form>
        <section className="panel results" aria-labelledby="preview-results" aria-busy={busy}>
          <h2 id="preview-results">Results</h2>
          {error ? <p role="alert" className="error">{error}</p> : null}
          {busy ? <p role="status" className="muted">Checking command lines…</p> : null}
          {!rows && !busy && !error && <div className="empty"><Braces size={23} aria-hidden />Validated commands will appear here.</div>}
          {rows?.length === 0 && <p role="status" className="muted">No command lines.</p>}
          {rows && rows.length > 0 && (
            <ol className="row-list">
              {rows.map((row) => (
                <li key={row.line}>
                  <div className="row-heading"><span className="line-number">{row.line}</span><code>{row.result?.raw ?? row.input}</code></div>
                  {row.result === null ? <p className="muted">No command recognized.</p>
                    : 'rejected' in row.result ? <p className="error">{row.result.reason}</p>
                      : <p className="muted">{row.result.verb}</p>}
                </li>
              ))}
            </ol>
          )}
        </section>
      </div>
    </>
  );
}

function Notes({ changed, onChange }: { changed: boolean; onChange: () => void }) {
  const [notes, setNotes] = useState<AppNotes[] | null>(null);
  const [app, setApp] = useState('');
  const [text, setText] = useState('');
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState('');
  const [confirm, setConfirm] = useState<{ app: string } | 'all' | null>(null);

  useEffect(() => {
    let current = true;
    async function load() {
      try {
        const result = await listNotes();
        if (current) setNotes(result);
      } catch (failure) {
        if (current) setError(errorMessage(failure));
      } finally {
        if (current) setBusy(false);
      }
    }
    void load();
    return () => { current = false; };
  }, []);

  async function save(change: NotesChange) {
    setBusy(true);
    setError('');
    try {
      setNotes(await changeNotes(change));
      onChange();
      setConfirm(null);
      if (change.action === 'add') setText('');
    } catch (failure) {
      setError(errorMessage(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <header className="page-title"><h1>App notes</h1><p>Keep short instructions for a specific Windows app. Notes are stored on this PC.</p></header>
      {error && <p className="error error-banner" role="alert">{error}</p>}
      {changed && !busy && !error && <p className="sr-only" role="status">Notes saved.</p>}
      <div className="two-column">
        <form className="panel field-stack" onSubmit={(event) => { event.preventDefault(); void save({ action: 'add', app, text }); }}>
          <h2>Add a note</h2>
          <label htmlFor="app-name">App name</label>
          <input id="app-name" value={app} onChange={(event) => setApp(event.currentTarget.value)} placeholder="For example, Notepad" required disabled={busy || notes === null} />
          <label htmlFor="note-text">Note</label>
          <input id="note-text" value={text} onChange={(event) => setText(event.currentTarget.value)} placeholder="One line, up to 200 characters" required disabled={busy || notes === null} />
          <div className="actions"><Button type="submit" disabled={busy || notes === null || !app.trim() || !text.trim()}>{busy ? 'Please wait…' : 'Add note'}</Button></div>
        </form>
        <section className="panel results" aria-labelledby="notes-list" aria-busy={busy}>
          <div className="panel-heading">
            <h2 id="notes-list">Saved notes</h2>
            {notes && notes.length > 0 && <Button variant="secondary" disabled={busy} onClick={() => setConfirm('all')}>Clear all</Button>}
          </div>
          {confirm && (
            <div className="confirmation" role="group" aria-label="Confirm removal">
              <p>{confirm === 'all' ? 'Remove all app notes?' : `Remove every note for ${confirm.app}?`}</p>
              <div className="actions">
                <Button variant="secondary" disabled={busy} onClick={() => setConfirm(null)}>Cancel</Button>
                <Button variant="danger" disabled={busy} onClick={() => { void save(confirm === 'all' ? { action: 'clear' } : { action: 'remove', app: confirm.app }); }}>Remove</Button>
              </div>
            </div>
          )}
          {notes === null && busy && <p className="muted" role="status">Loading notes…</p>}
          {notes?.length === 0 && <div className="empty"><FileText size={23} aria-hidden />No saved notes.</div>}
          {notes && notes.length > 0 && (
            <ul className="row-list">
              {notes.map((entry) => (
                <li key={entry.app}>
                  <div className="panel-heading"><h3>{entry.app}</h3><Button variant="danger" disabled={busy} aria-label={`Remove notes for ${entry.app}`} onClick={() => setConfirm({ app: entry.app })}>Remove</Button></div>
                  <ul className="note-lines">{entry.lines.map((line, index) => <li key={index}>{line}</li>)}</ul>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>
    </>
  );
}

const root = document.getElementById('root');
if (root) createRoot(root).render(<StrictMode><App /></StrictMode>);
