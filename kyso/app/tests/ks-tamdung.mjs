// Kiểm "Tạm dừng" / rút USB token khi đang ký (màn Ký số, TD-62) trên app thật, bản build `--features dev-keys` (khoá
// thử ở SMKS_DEV_PKI; rút / cắm token giả lập bằng file SMKS_DEV_TOKEN_FILE). Ký 60 bản chép của một PDF:
// - bấm Tạm dừng: lượt ký đứng yên (văn bản chưa ký "Tạm dừng", không hộp kết quả), "Tiếp tục" ký tiếp ngay;
// - rút token: tự tạm dừng, "Tiếp tục" khoá tới khi cắm lại; cắm lại rồi bấm thì ký hết, không văn bản nào lỗi;
// - "Kết thúc" khi đang tạm dừng: hộp kết quả có cột "Tạm dừng", "Ký tiếp" ký đúng các file còn lại.
//
// Cách dùng: node app/tests/ks-tamdung.mjs <SaoMai-KySo.exe> <thư mục repo> <thư mục làm việc> <thư mục khoá thử>
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const [exe, repo, work, pki] = process.argv.slice(2).map((p) => path.resolve(p));
const debugPort = 9363;
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const results = [];
const check = (name, ok, detail = '') => {
  results.push(!!ok);
  console.log(`[${ok ? 'DAT' : 'KHONG'}] ${name}${detail ? ` — ${detail}` : ''}`);
};

