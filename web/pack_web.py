#!/usr/bin/env python3
"""把关卡打成单个可离线运行的 HTML（引擎即编辑器自身的 wasm 试玩内核）。

    python3 web/pack_web.py 关卡.json 输出.html [--scale 0.7] [--quality 78]

依赖：
  * web/maker.js 与 web/maker_bg.wasm —— 由 `bash web/build_engine.sh` 从本仓库源码构建
  * MakerDesktop/library.json（或 starter.json）里的素材索引，决定图集键到文件路径的映射
  * 可选：素材目录里的 HollowTV/ 与 Audio/，以及 ffmpeg（wav→ogg 压缩，缺失则原样内联）
  * 可选：中文字体，见 --font-cn

产物是单个 HTML：双击即玩，零外部请求（wasm / 图片 / 音频 / 关卡全部内联）。
"""
import argparse
import base64
import hashlib
import html as escaping
import io
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
APP = ROOT / 'MakerDesktop'
WASM = HERE / 'maker_bg.wasm'
ENGINE_JS = HERE / 'maker.js'
TEMPLATE = HERE / 'player_template.html'

# 编辑器启动时按这些路径读字体（见 MakerDesktop/src/main.rs 的 setup）。
FONT_CN_KEY = '/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc'
FONT_LATIN_KEY = '/usr/share/fonts/truetype/liberation/LiberationSans-BoldItalic.ttf'

IMAGES = ('.png', '.jpg', '.jpeg', '.webp')


def metadata(name):
    """与 pack.py 一致：没有素材包时退回仓库自带的 starter.json。"""
    for candidate in (APP / name, APP / 'starter.json'):
        if candidate.is_file():
            try:
                return json.loads(candidate.read_text(encoding='utf8'))
            except (OSError, ValueError):
                continue
    return {}


def load_library(asset_root=None):
    """素材索引优先取素材根目录，其次取 MakerDesktop/，都没有就退回 starter.json。"""
    for candidate in ([asset_root / 'library.json'] if asset_root else []) + [APP / 'library.json']:
        if candidate.is_file():
            try:
                lib = json.loads(candidate.read_text(encoding='utf8'))
                if isinstance(lib, dict) and lib.get('sheets'):
                    return lib
            except (OSError, ValueError):
                pass
    lib = metadata('starter.json')
    return lib if isinstance(lib, dict) else {}


def sheet_records(lib):
    """library.json 的 sheets 行 -> {键: 记录}，记录格式与打包器裁剪所需一致。"""
    records = {}
    for row in lib.get('sheets', []):
        if isinstance(row, list) and len(row) >= 10:
            records.setdefault(row[0], row)
    return records


def background_paths(lib):
    return {row[3]: row[2] for row in lib.get('bg', []) if len(row) >= 4}


def palette_types(lib):
    return {t.get('id'): t.get('art', '') for t in lib.get('tiles', []) if isinstance(t, dict)}


def strings(x):
    if isinstance(x, str):
        yield x
    elif isinstance(x, dict):
        for v in x.values():
            yield from strings(v)
    elif isinstance(x, list):
        for v in x:
            yield from strings(v)


# 引擎运行时按连接方向/状态拼出来的图集名（不会出现在关卡数据里）。
DYNAMIC = (
    ['EventIcon_Path_' + x for x in
     ['Single', 'L', 'R', 'RL', 'T', 'TL', 'TR', 'TRL', 'D', 'DL', 'DR', 'DRL', 'TD', 'LTD', 'RTD', 'FullLink']]
    + ['EventIcon_RPG_Grass01', 'EventIcon_RPG_Grass02', 'EventIcon_RPG_Grass03', 'EventIcon_RPG_Grass04']
    + ['EventIconConveryerBelt_Down_Single', 'EventIconConveryerBelt_Left_Single',
       'EventIconConveryerBelt_Right_Single', 'EventIconConveryerBelt_Up_Single']
    + ['ChipStill', 'EventIconStory01_ActivatedCrystal', 'EventIconGetCoin', 'Item_Collect_Coin',
       'EventIconItemBox', 'EventIconSwitchState_OFF', 'EventIconSwitchState_ON', 'EventIconTeleport',
       'EventIcon_CollapseFloor_Broken_01', 'EventState_CollapseFloor_01',
       'EventIcon_Wall_Idle', 'EventIcon_SuperWall_Idle', 'EventStatePlayerOn',
       'Prophecy_Silver', 'EventIcon_RPG_Prophet',
       'Bomberman_Centerfire', 'Bomberman_Edgefire_Horizontal', 'Bomberman_Edgefire_Vertical',
       'Bomberman_Idel1', 'Bomberman_Idel2', 'Bomberman_Idel3', 'Affected_EMP']
)


