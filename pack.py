#!/usr/bin/env python3
"""Package a native GridMaker build. Use the same library and sound links as at build time."""
import argparse
import json
import os
from pathlib import Path, PureWindowsPath
import shutil
import sys
import zipfile

ROOT = Path(__file__).resolve().parent
BINARY = 'GridMaker.exe' if os.name == 'nt' else 'GridMaker'
AUDIO = ('.wav', '.ogg', '.mp3', '.flac')
IMAGES = ('.png', '.jpg', '.jpeg', '.webp')


def check_path(name):
    for part in name.split('/'):
        if (not part or part.endswith((' ', '.')) or PureWindowsPath(part).is_reserved()
                or any(ord(c) < 32 or c in '\\:*?"<>|' for c in part)):
            raise ValueError(f'不安全的资源路径: {name!r}')


def source(name):
    check_path(name)
    path = ROOT / name
    if path.resolve() != path or not path.is_file():
        raise ValueError(f'缺失或非普通资源: {name}')
    return path


def metadata(name):
    if 'GRIDMAKER_PORTABLE' in os.environ:
        return {}
    path = 'MakerDesktop/' + name
    if not (ROOT / path).exists():
        return {}
    return json.loads(source(path).read_text(encoding='utf8'))


def dependencies(level):
    lib = metadata('library.json')
    tiles = {t['id']: t for t in lib.get('tiles', [])}
    sheets = {}
    # Art::new keeps the first sheet and then resolves background aliases.
    for key, path, *_ in lib.get('sheets', []):
        sheets.setdefault(key, path)
    for _, _, path, key, *_ in lib.get('bg', []):
        sheets[path] = sheets.get(key, path)
    files = set()

    def image(key):
        if not isinstance(key, str) or not key or key.startswith('data:'):
            return
        if key in sheets or key.lower().endswith(IMAGES):
            check_path(key)
            path = sheets.get(key, key)
            if not path.lower().endswith(IMAGES):
                raise ValueError(f'图集路径无效: {path}')
            files.add(path)

    def sound(name):
        if not name or name == 'none':
            return
        if '/' in name or not name.lower().endswith(AUDIO):
            raise ValueError(f'无效音频文件名: {name}')
        files.add('Audio/' + name)

    def visit(value, field=''):
        if isinstance(value, list):
            for item in value:
                visit(item, field)
        elif isinstance(value, dict):
            kind = value.get('t', value.get('id'))
            if isinstance(kind, str) and kind in tiles:
                tile = tiles[kind]
                art = value.get('ref') or tile.get('art')
                image(art)
                image(tile.get('clip'))
                if kind == 'coin' and art == 'EventIconGetCoin':
                    image('Item_Collect_Coin')
                if kind == 'lever':
                    image('EventIconSwitchState_ON')
            route = value.get('route17')
            if isinstance(route, dict):
                direction = ('Right', 'Down', 'Left', 'Up')[int(route.get('dir', 0)) % 4]
                image('EventIconTeleport' if route.get('mode') == 'portal'
                      else f'EventIconConveryerBelt_{direction}_Single')
            if value.get('box'):
                image('EventIconItemBox')
            for k, item in value.items():
                visit(item, k)
        elif isinstance(value, str):
            if field in ('sound', 'music', 'ambient', 'sfx', 'bgm') or value.lower().endswith(AUDIO):
                sound(value)
            elif field in ('ref', 'art', 'bg', 'clip', 'local') or value in sheets:
                image(value)

    visit(level)
    if sheets:
        if not (level.get("player") or {}).get("ref"):
            image("EventStatePlayerOn")
        image('EventIcon_Path_Single')  # consumed cells become floor
        image('EventStateTransitEnd')
    config = level.get('audio') or {}
    for group in ('cues', 'maps'):
        for name in (config.get(group) or {}).values():
            sound(name)
    for cue, name in metadata('sound-links.json').items():
        override = config.get('music') if cue == 'music' else (config.get('cues') or {}).get(cue)
        if not override:
            sound(name)
    return sorted(files)


def package(level, output, runtime):
    raw = level.read_bytes()
    doc = json.loads(raw.decode('utf8'))
    if not isinstance(doc, dict) or not isinstance(doc.get('cells', doc.get('maps')), list):
        raise ValueError('不是 GridMaker 关卡')
    if runtime.is_symlink() or not runtime.is_file() or not runtime.stat().st_size:
        raise ValueError(f'找不到运行程序: {runtime}')
    if not os.access(runtime, os.X_OK):
        raise ValueError(f'运行程序没有执行权限: {runtime}')
    assets = {name: source(name) for name in dependencies(doc)}
    if len({k.casefold() for k in assets}) != len(assets):
        raise ValueError('资源路径大小写冲突')
    output.mkdir(parents=True, exist_ok=True)
    index = 1
    while True:
        dest = output / ('Game.zip' if index == 1 else f'Game-{index}.zip')
        try:
            stream = dest.open('xb')
            break
        except FileExistsError:
            index += 1
    try:
        with stream, zipfile.ZipFile(stream, 'w', compression=zipfile.ZIP_DEFLATED) as archive:
            info = zipfile.ZipInfo(BINARY)
            info.create_system = 3
            info.external_attr = 0o100755 << 16
            with runtime.open('rb') as src, archive.open(info, 'w', force_zip64=True) as dst:
                shutil.copyfileobj(src, dst)
            archive.writestr('Game.json', raw)
            for name, path in assets.items():
                archive.write(path, name)
    except BaseException:
        dest.unlink(missing_ok=True)
        raise
    return dest.resolve()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('level', type=Path)
    parser.add_argument('--runtime', type=Path, default=ROOT / BINARY)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('-o', '--output', '--out', '--output-dir', type=Path, default=Path.cwd())
    group.add_argument('--editor', action='store_true')
    args = parser.parse_args()
    try:
        if args.editor:
            import tkinter as tk
            from tkinter import filedialog, messagebox
            root = tk.Tk()
            root.withdraw()
            folder = filedialog.askdirectory(title='选择游戏 ZIP 输出目录', mustexist=True)
            if not folder:
                return 0
            args.output = Path(folder)
        result = package(args.level, args.output, args.runtime)
    except Exception as exc:
        print(f'打包失败: {exc}', file=sys.stderr)
        if args.editor and 'root' in locals():
            messagebox.showerror('打包失败', str(exc))
        return 1
    print(result)
    if args.editor:
        messagebox.showinfo('打包成功', str(result))
    return 0


if __name__ == '__main__':
    sys.exit(main())
