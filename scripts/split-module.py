#!/usr/bin/env python3
"""Split a large rustfmt-formatted Rust module file into child modules.

usage: scripts/split-module.py <path/to/module.rs> <target_lines> <module path, e.g. crate::code>

Then `cargo fmt --all` (the added `pub(super)` makes some signatures wrap). A chunk named like its
module gets a `_2` suffix; rename it by hand (`mod`/`use` lines of the parent file).

Free functions and inherent impl blocks move, in order, into `<module>/<chunk>.rs` files of about
`target_lines` lines; an impl block longer than that is cut between methods into several impl
blocks. Every other top-level item (types, consts, statics, thread_locals, uses, `mod tests`) stays
in the module file. Moved private functions and methods become `pub(super)` (the module subtree,
as before the module), and moved `pub(super)` ones become `pub(in <parent>)` (unchanged reach).
Each chunk starts with `use super::*;`; the module file declares and glob-imports each chunk.

Why: an incremental build makes one codegen unit per module, so an edit re-optimizes its whole
module. rustc puts every inherent method in the unit of its self type's module, wherever the impl
block is written, so cutting an impl block (kt_front's `impl Checker`) saves no build time; free
functions are what moves.
"""
import os
import re
import sys

path, target, module_path = sys.argv[1], int(sys.argv[2]), sys.argv[3]
parent_path = module_path.rsplit('::', 1)[0]
super_vis = 'pub(crate)' if parent_path == 'crate' else f'pub(in {parent_path})'
lines = open(path).read().split('\n')
if lines and lines[-1] == '':
    lines.pop()


def is_lead(line, indent=''):
    rest = line[len(indent):] if line.startswith(indent) else None
    if rest is None or rest.startswith(' '):
        return False
    return rest.startswith(('///', '//', '#[', '#!['))


# Top-level items: (kind, lines), each with its leading comments and attributes.
items = []
i = 0
n = len(lines)
pending = None
while i < n:
    line = lines[i]
    if line.strip() == '':
        i += 1
        continue
    if line.startswith((' ', '\t')):
        raise SystemExit(f'unexpected indented line at top level {i+1}: {line!r}')
    if line.startswith(('//!', '#![')):
        items.append(('header', [line]))
        i += 1
        continue
    if is_lead(line):
        if pending is None:
            pending = i
        i += 1
        continue
    start = pending if pending is not None else i
    pending = None
    opens = line.count('{') + line.count('[') + line.count('(')
    closes = line.count('}') + line.count(']') + line.count(')')
    if opens == closes and (line.endswith(';') or line.endswith('}')):
        end = i
    else:
        j = i + 1
        while j < n and not (lines[j].startswith('}') or re.match(r'^[\])].*;$', lines[j])):
            j += 1
        if j >= n:
            raise SystemExit(f'no end for item at {i+1}')
        end = j
    if re.match(r'^(pub(\([a-z:_ ]+\))? )?(const )?fn ', line):
        kind = 'fn'
    elif re.match(r"^impl(<.*?>)? [A-Za-z_][A-Za-z0-9_<>', ]* \{$", line) and ' for ' not in line:
        kind = 'impl'
    else:
        kind = 'other'
    items.append((kind, lines[start:end + 1]))
    i = end + 1


def split_impl(body):
    """Cuts an impl block (its lines, with leading docs) between methods into impl blocks of about
    `target` lines."""
    head_end = next(k for k, l in enumerate(body) if not is_lead(l))
    header = body[head_end]
    inner = body[head_end + 1:-1]
    # Member starts: a 4-space item line with its 4-space leading comments and attributes.
    members = []
    k = 0
    current = []
    pending = []
    while k < len(inner):
        l = inner[k]
        if l.strip() == '' and not current and not pending:
            k += 1
            continue
        if is_lead(l, '    ') and not current:
            pending.append(l)
            k += 1
            continue
        if not current:
            current = pending + [l]
            pending = []
            # A one-line member, or one that ends at the next `    }` / `    ...;` line.
            opens = l.count('{') + l.count('[') + l.count('(')
            closes = l.count('}') + l.count(']') + l.count(')')
            if opens == closes and (l.endswith(';') or l.endswith('}')):
                members.append(current)
                current = []
            k += 1
            continue
        current.append(l)
        if l.startswith('    }') and not l.startswith('     ') or re.match(r'^    [\])].*;$', l):
            members.append(current)
            current = []
        k += 1
    if current or pending:
        raise SystemExit(f'unterminated member in impl {header!r}')
    parts = []
    part = []
    size = 0
    for member in members:
        part.append(member)
        size += len(member) + 1
        if size >= target:
            parts.append(part)
            part, size = [], 0
    if part:
        parts.append(part)
    out = []
    for index, part in enumerate(parts):
        block = (body[:head_end] if index == 0 else []) + [header]
        for m_index, member in enumerate(part):
            if m_index:
                block.append('')
            block.extend(member)
        block.append('}')
        out.append(('impl', block))
    return out


