// Kiểm nơi lưu và tên file đã ký (TD-61) trên app thật, bản build `--features dev-keys` (khoá thử ở SMKS_DEV_PKI):
// - mặc định chọn từng file cũng lưu vào thư mục cùng cấp `<thư mục chứa file>_DaKySo`, không tạo `DaKySo` bên trong;
// - ký cả thư mục: thư mục cùng cấp `<tên>_DaKySo` giữ nguyên thư mục con;
// - "Số thứ tự + tên gốc + hậu tố": tên `01_<tên gốc>_signed.pdf` theo cột # của danh sách.
//
// Cách dùng: node app/tests/ks-tenfile.mjs <SaoMai-KySo.exe> <thư mục repo> <thư mục làm việc> <thư mục khoá thử>
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [exe, repo, work, pki] = process.argv.slice(2).map((p) => path.resolve(p));
const debugPort = 9361;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const results = [];
const check = (name, ok, detail = '') => {
  results.push(!!ok);
  console.log(`[${ok ? 'DAT' : 'KHONG'}] ${name}${detail ? ` — ${detail}` : ''}`);
};

fs.rmSync(work, { recursive: true, force: true });
const cfgDir = path.join(work, 'cfg');
const le = path.join(work, 'le');
const cay = path.join(work, 'cay');
for (const d of [cfgDir, le, path.join(cay, 'PhongA')]) fs.mkdirSync(d, { recursive: true });
const fx = (f) => path.join(repo, 'fixtures/pdf', f);
fs.copyFileSync(fx('word-hybrid-xref.pdf'), path.join(le, 'van ban 1.pdf'));
fs.copyFileSync(fx('table-xref.pdf'), path.join(le, 'van ban 2.pdf'));
fs.copyFileSync(fx('table-xref.pdf'), path.join(cay, 'a.pdf'));
fs.copyFileSync(fx('word-hybrid-xref.pdf'), path.join(cay, 'PhongA', 'b.pdf'));
const tree = (dir) =>
  fs.existsSync(dir)
    ? fs.readdirSync(dir, { recursive: true }).map((p) => p.replace(/\\/g, '/')).filter((p) => p.endsWith('.pdf')).sort()
    : [];

if ((spawnSync('tasklist', ['/FI', `IMAGENAME eq ${path.basename(exe)}`], { encoding: 'utf8' }).stdout ?? '').includes(path.basename(exe))) {
  console.error(`LOI: ${path.basename(exe)} đang chạy; đóng trước khi kiểm.`);
  process.exit(1);
}
try {
  await fetch(`http://127.0.0.1:${debugPort}/json`);
  console.error(`LOI: cổng ${debugPort} đang bận`);
  process.exit(1);
} catch {}