def source_refs(record_keys):
    """扫引擎源码里的字符串字面量，命中图集键的一律收进来（源码会拼名字）。"""
    out = set()
    for f in (APP / 'src').glob('*.rs'):
        try:
            text = f.read_text(encoding='utf8', errors='ignore')
        except OSError:
            continue
        for m in re.findall(r'"([A-Za-z][A-Za-z0-9_]{3,60})"', text):
            if m in record_keys:
                out.add(m)
    return out


def palette_refs(record_keys, lib):
    out = set()
    for t in lib.get('tiles', []):
        if not isinstance(t, dict):
            continue
        for k in ('art', 'clip'):
            v = t.get(k) or ''
            if isinstance(v, str) and v in record_keys:
                out.add(v)
        cell = t.get('cell') or {}
        v = cell.get('ref') or ''
        if isinstance(v, str) and v in record_keys:
            out.add(v)
    return out


def collect_refs(doc, types, record_keys, lib):
    used = set(DYNAMIC) | source_refs(record_keys) | palette_refs(record_keys, lib)

    def add(k):
        if isinstance(k, str) and k:
            used.add(k)

    def scan(c):
        if not isinstance(c, dict):
            return
        for k in ('ref', 'speak', 'clip', 'bg'):
            add(c.get(k))
        add(types.get(c.get('t'), ''))
        for p in c.get('pages17') or []:
            if isinstance(p, dict):
                add(p.get('ref'))
                add(p.get('speak'))
                for o in p.get('options') or []:
                    if isinstance(o, dict):
                        add(o.get('clip'))
        for o in c.get('options') or []:
            if isinstance(o, dict):
                add(o.get('clip'))

    for group in [doc.get('cells') or []] + list(doc.get('others') or []):
        for c in group:
            scan(c)
    return sorted(used)


