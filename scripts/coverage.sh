#!/bin/bash
# Measure shipped Rust core lines only. Build in an isolated target directory.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p native/target
work="$(mktemp -d "$PWD/native/target/coverage.XXXXXXXX")"
if [[ -z "${LLVM_BIN:-}" ]]; then
  LLVM_BIN="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | awk '/host:/ {print $2}')/bin"
  if [[ ! -x "$LLVM_BIN/llvm-cov" ]] && command -v brew >/dev/null; then
    LLVM_BIN="$(brew --prefix llvm)/bin"
  fi
fi
[[ -x "$LLVM_BIN/llvm-cov" && -x "$LLVM_BIN/llvm-profdata" ]] || { echo 'Set LLVM_BIN to the directory with matching llvm-cov and llvm-profdata.'; exit 1; }
mkdir "$work/unit" "$work/integration"
export CARGO_TARGET_DIR="$work/target"
export LLVM_PROFILE_FILE="$work/build-%m.profraw"
export RUSTFLAGS="-C instrument-coverage"
cargo build --locked --manifest-path native/Cargo.toml
cargo test --no-run --locked --manifest-path native/Cargo.toml --message-format=json > "$work/objects.jsonl"
export LLVM_PROFILE_FILE="$work/unit/%m-%p.profraw"
cargo test --locked --manifest-path native/Cargo.toml --lib
export LLVM_PROFILE_FILE="$work/integration/%m-%p.profraw"
export SITEHAKO_TEST_CORE="$CARGO_TARGET_DIR/debug/sitehako-core"
node --test tests/engine.test.mjs
unit="$(python3 - "$work/objects.jsonl" <<'PY'
import json,sys
for line in open(sys.argv[1]):
    if line.startswith('{'):
        obj=json.loads(line)
        if obj.get('executable') and obj['profile']['test'] and 'lib' in obj['target']['kind']:
            print(obj['executable'])
PY
)"
for run in unit integration; do
    exe="$SITEHAKO_TEST_CORE"
    if [[ "$run" == unit ]]; then exe="$unit"; fi
    "$LLVM_BIN/llvm-profdata" merge -sparse "$work/$run/"*.profraw -o "$work/$run.profile"
    "$LLVM_BIN/llvm-cov" export "$exe" -instr-profile "$work/$run.profile" -format=lcov native/src/*.rs > "$work/$run.lcov"
done
python3 - "$work" <<'PY'
from pathlib import Path
import sys
total=hits=0
work=Path(sys.argv[1])
by_file={}
for kind in ['unit','integration']:
    for record in (work/(kind+'.lcov')).read_text().split('end_of_record'):
        lines=record.strip().splitlines()
        if not lines: continue
        src=Path(next(s[3:] for s in lines if s.startswith('SF:'))).resolve()
        if not src.is_relative_to(Path('native/src').resolve()): continue
        boundary=next((i for i,s in enumerate(src.read_text().splitlines(),1) if s=='#[cfg(test)]'),sys.maxsize)
        counts=by_file.setdefault(src,{})
        for line in lines:
            if line.startswith('DA:'):
                n,v=map(int,line[3:].split(',')[:2])
                if n<boundary: counts[n]=counts.get(n,0)+v
with (work/'core.lcov').open('w') as out:
    for src,counts in by_file.items():
        covered=sum(v>0 for v in counts.values())
        print('SF:'+str(src),file=out)
        for i,v in sorted(counts.items()): print(f'DA:{i},{v}',file=out)
        print(f'LF:{len(counts)}\nLH:{covered}\nend_of_record',file=out)
        hits+=covered
        total+=len(counts)
        print(f'{src.name}: {covered} / {len(counts)}')
if not total or set(by_file)!=set(Path('native/src').resolve().rglob('*.rs')):
    sys.exit('Missing coverage for a Rust source file')
print(f'Rust core lines: {hits} / {total} = {100*hits/total:.2f}%')
if sys.platform == 'darwin' and hits*100 < total*97:
    sys.exit('Rust core line coverage below 97% on macOS')
PY
echo "LCOV report: $work/core.lcov"
