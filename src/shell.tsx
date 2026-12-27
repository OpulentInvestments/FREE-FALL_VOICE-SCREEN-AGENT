import { listen } from '@tauri-apps/api/event';
import { ArrowLeft, ArrowUp, Braces, Brain, CircleHelp, CreditCard, History, Mic, NotebookPen, Settings2, Shield, Square, X } from 'lucide-react';
import { useCallback, useEffect, useEffectEvent, useRef, useState } from 'react';
import type { FormEvent, KeyboardEvent } from 'react';
import { askModel, errorMessage, finishVoice, hideMain, modelStatus, saveProviderKey, startVoice, stopModel, stopVoice, voiceStatus, wasCancelled } from './bridge';
import type { ProviderKey } from './bridge';
import { Notes, Preview } from './details';
import type { ModelProvider, ModelStatus, VoiceProvider, VoiceStatus } from './generated/contracts';
import { TaskHistory } from './history';
import { PlanPage } from './plan';
import { Button } from './ui/button';
import { colors, Flower } from './ui/flower';
import type { Color } from './ui/flower';

const pages = [
  ['General', Settings2], ['AI model', Brain], ['Plan', CreditCard], ['Memory', NotebookPen],
  ['Voice', Mic], ['Safety', Shield], ['About', CircleHelp],
] as const;
type Page = typeof pages[number][0];
type Screen = 'ask' | 'settings' | 'history' | 'welcome';
type Look = 'system' | 'light' | 'dark';
type Work = 'idle' | 'asking' | 'starting' | 'recording' | 'transcribing';
const modelNames = { plan: 'Xenode Ease plan', fireworks: 'DeepSeek on Fireworks', deepseek: 'DeepSeek API', local: 'Local model' };
const languages: readonly (readonly [string, string])[] = [
  ['auto', 'Automatic'], ['en', 'English'], ['hi', 'Hindi'], ['ta', 'Tamil'], ['te', 'Telugu'],
  ['bn', 'Bengali'], ['gu', 'Gujarati'], ['kn', 'Kannada'], ['ml', 'Malayalam'], ['mr', 'Marathi'],
  ['or', 'Odia'], ['pa', 'Punjabi'], ['ur', 'Urdu'], ['as', 'Assamese'], ['ne', 'Nepali'],
  ['sd', 'Sindhi'], ['sa', 'Sanskrit'], ['ks', 'Kashmiri'], ['kok', 'Konkani'], ['sat', 'Santali'],
  ['mni', 'Manipuri'], ['brx', 'Bodo'], ['mai', 'Maithili'], ['doi', 'Dogri'],
];
const workLabel: Record<Work, string> = {
  idle: 'Ready', asking: 'Thinking', starting: 'Opening microphone', recording: 'Listening', transcribing: 'Writing what you said',
};

function useSetting<T extends string>(key: string, defaultValue: T, options: readonly T[]) {
  const [value, setValue] = useState<T>(() => {
    const saved = localStorage.getItem(key);
    return options.find(option => option === saved) ?? defaultValue;
  });
  useEffect(() => { localStorage.setItem(key, value); }, [key, value]);
  return [value, setValue] as const;
}

