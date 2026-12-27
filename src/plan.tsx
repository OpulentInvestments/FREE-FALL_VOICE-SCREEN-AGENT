import { useCallback, useEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';
import { errorMessage, localUsage, planAction, planStatus } from './bridge';
import type { Offer, PlanAction, PlanStatus, Usage, UsagePeriods } from './generated/contracts';
import { Button } from './ui/button';

const rupees = new Intl.NumberFormat('en-IN', { currency: 'INR', style: 'currency', maximumFractionDigits: 2 });
const count = new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 });

function date(value: string | null): string {
  if (!value) return '';
  const parsed = new Date(value);
  return Number.isNaN(parsed.getTime()) ? '' : parsed.toLocaleDateString();
}

function UsageLine({ label, usage }: { label: string; usage: Usage }) {
  return <div className="settings-row"><span>{label}</span><span>
    {count.format(usage.aiRequests)} requests · {count.format(usage.speechSeconds)} s of speech · {count.format(usage.credits)} credits
  </span></div>;
}

function OfferRow({ offer, monthly, busy, checkout }: { offer: Offer; monthly?: boolean; busy: boolean; checkout: () => void }) {
  return <div className="settings-row">
    <div><strong>{offer.name}</strong><p className="muted">{count.format(offer.credits)} credits · {rupees.format(offer.pricePaise / 100)}{monthly ? ' / month' : ''}</p></div>
    <Button variant="secondary" disabled={busy} onClick={checkout}>{monthly ? 'Subscribe' : 'Buy credits'}</Button>
  </div>;
}