const app = spawn(exe, [], {
  env: { ...process.env, SMKS_DEV_PKI: pki, SMKS_CONFIG_DIR: cfgDir, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${debugPort}` },
  stdio: 'ignore',
});
try {
  let target;
  for (let i = 0; i < 80 && !target; i++) {
    await sleep(250);
    try {
      target = (await (await fetch(`http://127.0.0.1:${debugPort}/json`)).json()).find((t) => t.type === 'page');
    } catch {}
  }
  if (!target) throw new Error('không kết nối được WebView2');
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.addEventListener('open', resolve);
    socket.addEventListener('error', reject);
  });
  let nextId = 1;
  const pending = new Map();
  socket.addEventListener('message', (event) => {
    const m = JSON.parse(event.data);
    if (m.id && pending.has(m.id)) {
      pending.get(m.id)(m);
      pending.delete(m.id);
    }
  });
  const send = (method, params = {}) =>
    new Promise((resolve) => {
      const id = nextId++;
      pending.set(id, resolve);
      socket.send(JSON.stringify({ id, method, params }));
    });
  const run = async (body) => {
    const reply = await send('Runtime.evaluate', {
      expression: `(async () => { try { return { ok: await (async () => { ${body} })() }; } catch (e) { return { err: String(e?.message ?? e) }; } })()`,
      returnByValue: true,
      awaitPromise: true,
    });
    const v = reply.result?.result?.value;
    return v?.err ? { __err: v.err } : v?.ok;
  };
  const waitFor = async (body, ms = 20000) => {
    const end = Date.now() + ms;
    while (Date.now() < end) {
      const v = await run(body);
      if (v && !v.__err) return v;
      await sleep(250);
    }
    return null;
  };
  for (let i = 0; i < 40; i++) {
    if (await run('return !!window.__TAURI_INTERNALS__')) break;
    await sleep(250);
  }
  const shot = async (name) => {
    const r = await send('Page.captureScreenshot', { format: 'png' });
    if (r.result?.data) fs.writeFileSync(path.join(work, name), Buffer.from(r.result.data, 'base64'));
  };
  const clickText = (sel, text) =>
    run(`const el = [...document.querySelectorAll(${JSON.stringify(sel)})].find((e) => e.textContent.includes(${JSON.stringify(text)}) && !e.disabled);
         if (!el) return false; el.click(); return true;`);
  const popup = (title) => `document.querySelector('.popup[aria-label=${JSON.stringify(title).replace(/'/g, "\\'")}]')`;
  const dupDialog = () =>
    waitFor(`const p = ${popup('File đã ký / trùng tên')}; return p && { rows: [...p.querySelectorAll('.trung-dong .ten b')].map((b) => b.textContent),
        chinh: [...p.querySelectorAll('button.nut.chinh')].map((b) => b.textContent.trim()) }`, 8000);
  const startSign = () => run(`[...document.querySelectorAll('.chan button.nut.chinh')].find((x) => !x.disabled)?.click(); return 1;`);
  const signWithDevKey = async () => {
    await waitFor(`return document.querySelectorAll('app-popup .ct-dong').length`, 30000);
    await run(`const r = [...document.querySelectorAll('app-popup .ct-dong')].find((l) => l.textContent.includes('Khoá phần mềm') && !l.classList.contains('tat'));
       r?.querySelector('input')?.click(); return !!r;`);
    const note = await run(`return document.querySelector('app-popup .hint.mo-ta')?.textContent`);
    await clickText('app-popup button.nut.chinh', 'Ký số');
    const done = await waitFor(`const p = document.querySelector('app-popup .so-lon'); return p && [...p.querySelectorAll('b')].map((x) => x.textContent).join('/')`, 120000);
    await clickText('app-popup button', 'Đóng');
    await sleep(400);
    return { done, note };
  };

  const readCfg = () => JSON.parse(fs.readFileSync(path.join(cfgDir, 'config.json'), 'utf8'));
  const drop = async (paths, n, must) => {
    await run(`await window.__TAURI_INTERNALS__.invoke('plugin:event|emit_to', { target: { kind: 'Webview', label: 'main' },
        event: 'tauri://drag-drop', payload: { paths: ${JSON.stringify(paths)}, position: { x: 500, y: 400 } } }); return 1;`);
    return waitFor(`const rows = [...document.querySelectorAll('.ds .dong')].map((d) => d.querySelector('.so').textContent.trim() + ' ' + d.querySelector('.ten-cot > span').textContent.trim());
        return rows.length === ${n} && rows.some((x) => x.endsWith(${JSON.stringify(must)})) && rows`);
  };

  await waitFor(`return document.querySelectorAll('.tc-the').length === 3`);
  await run(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true })); return 1;`);
  await waitFor(`return /— Ký số/.test(document.title) && !!document.querySelector('.nguon.ks, .nguon-gon')`);
  await sleep(1500);

  // 1. Hộp Cấu hình, tab Thư mục & tên file: một hàng nơi lưu (ô đường dẫn trống = cạnh thư mục gốc, Chọn…, đuôi
  //    DaKySo), không còn nút chọn kiểu thư mục; tên gốc + hậu tố.
  await clickText('.menubar button.mb', 'Cấu hình');
  await waitFor(`return !!document.querySelector('.popup.cauhinh')`);
  await clickText('.popup.cauhinh .tabch button', 'Thư mục');
  const cfg0 = await waitFor(`const t = document.querySelector('.popup.cauhinh .cfg-tm'); if (!t) return null;
      const r = [...t.querySelectorAll('input[type=radio]')];
      const row = t.querySelector('.the > .row');
      const p = row?.querySelector('[pathinput] input, .o input');
      return { radioOut: r.filter((x) => x.name === 'cfg-out').length, dongMot: !!row?.querySelector('.cfg-duoi') && /Chọn/.test(row?.textContent ?? ''),
               duong: p?.value, goiY: p?.placeholder,
               ten: r.find((x) => x.closest('label').textContent.trim() === 'Tên gốc + hậu tố')?.checked,
               duoi: t.querySelectorAll('input.cfg-ngan')[0]?.value, hauto: t.querySelectorAll('input.cfg-ngan')[1]?.value,
               vidu: t.querySelector('.cfg-vidu')?.textContent.trim() }`);
  await shot('1-cau-hinh-mac-dinh.png');
  check('Cấu hình mặc định: một hàng nơi lưu (ô đường dẫn trống "Cạnh thư mục gốc", Chọn…, đuôi "DaKySo"), không có nút chọn kiểu thư mục; "Tên gốc + hậu tố", _signed, có ví dụ',
    cfg0?.radioOut === 0 && cfg0?.dongMot && cfg0?.duong === '' && /Cạnh thư mục gốc/.test(cfg0?.goiY ?? '') &&
      cfg0?.ten === true && cfg0?.duoi === 'DaKySo' && cfg0?.hauto === '_signed' && (cfg0?.vidu ?? '').includes('HoSo_DaKySo\\PhongA\\QD_001_signed.pdf'),
    JSON.stringify(cfg0));
  await run(`[...document.querySelectorAll('.popup.cauhinh .cfg-tm label')].find((l) => l.textContent.includes('Số thứ tự'))?.querySelector('input').click(); return 1;`);
  await sleep(200);
  const vidu = await run(`return document.querySelector('.popup.cauhinh .cfg-vidu')?.textContent.trim()`);
  await shot('2-cau-hinh-so-thu-tu.png');
  check('Chọn "Số thứ tự + tên gốc + hậu tố": ví dụ đổi thành 01_QD_001_signed.pdf', (vidu ?? '').includes('\\01_QD_001_signed.pdf'), vidu);
  await clickText('.popup.cauhinh .cuoi button', 'Lưu cấu hình');
  await waitFor(`return document.querySelector('.popup.cauhinh .cuoi')?.textContent.includes('Đã lưu cấu hình')`);
  const c1 = readCfg();
  check('Lưu: config.json có mode "sibling", numbered true', c1.output.mode === 'sibling' && c1.output.numbered === true, JSON.stringify(c1.output));
  await clickText('.popup.cauhinh .cuoi button', 'Hủy');
  await sleep(400);

  // 2. Chọn từng file (2 file trong thư mục le): lưu vào le_DaKySo cùng cấp, tên có số thứ tự.
  const rows1 = await drop([path.join(le, 'van ban 1.pdf'), path.join(le, 'van ban 2.pdf')], 2, 'van ban 2.pdf');
  check('Thả 2 file lẻ: 2 dòng', rows1?.length === 2, JSON.stringify(rows1));
  await startSign();
  let r = await signWithDevKey();
  check('Hộp Xác nhận ký: lưu vào <tên thư mục chứa file>_DaKySo cùng cấp, thêm số thứ tự, hậu tố _signed; ký 2/2',
    r.done === '2/2/0' && /_DaKySo cùng cấp/.test(r.note ?? '') && /số thứ tự/.test(r.note ?? '') && /_signed/.test(r.note ?? ''), `${r.done}; ${r.note}`);
  const numName = (row, dir = '') => {
    const [n, ...rest] = row.split(' ');
    const base = rest.join(' ').split('\\').pop().replace(/\.pdf$/, '');
    return `${dir}${n.padStart(2, '0')}_${base}_signed.pdf`;
  };
  const leOut = tree(`${le}_DaKySo`);
  const expect1 = (rows1 ?? []).map((x) => numName(x)).sort();
  check('File ra ở le_DaKySo (cạnh le), tên 01_… 02_… theo cột #; không tạo le\\DaKySo; file gốc giữ nguyên',
    leOut.length === 2 && JSON.stringify(leOut) === JSON.stringify(expect1) && !fs.existsSync(path.join(le, 'DaKySo')) &&
      fs.readFileSync(path.join(le, 'van ban 1.pdf')).equals(fs.readFileSync(fx('word-hybrid-xref.pdf'))),
    `${leOut.join(', ')} | mong đợi ${expect1.join(', ')}`);

  // 3. Thả thư mục cay (có thư mục con PhongA; thay danh sách cũ): cay_DaKySo giữ cấu trúc, số thứ tự theo cột #.
  const rows2 = await drop([cay], 2, 'a.pdf');
  check('Thả thư mục cay: 2 dòng (a.pdf và b.pdf trong PhongA)', rows2?.length === 2, JSON.stringify(rows2));
  await startSign();
  await sleep(800);
  r = await signWithDevKey();
  await shot('3-ky-xong.png');
  const cayOut = tree(`${cay}_DaKySo`);
  const rowA = (rows2 ?? []).find((x) => x.endsWith(' a.pdf'));
  const rowB = (rows2 ?? []).find((x) => /b\.pdf$/.test(x) && x.includes('PhongA'));
  const expect2 = rowA && rowB ? [numName(rowA), numName(rowB, 'PhongA/')].sort() : [];
  check('Ký 2/2; cay_DaKySo cạnh cay, giữ thư mục con PhongA, tên có số thứ tự theo cột #; cay không có DaKySo',
    r.done === '2/2/0' && expect2.length === 2 && JSON.stringify(cayOut) === JSON.stringify(expect2) && !fs.existsSync(path.join(cay, 'DaKySo')) && tree(cay).length === 2,
    `${r.done}; ${cayOut.join(', ')} | mong đợi ${expect2.join(', ')}; danh sách ${JSON.stringify(rows2)}`);
  check('Lô 2 không đụng tới le_DaKySo', JSON.stringify(tree(`${le}_DaKySo`)) === JSON.stringify(expect1));

  // 4. Thư mục cố định (hộp chọn thư mục là hộp thoại Windows, kiểm qua IPC thật với đúng tham số giao diện gửi):
  //    file lẻ và cả thư mục đều vào <cố định>\<tên thư mục gốc>_DaKySo, giữ cấu trúc.
  const fixed = path.join(work, 'Ra');
  const plan = await run(`return await window.__TAURI_INTERNALS__.invoke('sign_plan_outputs', {
      files: ${JSON.stringify([path.join(le, 'van ban 1.pdf'), path.join(cay, 'PhongA', 'b.pdf')])},
      output: { subfolder: 'DaKySo', suffix: '_signed', fixedFolder: ${JSON.stringify(fixed)}, overwrite: false, replaceOriginal: false,
                sourceRoots: ${JSON.stringify([cay])}, sibling: true, numbers: {}, numberWidth: 0 } })`);
  const want = [path.join(fixed, 'le_DaKySo', 'van ban 1_signed.pdf'), path.join(fixed, 'cay_DaKySo', 'PhongA', 'b_signed.pdf')];
  check('Thư mục cố định: file lẻ vào Ra\\le_DaKySo, cả thư mục vào Ra\\cay_DaKySo\\PhongA',
    JSON.stringify(plan?.map?.((x) => x.output)) === JSON.stringify(want), JSON.stringify(plan));
  socket.close();
} catch (error) {
  console.error(`LOI: ${error.stack ?? error.message}`);
  results.push(false);
} finally {
  app.kill();
}
const ok = results.length > 0 && results.every(Boolean);
console.log(`KET QUA: ${ok ? 'DAT' : 'KHONG DAT'} (${results.filter(Boolean).length}/${results.length})`);
process.exit(ok ? 0 : 1);