function KeyField({ provider, present, onSave }: { provider: ProviderKey; present: boolean; onSave: () => void }) {
  const [secret, setSecret] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [failure, setFailure] = useState('');
  async function save(value: string | null) {
    setBusy(true);
    setNotice('');
    setFailure('');
    try {
      await saveProviderKey(provider, value);
      setSecret('');
      setNotice(value ? 'Key saved.' : 'Saved key removed.');
      onSave();
    } catch (error) {
      setFailure(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }
  return <form className="panel field-stack" onSubmit={(event) => { event.preventDefault(); void save(secret); }}>
    <label htmlFor="provider-key">API key</label>
    <div className="control-row">
      <input id="provider-key" type="password" spellCheck={false} autoComplete="off" maxLength={2048}
        placeholder={present ? 'Key is configured' : 'Paste your key'} value={secret} onChange={e => setSecret(e.currentTarget.value)} />
      <Button type="submit" disabled={busy || !secret.trim()}>Save key</Button>
      {present && <Button type="button" variant="secondary" disabled={busy} onClick={() => { void save(null); }}>Remove saved key</Button>}
    </div>
    {notice && <p role="status">{notice}</p>}
    {failure && <p className="error" role="alert">{failure}</p>}
  </form>;
}

export function Shell() {
  const [screen, setScreen] = useState<Screen>('ask');
  const [page, setPage] = useState<Page>('General');
  const [step, setStep] = useState(0);
  const [look, setLook] = useSetting<Look>('look', 'system', ['system', 'light', 'dark']);
  const [color, setColor] = useSetting<Color>('color', 'lavender', Object.keys(colors) as Color[]);
  const [model, setModel] = useSetting<ModelProvider>('model', 'plan', ['plan', 'fireworks', 'deepseek', 'local']);
  const [voice, setVoice] = useSetting<VoiceProvider>('voice', 'plan', ['plan', 'sarvam', 'local']);
  const [language, setLanguage] = useSetting('language', 'auto', languages.map(([code]) => code));
  const [models, setModels] = useState<ModelStatus | null>(null);
  const [voices, setVoices] = useState<VoiceStatus | null>(null);
  const [text, setText] = useState('');
  const [answer, setAnswer] = useState('');
  const [error, setError] = useState('');
  const [copied, setCopied] = useState(false);
  const [work, setWork] = useState<Work>('idle');
  const [notesChanged, setNotesChanged] = useState(false);
  const composer = useRef<HTMLInputElement>(null);
  const operation = useRef(0);
  const streaming = useRef<number | null>(null);
  const talk = useRef<{ ready: boolean; released: boolean } | null>(null);
  const escapeTime = useRef<number | null>(null);
  const voiceButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    const system = matchMedia('(prefers-color-scheme: dark)');
    const apply = () => { document.documentElement.dataset.look = look === 'system' ? (system.matches ? 'dark' : 'light') : look; };
    apply();
    document.documentElement.dataset.color = color;
    system.addEventListener('change', apply);
    return () => system.removeEventListener('change', apply);
  }, [look, color]);

  const refresh = useCallback(() => {
    void modelStatus().then(setModels, () => setModels(null));
    void voiceStatus().then(setVoices, () => setVoices(null));
  }, []);
  useEffect(refresh, [refresh]);

  const toComposer = useCallback(() => {
    setScreen('ask');
    requestAnimationFrame(() => composer.current?.focus());
  }, []);

  useEffect(() => {
    if (screen === 'ask') composer.current?.focus();
  }, [screen]);

  useEffect(() => {
    const focus = listen('focus-composer', toComposer);
    const stopped = listen('work-stopped', () => {
      operation.current += 1;
      streaming.current = null;
      talk.current = null;
      setWork('idle');
    });
    const progress = listen<[number, string]>('model-answer', ({ payload: [id, chunk] }) => {
      if (streaming.current === id) setAnswer(answer => answer + chunk);
    });
    return () => {
      void focus.then(unlisten => unlisten(), () => {});
      void stopped.then(unlisten => unlisten(), () => {});
      void progress.then(unlisten => unlisten(), () => {});
    };
  }, [toComposer]);

  function settings(target: Page = 'General') {
    if (work === 'starting' || work === 'recording' || work === 'transcribing') stop();
    setPage(target);
    setScreen('settings');
  }

  function stop() {
    operation.current += 1;
    streaming.current = null;
    talk.current = null;
    setWork('idle');
    void Promise.allSettled([stopModel(), stopVoice()]);
  }

  function esc(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.repeat) return;
    const now = performance.now();
    if (work !== 'idle') {
      if (escapeTime.current !== null && now - escapeTime.current < 650) {
        stop();
        escapeTime.current = null;
      } else {
        escapeTime.current = now;
      }
    } else if (screen !== 'ask') {
      toComposer();
    }
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    const request = text.trim();
    if (!request || work !== 'idle') return;
    if (/^(?:(?:show|check|open) (?:my )?)?(?:plan|credits|credit balance|credit usage|usage)$/iu.test(request)) {
      settings('Plan');
      setText('');
      return;
    }
    if (models && !models[model]) {
      settings('AI model');
      return;
    }
    const id = ++operation.current;
    streaming.current = id;
    setAnswer('');
    setCopied(false);
    setError('');
    setWork('asking');
    try {
      const result = await askModel(model, request, id);
      if (operation.current === id) {
        setAnswer(result.text);
        setText('');
      }
    } catch (failure) {
      if (operation.current === id && !wasCancelled(failure)) {
        setAnswer('');
        setError(errorMessage(failure));
      }
    } finally {
      if (operation.current === id) {
        streaming.current = null;
        setWork('idle');
      }
    }
  }

  const finishRecording = useCallback(async () => {
    talk.current = null;
    const id = ++operation.current;
    setWork('transcribing');
    try {
      const result = await finishVoice(voice, language);
      if (operation.current === id) {
        if (result) setText(result);
        else setError('No speech was recognized. Try again.');
        requestAnimationFrame(() => composer.current?.focus());
      }
    } catch (failure) {
      if (operation.current === id && !wasCancelled(failure)) setError(errorMessage(failure));
    } finally {
      if (operation.current === id) setWork('idle');
    }
  }, [voice, language]);

  useEffect(() => {
    if (work !== 'recording') return;
    const timer = window.setTimeout(() => { void finishRecording(); }, 30_000);
    return () => window.clearTimeout(timer);
  }, [work, finishRecording]);

  async function toggleRecording(held = false) {
    if (work === 'recording') {
      await finishRecording();
      return;
    }
    if (work !== 'idle' || talk.current) return;
    if (voices && !voices[voice]) {
      settings('Voice');
      return;
    }
    const id = ++operation.current;
    if (held) talk.current = { ready: false, released: false };
    setError('');
    setWork('starting');
    try {
      await startVoice(voice);
      if (operation.current === id) {
        if (talk.current?.released) {
          await finishRecording();
          return;
        }
        if (talk.current) talk.current.ready = true;
        setWork('recording');
        voiceButton.current?.focus();
      }
    } catch (failure) {
      if (operation.current === id) {
        talk.current = null;
        setError(errorMessage(failure));
        setWork('idle');
      }
    }
  }

  const onTalkShortcut = useEffectEvent((pressed: boolean) => {
    if (pressed) {
      if (work === 'idle') void toggleRecording(true);
      return;
    }
    if (!talk.current) return;
    if (talk.current.ready) void finishRecording();
    else talk.current.released = true;
  });

  useEffect(() => {
    const shortcut = listen<boolean>('talk-shortcut', ({ payload }) => onTalkShortcut(payload));
    return () => { void shortcut.then(unlisten => unlisten(), () => {}); };
  }, []);

  async function copyAnswer() {
    try {
      await navigator.clipboard.writeText(answer);
      setCopied(true);
    } catch {
      setError('Clipboard access is unavailable.');
    }
  }

  return <main className={screen === 'ask' ? 'command-window' : 'sheet'} onKeyDown={esc}>
    {screen === 'ask' ? <>
      <header className="command-title">
        <span>Xenode Ease</span>
        <nav aria-label="Desktop">
          <button className="icon-button" type="button" title="History" aria-label="Task history" onClick={() => { if (work !== 'idle') stop(); setScreen('history'); }}><History size={17} aria-hidden /></button>
          <button className="icon-button" type="button" title="Settings" aria-label="Settings" onClick={() => settings()}><Settings2 size={17} aria-hidden /></button>
          <button className="icon-button" type="button" title="Hide" aria-label="Hide Xenode Ease" onClick={() => { stop(); void hideMain(); }}><X size={17} aria-hidden /></button>
        </nav>
      </header>
      <div className="companion">
        <button type="button" className="flower-button" title="Ask Xenode Ease" aria-label="Focus the command field" onClick={toComposer}>
          <Flower color={color} active={work !== 'idle'} />
        </button>
        <div className="status-pill" role="status">
          {work === 'idle' && models && !models[model] ? 'Choose an AI model' : workLabel[work]}
          {work !== 'idle' && <button className="stop-dot" type="button" title="Stop" aria-label="Stop" onClick={stop}><Square size={12} fill="currentColor" aria-hidden /></button>}
        </div>
      </div>
      <form className="composer" onSubmit={(event) => { void submit(event); }}>
        <button ref={voiceButton} type="button" className={work === 'recording' ? 'round-control recording' : 'round-control'} aria-label={work === 'recording' ? 'Finish recording' : 'Record voice'}
          title={work === 'recording' ? 'Finish recording' : 'Record voice'} disabled={work !== 'idle' && work !== 'recording'}
          onClick={() => { void toggleRecording(); }}>{work === 'recording' ? <Square size={14} fill="currentColor" aria-hidden /> : <Mic size={16} aria-hidden />}</button>
        <input ref={composer} aria-label="Ask Xenode Ease" placeholder="Ask or type" maxLength={4000}
          value={text} readOnly={work !== 'idle'} onChange={(event) => setText(event.currentTarget.value)} />
        <button type="submit" className="round-control send" aria-label="Send request" title="Send request" disabled={!text.trim() || work !== 'idle'}><ArrowUp size={17} aria-hidden /></button>
      </form>
      <div className="command-options">
        <button type="button" onClick={() => settings('AI model')}>{modelNames[model]}</button>
        <span>Ask mode</span>
      </div>
      {error && <p className="error error-banner" role="alert">{error}</p>}
      {answer && <section className="answer-card" aria-label="Answer" aria-live="polite">
        <div className="panel-heading"><strong>Answer</strong><div>
          <button type="button" disabled={work === 'asking'} onClick={() => { void copyAnswer(); }}>{copied ? 'Copied' : 'Copy'}</button>
          <button type="button" disabled={work === 'asking'} onClick={() => setAnswer('')}>Dismiss</button>
        </div></div>
        <p>{answer}</p>
      </section>}
    </> : <>
      <header className="sheet-header">
        <button className="icon-button" type="button" onClick={toComposer} aria-label="Back to ask"><ArrowLeft size={18} aria-hidden /></button>
        <span>{screen === 'history' ? 'History' : screen === 'welcome' ? 'Set up Xenode Ease' : 'Settings'}</span>
      </header>
      {screen === 'history' ? <div className="sheet-page"><TaskHistory /></div> : screen === 'welcome' ? (
        <section className="sheet-page welcome field-stack" aria-labelledby="welcome-heading">
          <Flower color={color} active={false} />
          <h1 id="welcome-heading">{['Meet Xenode Ease', 'Choose your AI model', 'Try voice'][step]}</h1>
          {step === 0 && <p>Ask a question by typing or speaking. Your answer appears in the command window.</p>}
          {step === 1 && <>
            <p>Choose a plan or use your own API key. Text you send goes to your selected provider.</p>
            <Button variant="secondary" onClick={() => settings('AI model')}>Open AI model settings</Button>
          </>}
          {step === 2 && <>
            <p>Choose a speech provider to record. You can edit the transcript before you send it to the AI model.</p>
            <Button variant="secondary" onClick={() => settings('Voice')}>Open Voice settings</Button>
          </>}
          <div className="actions">
            {step > 0 && <Button variant="secondary" onClick={() => setStep(step - 1)}>Back</Button>}
            <Button onClick={step === 2 ? toComposer : () => setStep(step + 1)}>{['Get started', 'Continue', 'Done'][step]}</Button>
          </div>
        </section>
      ) : <div className="settings-layout">
        <nav aria-label="Settings" className="settings-nav">
          {pages.map(([label, Icon]) => <button key={label} type="button" aria-current={label === page ? 'page' : undefined}
            onClick={() => setPage(label)}><Icon size={16} aria-hidden />{label}</button>)}
        </nav>
        <section className="sheet-page field-stack" aria-label={page}>
          <h1>{page}</h1>
          {page === 'General' && <div className="panel field-stack">
            <div className="settings-row"><label htmlFor="appearance">Appearance</label>
              <select id="appearance" value={look} onChange={e => setLook(e.currentTarget.value as Look)}>
                <option value="system">System</option><option value="light">Light</option><option value="dark">Dark</option>
              </select>
            </div>
            <div className="settings-row"><label htmlFor="color">Color</label>
              <select id="color" value={color} onChange={e => setColor(e.currentTarget.value as Color)}>
                {Object.entries(colors).map(([key, value]) => <option key={key} value={key}>{value.name}</option>)}
              </select>
            </div>
            <div className="settings-row"><span>Getting started</span><Button variant="secondary" onClick={() => { setStep(0); setScreen('welcome'); }}>Open setup</Button></div>
          </div>}
          {page === 'AI model' && <>
            <div className="panel field-stack">
              <div className="settings-row"><label htmlFor="model-provider">Provider</label>
                <select id="model-provider" value={model} onChange={e => setModel(e.currentTarget.value as ModelProvider)}>
                  {Object.entries(modelNames).map(([key, name]) => <option key={key} value={key}>{name}</option>)}
                </select>
              </div>
              <p className="muted">{model === 'local'
                ? 'Local model requests go to the model server on this device. Set XENODE_EASE_LOCAL_MODEL to the installed model name.'
                : 'Requests typed into Ask are sent to the selected provider.'}</p>
            </div>
            {model === 'plan' && <Button variant="secondary" onClick={() => settings('Plan')}>Open Plan</Button>}
            {(model === 'fireworks' || model === 'deepseek') &&
              <KeyField key={model} provider={model} present={!!models?.[model]} onSave={refresh} />}
          </>}
          {page === 'Plan' && <PlanPage onAccountChange={refresh} />}
          {page === 'Memory' && <Notes changed={notesChanged} onChange={() => setNotesChanged(true)} />}
          {page === 'Voice' && <>
            <div className="panel field-stack">
              <div className="settings-row"><label htmlFor="voice-provider">Speech provider</label>
                <select id="voice-provider" value={voice} onChange={e => setVoice(e.currentTarget.value as VoiceProvider)}>
                  <option value="plan">Xenode Ease plan</option><option value="sarvam">Sarvam AI</option><option value="local">Local Whisper</option>
                </select></div>
              <div className="settings-row"><label htmlFor="voice-language">Language</label>
                <select id="voice-language" value={language} onChange={e => setLanguage(e.currentTarget.value)}>
                  {languages.map(([code, title]) => <option key={code} value={code}>{title}</option>)}
                </select></div>
              <p className="muted">{voice === 'local' ? 'Local Whisper transcribes your recording on this device. Start your Whisper server before recording.' :
                'Record up to 30 seconds. Finishing sends the recording for transcription so you can edit the words before sending a request.'}</p>
              <p className="muted">On systems with global shortcuts, hold Ctrl+Alt+Space to talk and release to transcribe.</p>
            </div>
            {voice === 'plan' && <Button variant="secondary" onClick={() => settings('Plan')}>Open Plan</Button>}
            {voice === 'sarvam' && <KeyField provider="sarvam" present={!!voices?.sarvam} onSave={refresh} />}
          </>}
          {page === 'Safety' && <>
            <div className="panel field-stack">
              <p>Use Stop in the command window or system tray. Press Escape twice while the command window has focus.</p>
              <p className="muted">On systems that support global shortcuts, Ctrl+Alt+X also stops activity.</p>
            </div>
            <details className="panel">
              <summary><Braces size={16} aria-hidden /> Command preview</summary>
              <Preview />
            </details>
          </>}
          {page === 'About' && <div className="panel field-stack">
            <strong>Xenode Ease</strong>
            <p className="muted">Windows, macOS, and Linux desktop</p>
          </div>}
        </section>
      </div>}
    </>}
  </main>;
}