def crop_box(rec):
    _k, _p, _fps, cols, _rows, fw, fh, frames = rec[:8]
    cols = max(1, int(cols or 1))
    fw = max(1, int(fw or 1))
    fh = max(1, int(fh or 1))
    frames = max(1, int(frames or 1))
    rows = -(-frames // cols)
    return cols * fw, rows * fh


def image_bytes(src, box, scale, quality, cache_dir):
    raw = src.read_bytes()
    # 缓存键必须含源文件身份：只按 stem 会把同名不同目录的图混成一张，
    # 源图改了也读不到新字节。
    st = src.stat()
    ident = hashlib.sha256(str(src.resolve()).encode()).hexdigest()[:10]
    tag = hashlib.sha256(('%s:%d:%d:%d:%d:%s' % (ident, st.st_mtime_ns, st.st_size,
                                                 int(scale * 100), quality, box or '')).encode()).hexdigest()[:16]
    cached = cache_dir / f'{src.stem}-{tag}.webp'
    if cached.exists():
        return cached.read_bytes()
    from PIL import Image  # 延迟导入：缺 Pillow 时给出可读报错
    im = Image.open(io.BytesIO(raw)).convert('RGBA')
    if box:
        im = im.crop((0, 0, min(im.width, box[0]), min(im.height, box[1])))
    if scale != 1.0:
        im = im.resize((max(1, round(im.width * scale)), max(1, round(im.height * scale))),
                       Image.Resampling.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, 'WEBP', quality=quality, method=4)
    data = buf.getvalue()
    cached.write_bytes(data)
    return data


def subset_font(path, chars, cache_dir, tag):
    """把字体裁到实际用到的字符：19 MB 的 Noto CJK 能降到 0.4 MB 左右。
    没有 fontTools 时退回原文件（只打一行提示，不中断打包）。"""
    text = ''.join(sorted(chars))
    key = f'{path.stat().st_mtime_ns}:{len(text)}:' + hashlib.sha256(text.encode('utf8')).hexdigest()[:16]
    target = cache_dir / (tag + '-' + hashlib.sha256(key.encode()).hexdigest()[:16] + path.suffix)
    if target.exists():
        return target.read_bytes()
    try:
        from fontTools import subset
        from fontTools.ttLib import TTFont
    except ImportError:
        print('  提示：未安装 fontTools，字体将原样内联（更占体积）')
        return path.read_bytes()
    opts = subset.Options()
    opts.layout_features = ['*']
    opts.name_IDs = ['*']
    opts.notdef_outline = True
    opts.drop_tables += ['DSIG']
    try:
        if path.suffix.lower() in ('.ttc', '.otc'):
            font = TTFont(str(path), fontNumber=0)
        else:
            font = TTFont(str(path))
        sub = subset.Subsetter(opts)
        sub.populate(text=text)
        sub.subset(font)
        font.save(str(target))
        return target.read_bytes()
    except Exception as e:
        print(f'  提示：字体子集化失败（{e}），原样内联')
        return path.read_bytes()


def used_characters(doc, records, lib=None, extra_docs=()):
    """打包时纳入的字符：ASCII、引擎源码字面量、关卡数据，
    以及运行时由引擎从素材索引里读出来显示的界面文案
    （library/starter 的格子标签、提示语、默认页文案等）。"""
    chars = {chr(i) for i in range(32, 127)}
    for f in (APP / 'src').glob('*.rs'):
        try:
            chars |= set(f.read_text(encoding='utf8', errors='ignore'))
        except OSError:
            pass
    chars |= set(json.dumps(doc, ensure_ascii=False))
    for row in records.values():
        chars |= set(str(row[0]))
    for data in (lib or {}, *extra_docs):
        for s in strings(data):
            chars |= set(s)
    return {c for c in chars if ord(c) >= 32}


def sound_data(name, audio_root, cache_dir):
    src = (audio_root / name).resolve()
    if src.parent != audio_root.resolve() or not src.is_file():
        raise SystemExit(f'缺失音频: {name}')
    raw = src.read_bytes()
    st = src.stat()
    ident = hashlib.sha256(('%s:%d:%d' % (src, st.st_mtime_ns, st.st_size)).encode()).hexdigest()[:10]
    target = cache_dir / (src.stem + '-' + ident + '-ogg.bin')
    if not target.exists():
        ffmpeg = shutil.which('ffmpeg')
        data = None
        if ffmpeg:
            r = subprocess.run([ffmpeg, '-v', 'error', '-protocol_whitelist', 'pipe', '-i', 'pipe:0',
                                '-c:a', 'libvorbis', '-q:a', '3', '-f', 'ogg', '-'],
                               input=raw, capture_output=True)
            if r.returncode == 0 and r.stdout:
                data = r.stdout
        if data is None:
            return src.suffix.lower(), raw
        target.write_bytes(data)
    return '.ogg', target.read_bytes()


def inside(root, rel):
    """把相对路径接到素材根下；含 `..`、绝对路径或盘符的输入直接拒绝
    （与 pack.py 的 check_path 同基线）。不对 root 做 resolve：素材目录本身
    可能是指向外盘的软链，那是正常用法。"""
    parts = str(rel).replace('\\', '/').split('/')
    if not rel or str(rel).startswith('/') or ':' in str(rel):
        return None
    if any(part in ('', '.', '..') or part.endswith((' ', '.')) for part in parts):
        return None
    return root / str(rel)


def resolve_asset(ref, records, bg, asset_root):
    """图集键 -> 素材文件；先查 sheets 记录，再查 bg 别名，最后按文件名兜。"""
    rec = records.get(ref)
    if rec:
        p = inside(asset_root, rec[1])
        if p and p.is_file():
            return p, crop_box(rec)
    if ref in bg:
        p = inside(asset_root, bg[ref])
        if p and p.is_file():
            return p, None
    if ref.lower().endswith(IMAGES):
        p = inside(asset_root, ref)
        if p and p.is_file():
            return p, None
    for sub in ('HollowTV', 'HollowTV/Interface', 'HollowTV/Supplement/PNG'):
        for suffix in ('.png', '.webp', '.jpg'):
            p = inside(asset_root, sub + '/' + ref + suffix)
            if p and p.is_file():
                return p, None
    return None, None


def pack(level_path, out_path, asset_root, scale=0.7, quality=78, font_cn=None, font_latin=None,
         max_bytes=None, scale_only=None, quiet=False):
    if not WASM.exists() or not ENGINE_JS.exists():
        raise SystemExit(f'缺少引擎：{WASM}（先运行 bash web/build_engine.sh）')
    if not 0 < scale <= 1 or not 1 <= quality <= 100:
        raise SystemExit('参数越界：scale 需在 (0,1]，quality 需在 [1,100]')

    raw = json.loads(Path(level_path).read_text(encoding='utf8'))
    doc = raw['document'] if isinstance(raw.get('document'), dict) else raw
    title = doc.get('title') or '走格子关卡'

    lib = load_library(asset_root)
    records = sheet_records(lib)
    bg = background_paths(lib)
    types = palette_types(lib)

    cache_dir = HERE / '.cache'
    cache_dir.mkdir(exist_ok=True)

    # ---- 1. 图片 ----
    refs = collect_refs(doc, types, set(records), lib)
    assets, missing = {}, []
    for ref in refs:
        path, box = resolve_asset(ref, records, bg, asset_root)
        if not path:
            missing.append(ref)
            continue
        try:
            assets[ref] = base64.b64encode(image_bytes(path, box, scale, quality, cache_dir)).decode()
        except Exception as e:  # 单张坏图不拖垮整包
            missing.append(f'{ref}（{e}）')

    # ---- 2. 音频 ----
    audios = {}
    links = metadata('sound-links.json')
    if not isinstance(links, dict) or 'tiles' in links:
        links = {}          # 没有 sound-links.json 时退回到 starter.json，不能当链接表用
    audio_root = asset_root / 'Audio'
    values = set(strings(doc))
    names = {v for v in links.values() if isinstance(v, str) and v} \
        | {v for v in values if v.lower().endswith(('.wav', '.ogg', '.mp3', '.flac'))}
    for name in sorted(names):
        if not (audio_root / name).is_file():
            continue
        ext, data = sound_data(name, audio_root, cache_dir)
        audios[name] = f'data:audio/{"ogg" if ext == ".ogg" else "wav"};base64,' + base64.b64encode(data).decode()

    # ---- 3. 引擎、字体、关卡 ----
    entry_js = ENGINE_JS.read_text(encoding='utf8')
    wasm_b64 = base64.b64encode(WASM.read_bytes()).decode()
    files = {}
    # 运行时界面文案来自被 include_str! 进 wasm 的这些 JSON，一并纳入字符集。
    extra = []
    for name in ('catalog.json', 'board.json', 'sound-links.json'):
        f = APP / name
        if f.is_file():
            try:
                extra.append(json.loads(f.read_text(encoding='utf8')))
            except (OSError, ValueError):
                pass
    chars = used_characters(doc, records, lib, extra)
    for key, local, tag in ((FONT_CN_KEY, font_cn or FONT_CN_KEY, 'cn'), (FONT_LATIN_KEY, font_latin or FONT_LATIN_KEY, 'latin')):
        f = Path(local)
        if f.is_file():
            files[key] = base64.b64encode(subset_font(f, chars, cache_dir, tag)).decode()

    # 关卡：模板启动时 supply(name, data, true) 让引擎自动打开它。
    # 引擎按扩展名分流：.gridmaker 走工程格式（document 已是校验过的文档），
    # 其余走 decode_level，能把 maps/legend 写法的场景 JSON 直接编译成关卡。
    if isinstance(doc.get('cells'), list) and 'format' not in doc:
        project = {'format': 'GridMaker.Project', 'version': 1, 'document': doc, 'editor': {}}
        name = 'local/关卡.gridmaker'
        payload = json.dumps(project, ensure_ascii=False)
    else:
        name = 'local/关卡.json'
        payload = json.dumps(raw, ensure_ascii=False)
    files[name] = base64.b64encode(payload.encode('utf8')).decode()

    pack_data = {
        'title': title,
        'slot': hashlib.sha256(json.dumps(doc, sort_keys=True).encode()).hexdigest(),
        'wasm': wasm_b64,
        'assets': assets,
        'audios': audios,
        'files': files,
    }

    entry_src = (entry_js.replace('export function', 'function')
                        .replace('export { initSync, __wbg_init as default };', '')
                        .replace("new URL('maker_bg.wasm', import.meta.url)", 'null'))
    wrapper = ('(function(){\n' + entry_src + '\n'
               'window.__api = { command, loadSlot, saveSlot, mount, solo, supply, '
               'supply256: null, init: __wbg_init, initSync };\n'
               '})();')

    tpl = TEMPLATE.read_text(encoding='utf8')
    fields = {
        '__TITLE__': escaping.escape(title),
        '__PACK_JSON__': json.dumps(pack_data, ensure_ascii=False).replace('<', '\\u003c'),
        '__ENGINE_JS__': wrapper.replace('</script', '<\\/script'),
    }
    html = re.sub('|'.join(re.escape(k) for k in fields), lambda m: fields[m[0]], tpl)

    out = Path(out_path)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(html, encoding='utf8')

    if quiet:
        if missing:
            print(f'  缺素材 {len(missing)} 个：{", ".join(missing[:6])}' + (' …' if len(missing) > 6 else ''))
        return out
    print(f'打包完成：{out}')
    print(f'  关卡：{title}  {doc.get("w")}×{doc.get("h")}  {1 + len(doc.get("others") or [])} 张地图')
    print(f'  内联图片 {len(assets)} 张、音频 {len(audios)} 条、引擎 {len(wasm_b64) / 1e6 * 0.75:.1f} MB')
    print(f'  单文件：{out.stat().st_size / 1e6:.1f} MB')
    if missing:
        print(f'  缺少素材 {len(missing)} 个（打包继续，运行时对应位置留空）：{", ".join(missing[:12])}'
              + (' …' if len(missing) > 12 else ''))
    return out


# 预算模式依次尝试的 (缩放, 质量) 档位；先保清晰度，再保体积。
TINY_STEPS = ((0.7, 78), (0.5, 70), (0.36, 62), (0.26, 54), (0.18, 48))


def budget_steps(start):
    """预算档位：以用户给的 (scale, quality) 为第一档，其后只往更小更省的方向降。"""
    first = (start[0], start[1])
    rest = tuple(step for step in TINY_STEPS if step[0] < first[0] or (step[0] == first[0] and step[1] < first[1]))
    return (first,) + rest


def pack_within(level, output, asset_root, limit, font_cn=None, font_latin=None, start=(0.7, 78)):
    """依次降档直到产物不超过 limit 字节；返回实际档位与体积。"""
    out = Path(output)
    steps = budget_steps(start)
    last_size = None
    try:
        for i, (scale, quality) in enumerate(steps):
            tmp = out.with_name(f'{out.stem}.step{i}{out.suffix}')
            pack(level, tmp, asset_root, scale, quality, font_cn, font_latin, quiet=True)
            size = tmp.stat().st_size
            print(f'  档位 {i + 1}/{len(steps)}：缩放 {scale} 质量 {quality} → {size / 1e6:.1f} MB')
            if size <= limit:
                if out.exists():
                    out.unlink()
                tmp.replace(out)
                print(f'打包完成：{out}（{size / 1e6:.1f} MB，预算 {limit / 1e6:.0f} MB）')
                return scale, quality, size
            last_size = size
    finally:
        # 成功时 tmp 已被 replace 走；失败或异常时不能把 *.step*.html 留在目录里。
        for i in range(len(steps)):
            leftover = out.with_name(f'{out.stem}.step{i}{out.suffix}')
            if leftover.exists():
                leftover.unlink()
    raise SystemExit(f'压缩到第 {len(steps)} 档仍有 {last_size / 1e6:.1f} MB，超过 {limit / 1e6:.0f} MB；'
                     f'请精简关卡素材或放宽 --max-mb')


def main():
    ap = argparse.ArgumentParser(description='把关卡打成单文件离线 HTML')
    ap.add_argument('level', help='关卡 .json 或工程 .gridmaker')
    ap.add_argument('output', help='输出的 .html 路径')
    ap.add_argument('--assets', default=str(ROOT), help='素材根目录（其中应有 HollowTV/ 与 Audio/）')
    ap.add_argument('--scale', type=float, default=0.7, help='图片缩放比例，默认 0.7')
    ap.add_argument('--quality', type=int, default=78, help='webp 质量，默认 78')
    ap.add_argument('--font-cn', help='中文字体文件（默认用系统的 Noto Sans CJK）')
    ap.add_argument('--font-latin', help='西文数字字体文件（默认用系统的 Liberation Sans）')
    ap.add_argument('--max-mb', type=float, help='体积上限（MB）；超出时以 --scale/--quality 为首档自动降档重打')
    a = ap.parse_args()
    if a.max_mb:
        pack_within(a.level, a.output, Path(a.assets), int(a.max_mb * 1e6), a.font_cn, a.font_latin,
                    (a.scale, a.quality))
    else:
        pack(a.level, a.output, Path(a.assets), a.scale, a.quality, a.font_cn, a.font_latin)


if __name__ == '__main__':
    main()
