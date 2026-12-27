"""Shared with the PowerShell launcher. No desktop dependencies."""
import json

from xenode_paths import ROOT
PROFILES = json.loads((ROOT/'profiles.json').read_text('utf8'))
IDS = tuple(PROFILES)
MATE = 'ui-mate-9b'


def validated():
    try:
        return json.loads((ROOT/"models/ui-mate-validated.json").read_text("utf8"))==PROFILES[MATE] and available(MATE)
    except (OSError,ValueError):
        return False


def migrate(settings, passed=None):
    if passed is None:
        passed=validated()
    settings = dict(settings)
    if passed and not settings.get('mate_migrated'):
        settings.update(previous_model=settings.get('model','smart'), model=MATE, mate_migrated=True)
    if settings.get('model') not in PROFILES:
        settings['model'] = 'smart'
    return settings


def available(key):
    return all((ROOT/'models'/PROFILES[key][field]).is_file() for field in ('model','projector'))


def choose(preferred, failed=()):
    return next((k for k in (preferred,'smart','fast') if k not in failed and available(k)), None)