fs.rmSync(work, { recursive: true, force: true });
const cfgDir = path.join(work, 'cfg');
const src = path.join(work, 'vb');
const out = `${src}_DaKySo`;
const tokenFile = path.join(work, 'token-dang-cam');
for (const d of [cfgDir, src]) fs.mkdirSync(d, { recursive: true });
const N = 60;
for (let i = 1; i <= N; i++) fs.copyFileSync(path.join(repo, 'fixtures/pdf/table-xref.pdf'), path.join(src, `van ban ${String(i).padStart(2, '0')}.pdf`));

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
  env: { ...process.env, SMKS_DEV_PKI: pki, SMKS_CONFIG_DIR: cfgDir, SMKS_DEV_TOKEN_FILE: tokenFile, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${debugPort}` },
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
  const inv = (cmd, args = {}) => run(`return await window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)})`);
  const DEV = 'Khoá phần mềm';
  // Dòng của chứng thư khoá thử trong bảng tab USB Token (theo tên chứng thư, biết sau khi gọi cert_list).
  let devName = '';
  const devRow = () => `[...document.querySelectorAll('.popup.cauhinh .bang-tk .r')].find((r) => r.querySelector('.ten-tk .dan')?.textContent === ${JSON.stringify(devName)})`;
  const openTokenTab = async () => {
    await clickText('.menubar button.mb', 'Cấu hình');
    await waitFor(`return !!document.querySelector('.popup.cauhinh')`);
    await clickText('.popup.cauhinh .tabch button', 'USB Token');
    await waitFor(`return document.querySelectorAll('.popup.cauhinh .bang-tk .r').length > 0`);
    await sleep(400);
  };
  const saveCfg = async () => {
    await clickText('.popup.cauhinh .cuoi button', 'Lưu cấu hình');
    await waitFor(`return document.querySelector('.popup.cauhinh .cuoi')?.textContent.includes('Đã lưu cấu hình')`);
  };
  const closeCfg = async () => {
    await clickText('.popup.cauhinh .cuoi button', 'Hủy');
    await sleep(300);
  };
  const openConfirm = async () => {
    fs.rmSync(out, { recursive: true, force: true });
    await run(`[...document.querySelectorAll('.chan button.nut.chinh')].find((x) => !x.disabled)?.click(); return 1;`);
    await waitFor(`return !!document.querySelector('.popup[aria-label="Xác nhận ký"] .ct-ds, .popup[aria-label="Xác nhận ký"] .bao.loi')`, 30000);
    await sleep(300);
  };
  const confirmRows = () => run(`return [...document.querySelectorAll('app-popup .ct-dong')].map((l) => l.textContent.replace(/\\s+/g, ' ').trim())`);
  const pickDev = () =>
    run(`const r = [...document.querySelectorAll('app-popup .ct-dong')].find((l) => l.textContent.includes(${JSON.stringify(DEV)}) && !l.classList.contains('tat'));
       r?.querySelector('input')?.click(); return !!r;`);
  const finishSign = async () => {
    await clickText('app-popup button.nut.chinh', 'Ký số');
    const done = await waitFor(`const p = document.querySelector('app-popup .so-lon'); return p && [...p.querySelectorAll('b')].map((x) => x.textContent).join('/')`, 120000);
    await clickText('app-popup button', 'Đóng');
    await sleep(400);
    return done;
  };
  const uiLog = async () => {
    await run(`[...document.querySelectorAll('.tabs .tab')].find((b) => b.textContent.includes('Nhật ký'))?.click(); return 1;`);
    await sleep(300);
    const t = await run(`return [...document.querySelectorAll('.log .ln .txt')].map((x) => x.textContent).join('\\n')`);
    await run(`[...document.querySelectorAll('.tabs .tab')].find((b) => b.textContent.includes('Văn bản'))?.click(); return 1;`);
    return t ?? '';
  };

  const chips = () => run(`const c = (k) => document.querySelectorAll('.ds .dong .chip-tt.' + k).length; return { ok: c('ok'), loi: c('loi'), dung: c('dung'), cho: c('cho'), dang: c('dang') }`);
  const doneDialog = () =>
    waitFor(`const p = document.querySelector('app-popup'); if (!p || !p.querySelector('.so-lon')) return null;
      return { title: p.querySelector('.tieu-p')?.textContent.trim(), nums: [...p.querySelectorAll('.so-lon > div')].map((d) => d.querySelector('span').textContent + '=' + d.querySelector('b').textContent),
        hint: p.querySelector('.hint.mo-ta')?.textContent.replace(/\\s+/g, ' ').trim(), loiList: !!p.querySelector('.trung-dong.loi') }`, 180000);
  const num = (d, k) => Number((d?.nums ?? []).find((x) => x.startsWith(k + '='))?.split('=')[1] ?? NaN);

  // Nạp 60 văn bản.
  await waitFor(`return document.querySelectorAll('.tc-the').length === 3`);
  await run(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true })); return 1;`);
  await waitFor(`return /— Ký số/.test(document.title) && !!document.querySelector('.nguon.ks, .nguon-gon')`);
  await sleep(1500);
  await run(`await window.__TAURI_INTERNALS__.invoke('plugin:event|emit_to', { target: { kind: 'Webview', label: 'main' },
      event: 'tauri://drag-drop', payload: { paths: [${JSON.stringify(src)}], position: { x: 500, y: 400 } } }); return 1;`);
  check(`Thả thư mục: ${N} văn bản`, (await waitFor(`return document.querySelectorAll('.ds .dong').length === ${N} && ${N}`)) === N);

  const okN = async () => (await run(`return document.querySelectorAll('.ds .dong .chip-tt.ok').length`)) ?? 0;
  const foot = () => run(`return document.querySelector('.chan .dan')?.textContent.replace(/\\s+/g, ' ').trim()`);
  const btns = () => run(`return [...document.querySelectorAll('.chan > button')].map((b) => b.textContent.trim() + (b.disabled ? '(tat)' : ''))`);
  const noDialog = () => run(`return !document.querySelector('app-popup .so-lon')`);

  // 1. Ký, bấm "Tạm dừng" khi đã ký được vài file: lượt ký đứng yên (không kết thúc, không hộp kết quả).
  fs.writeFileSync(tokenFile, 'cam');
  await openConfirm();
  await pickDev();
  await clickText('app-popup button.nut.chinh', 'Ký số');
  const btn = await waitFor(`const b = [...document.querySelectorAll('.chan button')].find((x) => x.textContent.includes('Tạm dừng')); return b && b.textContent.trim()`, 30000);
  const t0 = Date.now();
  while (Date.now() - t0 < 60000 && (await okN()) < 2) await sleep(50);
  await clickText('.chan button', 'Tạm dừng');
  const stopping = await waitFor(`return [...document.querySelectorAll('.chan button, .phai-tab .td-tt')].some((x) => x.textContent.includes('Đang tạm dừng')) && 1`, 3000);
  const held1 = await waitFor(`const t = document.querySelector('.chan .dan')?.textContent ?? ''; return t.includes('Đã tạm dừng') && t`, 20000);
  await shot('1-da-tam-dung.png');
  const ok1 = await okN();
  const c1 = await chips();
  const b1 = await btns();
  const tab1 = await run(`return document.querySelector('.phai-tab .td-tt')?.textContent.replace(/\\s+/g, ' ').trim()`);
  check('Khi đang ký có nút "Tạm dừng"; bấm thì hiện "Đang tạm dừng…" rồi "Đã tạm dừng"', btn === 'Tạm dừng' && !!stopping && !!held1, `${btn} ${stopping} ${held1}`);
  check('Đã tạm dừng: không hiện hộp kết quả; có nút "Tiếp tục" (bấm được) và "Kết thúc"; tab ghi "Tạm dừng"',
    (await noDialog()) && b1?.includes('Tiếp tục') && b1?.includes('Kết thúc') && /^Tạm dừng \d+\/60$/.test(tab1 ?? ''), `${JSON.stringify(b1)} | ${tab1}`);
  check('Danh sách: văn bản chưa ký hiện "Tạm dừng", không có "Lỗi" / "Đang ký"', c1.dung === N - ok1 && c1.loi === 0 && c1.dang === 0 && c1.cho === 0, JSON.stringify(c1));
  await sleep(3000);
  check('Đứng yên: 3 giây sau vẫn chưa ký thêm văn bản nào', (await okN()) === ok1 && (await noDialog()), `${ok1} → ${await okN()}`);

  // 2. Tiếp tục: ký tiếp ngay trong lượt này (không hỏi lại Xác nhận ký). Rút token ngay sau đó.
  await clickText('.chan button', 'Tiếp tục');
  const resumed = await waitFor(`return [...document.querySelectorAll('.chan button')].some((x) => x.textContent.trim() === 'Tạm dừng') && 1`, 5000);
  const noConfirm = await run(`return !document.querySelector('.popup[aria-label="Xác nhận ký"]')`);
  const t1 = Date.now();
  while (Date.now() - t1 < 30000 && (await okN()) < ok1 + 2) await sleep(30);
  const ok2a = await okN();
  check('Bấm "Tiếp tục": nút lại là "Tạm dừng", ký tiếp (không mở hộp Xác nhận ký)', !!resumed && noConfirm && ok2a > ok1, `${ok1} → ${ok2a}`);

  // 3. Rút USB token (giả lập) khi đang ký: lượt ký tự tạm dừng, chờ cắm lại.
  fs.rmSync(tokenFile);
  const out1 = await waitFor(`const t = document.querySelector('.chan .dan')?.textContent ?? ''; return t.includes('Đã rút USB token') && t.replace(/\\s+/g, ' ').trim()`, 15000);
  await sleep(500);
  await shot('2-rut-token.png');
  const ok3 = await okN();
  const c3 = await chips();
  const b3 = await btns();
  check('Rút token: chân màn báo "Đã rút USB token… cắm lại token để tiếp tục"; "Tiếp tục" bị khoá, "Kết thúc" bấm được; không có hộp kết quả',
    /cắm lại token để tiếp tục/.test(out1 ?? '') && b3?.includes('Tiếp tục(tat)') && b3?.includes('Kết thúc') && (await noDialog()), `${out1} | ${JSON.stringify(b3)}`);
  check('Rút token: văn bản ký dở không bị tính lỗi; còn lại hiện "Tạm dừng"', c3.loi === 0 && c3.dang === 0 && c3.dung === N - ok3, JSON.stringify(c3));
  await clickText('.chan button', 'Tiếp tục');
  await sleep(3000);
  check('Chưa cắm lại: bấm "Tiếp tục" không có tác dụng, 3 giây sau vẫn đứng yên', (await okN()) === ok3 && (await noDialog()), `${ok3} → ${await okN()}`);

  // 4. Cắm lại: "Tiếp tục" bấm được; bấm thì ký hết.
  fs.writeFileSync(tokenFile, 'cam');
  const in1 = await waitFor(`const t = document.querySelector('.chan .dan')?.textContent ?? ''; const b = [...document.querySelectorAll('.chan > button')].find((x) => x.textContent.includes('Tiếp tục'));
      return t.includes('Đã cắm lại USB token') && b && !b.disabled && t.replace(/\\s+/g, ' ').trim()`, 10000);
  await shot('3-cam-lai.png');
  check('Cắm lại token: chân màn "Đã cắm lại USB token · bấm Tiếp tục", nút "Tiếp tục" bấm được', !!in1, in1);
  await clickText('.chan button', 'Tiếp tục');
  const d1 = await doneDialog();
  await shot('4-ky-xong.png');
  const outN = fs.readdirSync(out).filter((n) => n.endsWith('.pdf')).length;
  check('Ký hết: hộp kết quả "Ký số xong", 60 thành công, 0 lỗi, không có "Tạm dừng"; thư mục đã ký đủ 60 file (không trùng tên)',
    d1?.title === 'Ký số xong' && num(d1, 'Thành công') === N && num(d1, 'Lỗi') === 0 && Number.isNaN(num(d1, 'Tạm dừng')) && outN === N,
    `${JSON.stringify(d1?.nums)} | ${d1?.title} | ${outN} file`);
  await clickText('app-popup button', 'Đóng');
  await sleep(400);
  const log1 = await uiLog();
  check('Nhật ký: tạm dừng, rút token, cắm lại, tiếp tục; không có dòng lỗi',
    /Đã tạm dừng\. Còn \d+ văn bản chưa ký; bấm "Tiếp tục"/.test(log1) && /Đã rút USB token khi đang ký: lượt ký tạm dừng/.test(log1) &&
      /Đã cắm lại USB token/.test(log1) && /Tiếp tục ký \d+ văn bản còn lại/.test(log1) && !/ – (Đã rút|Chưa ký|Không ký)/.test(log1),
    log1.split('\n').filter((l) => /dừng|token|Tiếp tục/i.test(l)).join(' | '));

  // 5. "Kết thúc" khi đang tạm dừng: như trước, văn bản chưa ký là "Tạm dừng", "Ký tiếp" ký nốt.
  await openConfirm();
  await pickDev();
  await clickText('app-popup button.nut.chinh', 'Ký số');
  await waitFor(`return [...document.querySelectorAll('.chan button')].some((x) => x.textContent.includes('Tạm dừng')) && 1`, 30000);
  const t2 = Date.now();
  while (Date.now() - t2 < 60000 && (await okN()) < 2) await sleep(50);
  await clickText('.chan button', 'Tạm dừng');
  await waitFor(`return [...document.querySelectorAll('.chan > button')].some((x) => x.textContent.includes('Kết thúc') && !x.disabled) && 1`, 20000);
  await clickText('.chan button', 'Kết thúc');
  const d2 = await doneDialog();
  const ok5 = num(d2, 'Thành công');
  const paused5 = num(d2, 'Tạm dừng');
  check('Kết thúc: hộp kết quả "Đã tạm dừng", Lỗi 0, tổng = thành công + tạm dừng, nhắc "Ký tiếp"',
    d2?.title === 'Đã tạm dừng' && num(d2, 'Lỗi') === 0 && paused5 > 0 && ok5 + paused5 === N && /Ký tiếp/.test(d2?.hint ?? ''), JSON.stringify(d2));
  await clickText('app-popup button', 'Đóng');
  await sleep(400);
  const label = await run(`return [...document.querySelectorAll('.chan button.nut.chinh')].map((b) => b.textContent.trim()).join('|')`);
  await run(`[...document.querySelectorAll('.chan button.nut.chinh')].find((x) => !x.disabled)?.click(); return 1;`);
  await waitFor(`return !!document.querySelector('.popup[aria-label="Xác nhận ký"] .ct-ds')`, 30000);
  await sleep(300);
  await pickDev();
  await clickText('app-popup button.nut.chinh', 'Ký số');
  const d3 = await doneDialog();
  await clickText('app-popup button', 'Đóng');
  await sleep(400);
  const c5 = await chips();
  check('Nút chính "Ký tiếp"; Ký tiếp ký đúng số file tạm dừng, 0 lỗi; cả danh sách "Đã ký"',
    /Ký tiếp/.test(label ?? '') && num(d3, 'Thành công') === paused5 && num(d3, 'Lỗi') === 0 && c5.ok === N && c5.dung === 0,
    `${label} | ${JSON.stringify(d3?.nums)} | ${JSON.stringify(c5)}`);
  socket.close();
} catch (error) {
  console.error(`LOI: ${error.stack ?? error.message}`);
  results.push(false);
} finally {
  app.kill();
}
const ok = results.every(Boolean);
console.log(ok ? 'KET QUA: DAT' : 'KET QUA: KHONG DAT');
process.exit(ok ? 0 : 1);