expanded = []
for kind, body in items:
    if kind == 'impl' and len(body) > target:
        expanded.extend(split_impl(body))
    else:
        expanded.append((kind, body))
items = expanded

chunks = []
current = []
size = 0
for index, (kind, body) in enumerate(items):
    if kind in ('fn', 'impl'):
        current.append(index)
        size += len(body) + 1
        if size >= target:
            chunks.append(current)
            current, size = [], 0
if current:
    chunks.append(current)

module_dir = os.path.dirname(path) if os.path.basename(path) == 'mod.rs' else os.path.splitext(path)[0]
os.makedirs(module_dir, exist_ok=True)
used = set(os.path.splitext(f)[0] for f in os.listdir(module_dir)) | {module_path.rsplit('::', 1)[1]}


def chunk_name(chunk):
    """The name of the chunk's longest function or method."""
    best = None
    for index in chunk:
        body = items[index][1]
        for k, l in enumerate(body):
            m = re.match(r'^( *)(?:pub(?:\([a-z:_ ]+\))? )?(?:const )?fn ([a-z_0-9]+)', l)
            if not m:
                continue
            indent = m.group(1)
            end = next((j for j in range(k + 1, len(body)) if body[j] == indent + '}'), k)
            if best is None or end - k > best[0]:
                best = (end - k, m.group(2))
    if best is None:
        raise SystemExit('chunk without fn')
    name = base = best[1]
    c = 2
    while name in used or name in ('tests', 'mod', 'super', 'self', 'crate'):
        name = f'{base}_{c}'
        c += 1
    used.add(name)
    return name


def rewrite(kind, body):
    out = []
    for l in body:
        # A path through the parent module is one level further up from the chunk.
        l = re.sub(r'(?<![A-Za-z0-9_:])super::', 'super::super::', l)
        if kind == 'fn':
            l = re.sub(r'^pub\(super\) ', super_vis + ' ', l)
            l = re.sub(r'^(const )?fn ', lambda m: 'pub(super) ' + (m.group(1) or '') + 'fn ', l)
        if kind == 'impl':
            l = re.sub(r'^    pub\(super\) ', '    ' + super_vis + ' ', l)
            l = re.sub(r'^    (const )?fn ', lambda m: '    pub(super) ' + (m.group(1) or '') + 'fn ', l)
            l = re.sub(r'^    const ([A-Z])', r'    pub(super) const \1', l)
            l = re.sub(r'^    type ([A-Z])', r'    pub(super) type \1', l)
        out.append(l)
    return out


moved = set()
names = []
publics = []
for chunk in chunks:
    name = chunk_name(chunk)
    names.append(name)
    heads = [l for index in chunk if items[index][0] == 'fn' for l in items[index][1]]
    if any(h.startswith(('pub fn ', 'pub const fn ')) for h in heads):
        publics.append('pub ')
    elif any(h.startswith(('pub(crate) fn ', 'pub(crate) const fn ')) for h in heads):
        publics.append('pub(crate) ')
    elif any(h.startswith(('pub(super) fn ', 'pub(super) const fn ', 'pub(in ')) for h in heads):
        publics.append(super_vis + ' ')
    elif heads:
        publics.append('')
    else:
        # Methods only: nothing to import.
        publics.append(None)
    body = ['use super::*;', '']
    for index in chunk:
        body.extend(rewrite(*items[index]))
        body.append('')
        moved.add(index)
    while body and body[-1] == '':
        body.pop()
    open(os.path.join(module_dir, name + '.rs'), 'w').write('\n'.join(body) + '\n')

out = []
inserted = False
decl = [f'mod {name};' for name in names] + [
    f'{public}use {name}::*;' for name, public in zip(names, publics) if public is not None
]
kept = [(kind, body) for index, (kind, body) in enumerate(items) if index not in moved]
for idx, (kind, body) in enumerate(kept):
    is_use = kind == 'other' and body[-1].startswith(('use ', 'pub use ', 'pub(crate) use ')) or (
        kind == 'other' and any(l.startswith(('use ', 'pub use ', 'pub(crate) use ')) for l in body[:1]))
    if not inserted and kind != 'header' and not is_use:
        out.extend(decl)
        out.append('')
        inserted = True
    out.extend(body)
    if kind != 'header' or (idx + 1 < len(kept) and kept[idx + 1][0] != 'header'):
        out.append('')
if not inserted:
    out.extend(decl)
while out and out[-1] == '':
    out.pop()
open(path, 'w').write('\n'.join(out) + '\n')
print(f'{len(chunks)} chunks: {", ".join(names)}')
