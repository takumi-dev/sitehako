"""Prepare a Microsoft Store update on Windows CI, without submitting it."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]


def version(value):
    if not re.fullmatch(r'[1-9][0-9]{0,4}(?:\.(?:0|[1-9][0-9]{0,4})){2}\.0', value):
        raise ValueError('Expected a Store version like 1.0.3.0')
    parts = tuple(map(int, value.split('.')))
    if max(parts) > 65535:
        raise ValueError('Store version component exceeds 65535')
    return parts


def identity(package):
    with ZipFile(package) as z:
        if z.namelist().count('AppxManifest.xml') != 1 or z.getinfo('AppxManifest.xml').file_size > 1048576:
            raise ValueError('Missing or ambiguous package manifest')
        xml = ET.fromstring(z.read('AppxManifest.xml'))
        item = xml.find('{*}Identity')
        app = xml.find('{*}Applications/{*}Application')
        if (item is None or item.get('ProcessorArchitecture') != 'x64' or app is None
                or app.get('Executable') != 'SiteHako.exe'
                or not {'SiteHako.exe', 'siteone-crawler.exe'} <= set(z.namelist())):
            raise ValueError('Expected the previous x64 SiteHako Store package')
        name = item.get('Name', '')
        publisher = item.get('Publisher', '')
        display = xml.findtext('{*}Properties/{*}PublisherDisplayName', '')
        if (name == 'SiteHako.LocalPreview' or not re.fullmatch(r'[A-Za-z0-9.-]{3,50}', name)
                or not re.fullmatch(r'CN=[a-fA-F0-9]{8}(?:-[a-fA-F0-9]{4}){3}-[a-fA-F0-9]{12}', publisher)
                or not display.strip() or display != display.strip() or not display.isprintable()):
            raise ValueError('Expected public Store identity fields, not a preview')
        return dict(store_identity=name, store_publisher=publisher, store_display_name=display,
                    store_version=item.get('Version', ''))


def update(previous, requested=None):
    fields = identity(previous)
    old = version(fields['store_version'])
    target = requested or f'{old[0]}.{old[1]}.{old[2]+1}.0'
    if version(target) <= old:
        raise ValueError('The new version must exceed the previously submitted version')
    return dict(fields, store_version=target)


def verify(folder, fields, commit):
    package = folder / 'SiteHako-store-x64.msix'
    digest = hashlib.sha256(package.read_bytes()).hexdigest()
    if ((folder / 'SHA256SUMS').read_text().strip() != digest + '  ' + package.name
            or (folder / 'commit.txt').read_text().strip() != commit or identity(package) != fields):
        raise ValueError('Package digest, source commit or identity mismatch')
    with ZipFile(package) as z:
        if z.testzip() or 'notices/rust-licenses.txt' not in z.namelist():
            raise ValueError('Corrupted MSIX or missing notices')
    return package


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('previous', type=Path, help='MSIX last submitted to Partner Center')
    parser.add_argument('--version', help='Override automatic build increment')
    parser.add_argument('--check', action='store_true', help='Check version and package locally only')
    parser.add_argument('--mac-archive', action='store_true', help='Also create a Mac ZIP in Actions')
    parser.add_argument('--resume', type=int, help='Collect a previous run without starting another')
    args = parser.parse_args()
    fields = update(args.previous, args.version)
    target = fields['store_version']
    print('Store update', target, 'x64', flush=True)
    if args.check:
        return
    os.chdir(ROOT)

    def run(*cmd, data=None):
        return subprocess.check_output(cmd, text=True, input=data).strip()

    if run('git', 'status', '--porcelain') or run('git', 'branch', '--show-current') != 'main':
        raise SystemExit('Use a clean main checkout')
    commit = run('git', 'rev-parse', 'HEAD')
    remote = run('git', 'remote', 'get-url', 'origin')
    match = re.fullmatch(r'(?:https://github.com/|git@github.com:)([\w.-]+/[\w.-]+?)(?:\.git)?', remote)
    if not match:
        raise SystemExit('Expected a github.com origin')
    repo = match[1]
    base = 'repos/' + repo
    output = ROOT / 'build/store' / target
    if output.exists():
        raise SystemExit(f'Already exists: {output}')
    run_id = args.resume
    if not run_id:
        if run('gh', 'api', base + '/commits/main', '--jq', '.sha') != commit:
            raise SystemExit('Push the reviewed main commit first')
        # Only the four public manifest fields are sent. Never upload the input package.
        result = run('gh', 'api', base + '/actions/workflows/test.yml/dispatches',
                     '-H', 'X-GitHub-Api-Version: 2026-03-10', '--input', '-',
                     data=json.dumps(dict(ref='main', inputs=dict(fields, mac_archive=args.mac_archive))))
        run_id = int(json.loads(result)['workflow_run_id'])
    print(f'https://github.com/{repo}/actions/runs/{run_id}', flush=True)
    print(f'To resume this build, append --resume {run_id}', flush=True)
    subprocess.run(['gh', 'run', 'watch', str(run_id), '-R', repo, '--exit-status',
                    '--interval', '30', '--compact'], check=True)
    info = json.loads(run('gh', 'api', base + '/actions/runs/' + str(run_id)))
    if (info['head_sha'], info['conclusion'], info['event'], info['path']) != (
            commit, 'success', 'workflow_dispatch', '.github/workflows/test.yml'):
        raise SystemExit('Unexpected workflow, result or commit')
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        run('gh', 'run', 'download', str(run_id), '-R', repo, '-n', 'SiteHako-Store-x64', '-D', tmp)
        package = verify(Path(tmp), fields, commit)
        output.mkdir()
        (output / 'run-id.txt').write_text(str(run_id) + '\n')
        for name in [package.name, 'SHA256SUMS', 'commit.txt']:
            (Path(tmp) / name).rename(output / name)
    print('Ready for Partner Center review. No submission made.')
    print(output / package.name)


if __name__ == '__main__':
    main()