export function PlanPage({ onAccountChange }: { onAccountChange: () => void }) {
  const [status, setStatus] = useState<PlanStatus | null>(null);
  const [usage, setUsage] = useState<UsagePeriods | null>(null);
  const [usageError, setUsageError] = useState('');
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState('');
  const [promo, setPromo] = useState('');
  const [confirm, setConfirm] = useState<'cancel' | 'disconnect' | null>(null);
  const pending = useRef(false);

  const refresh = useCallback(async (action?: PlanAction, quiet = false) => {
    if (pending.current) return;
    pending.current = true;
    if (!quiet) setBusy(true);
    try {
      const next = action ? await planAction(action) : await planStatus();
      setError('');
      const refreshFollowedMutation = action?.action === 'cancel' || action?.action === 'redeem';
      setStatus(current => refreshFollowedMutation && !next.account && current?.account
        ? { ...next, account: current.account }
        : next);
      if (action?.action === 'redeem') setPromo('');
      if (action?.action === 'disconnect' || action?.action === 'check_link' && next.account) onAccountChange();
    } catch (failure) {
      if (!quiet) setError(errorMessage(failure));
    } finally {
      pending.current = false;
      if (!quiet) setBusy(false);
    }
  }, [onAccountChange]);

  useEffect(() => {
    void refresh();
    void localUsage().then(setUsage, failure => setUsageError(errorMessage(failure)));
  }, [refresh]);

  const linkCode = status?.link_code;
  const account = status?.account;
  useEffect(() => {
    if (!linkCode) return;
    const timer = window.setInterval(() => { void refresh({ action: 'check_link' }, true); }, 3000);
    return () => window.clearInterval(timer);
  }, [linkCode, refresh]);
  useEffect(() => {
    if (!account) return;
    const check = () => { void refresh(undefined, true); };
    window.addEventListener('focus', check);
    return () => window.removeEventListener('focus', check);
  }, [account, refresh]);

  function redeem(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    void refresh({ action: 'redeem', code: promo });
  }

  return <div className="field-stack">
    {error && <p className="error" role="alert">{error}</p>}
    {status?.notice && <p className="muted" role="status">{status.notice}</p>}
    {busy && !status && <p role="status">Loading plan…</p>}
    {status?.available === false && <p className="muted">The plan service is unavailable for this installation.</p>}
    {status?.available && !linkCode && !account && <div className="panel field-stack">
      <p>Connect your Xenode Ease account to use your plan and credits on this device.</p>
      <div className="actions"><Button disabled={busy} onClick={() => { void refresh({ action: 'connect' }); }}>Connect account</Button></div>
    </div>}
    {linkCode && <div className="panel field-stack">
      <p>Approve this device in your browser using the code below.</p>
      <code className="link-code">{linkCode}</code>
      <div className="actions">
        <Button variant="secondary" disabled={busy} onClick={() => { void refresh({ action: 'cancel_link' }); }}>Cancel</Button>
        <Button variant="secondary" disabled={busy} onClick={() => { void refresh({ action: 'reopen_link' }); }}>Open browser</Button>
        <Button disabled={busy} onClick={() => { void refresh({ action: 'check_link' }); }}>Check connection</Button>
      </div>
    </div>}
    {account && <>
      <div className="panel field-stack">
        <div className="settings-row">
          <div><strong>{account.name || 'Connected account'}</strong>{account.email && <p className="muted">{account.email}</p>}</div>
          <Button variant="secondary" disabled={busy} onClick={() => { void refresh(); }}>Refresh</Button>
        </div>
        <div className="settings-row"><span>Balance</span><strong>{account.unlimited ? 'Unlimited' : `${count.format(account.left)} credits`}</strong></div>
        {account.plan && <div className="settings-row">
          <div><strong>{account.plan.name}</strong><p className="muted">
            {account.plan.until && date(account.plan.until) ? `${account.plan.ends ? 'Ends' : 'Renews'} ${date(account.plan.until)}` : account.plan.status ?? ''}
          </p></div>
          {!account.plan.ends && <Button variant="secondary" disabled={busy} onClick={() => setConfirm('cancel')}>Cancel renewal</Button>}
        </div>}
        <UsageLine label="Today" usage={account.usage.today} />
        <UsageLine label="This month" usage={account.usage.month} />
        {account.grants.filter(grant => grant.left > 0).map((grant, index) => <div className="settings-row" key={index}>
          <span>{grant.source} credits</span><span>{count.format(grant.left)} left{date(grant.expiresAt) ? ` · expires ${date(grant.expiresAt)}` : ''}</span>
        </div>)}
      </div>
      {(account.plans.length > 0 || account.packs.length > 0) && <div className="panel field-stack">
        {account.plans.map(offer => <OfferRow key={offer.slug} offer={offer} monthly busy={busy} checkout={() => { void refresh({ action: 'subscribe', plan: offer.slug }); }} />)}
        {account.packs.map(offer => <OfferRow key={offer.slug} offer={offer} busy={busy} checkout={() => { void refresh({ action: 'top_up', pack: offer.slug }); }} />)}
      </div>}
      <form className="panel field-stack" onSubmit={redeem}>
        <label htmlFor="promo">Promo code</label>
        <div className="control-row"><input id="promo" value={promo} maxLength={60} onChange={event => setPromo(event.currentTarget.value)} />
          <Button type="submit" disabled={busy || !promo.trim()}>Redeem</Button>
        </div>
      </form>
      <div className="actions"><Button variant="secondary" disabled={busy} onClick={() => setConfirm('disconnect')}>Disconnect device</Button></div>
    </>}
    {confirm && <div className="panel field-stack" role="group" aria-label="Confirm plan change">
      <p>{confirm === 'cancel' ? 'Cancel renewal at the end of the current billing period?' : 'Disconnect this device from the Xenode Ease account?'}</p>
      <div className="actions">
        <Button variant="secondary" disabled={busy} onClick={() => setConfirm(null)}>Back</Button>
        <Button variant="danger" disabled={busy} onClick={() => { void refresh({ action: confirm }); setConfirm(null); }}>Confirm</Button>
      </div>
    </div>}
    {usageError && <p className="error" role="alert">{usageError}</p>}
    {usage && <div className="panel field-stack">
      <h2>Usage on this device</h2>
      <UsageLine label="Today" usage={usage.today} />
      <UsageLine label="This month" usage={usage.month} />
    </div>}
  </div>;
}

