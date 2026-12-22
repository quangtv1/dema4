// Runtime tối giản để mở prototype .dc.html độc lập (không cần support.js của artifact).
// Hỗ trợ: {{ a.b }}, <sc-for list as>, <sc-if value>, onClick/onChange, value/checked/disabled.
class DCLogic {
  constructor(props) { this.props = props; this.state = {}; }
  setState(o) { Object.assign(this.state, typeof o === 'function' ? o(this.state) : o); veLai(); }
}
const MAU = document.getElementById('mau-dc').content;
let comp, goc = document.getElementById('app');
const HOLE = /\{\{\s*([\w.$]+)\s*\}\}/g, MOT = /^\s*\{\{\s*([\w.$]+)\s*\}\}\s*$/;
const tra = (scope, ten) => ten === 'true' ? true : ten === 'false' ? false : ten.split('.').reduce((o, k) => (o == null ? undefined : o[k]), scope);
const giaTri = (scope, chu) => { const m = chu.match(MOT); return m ? tra(scope, m[1]) : chu.replace(HOLE, (_, t) => { const v = tra(scope, t); return v == null ? '' : String(v); }); };
const SU_KIEN = { onclick: 'click', onchange: 'change' };
function dung(node, scope, cha) {
  if (node.nodeType === 3) { cha.appendChild(document.createTextNode(giaTri(scope, node.nodeValue))); return; }
  if (node.nodeType !== 1) return;
  const tag = node.localName;
  if (tag === 'sc-for') {
    const ds = giaTri(scope, node.getAttribute('list')) || [], as = node.getAttribute('as');
    ds.forEach((muc) => node.childNodes.forEach((c) => dung(c, { ...scope, [as]: muc }, cha)));
    return;
  }
  if (tag === 'sc-if') { if (giaTri(scope, node.getAttribute('value'))) node.childNodes.forEach((c) => dung(c, scope, cha)); return; }
  const el = node.cloneNode(false);
  let chonGT;
  for (const a of [...node.attributes]) {
    const ten = a.name;
    if (ten.startsWith('hint-')) { el.removeAttribute(ten); continue; }
    if (SU_KIEN[ten]) {
      el.removeAttribute(ten);
      const fn = giaTri(scope, a.value);
      if (typeof fn !== 'function') continue;
      const loai = ten === 'onchange' && tag === 'input' && !/checkbox|radio/.test(node.getAttribute('type') || '') ? 'input' : SU_KIEN[ten];
      el.addEventListener(loai, fn);
      continue;
    }
    if (!a.value.includes('{{')) continue;
    const v = giaTri(scope, a.value);
    if (ten === 'checked' || ten === 'disabled') { el.removeAttribute(ten); el[ten] = !!v; if (v) el.setAttribute(ten, ''); }
    else if (ten === 'value' && tag === 'select') { el.removeAttribute(ten); chonGT = v; }
    else if (ten === 'value' && tag === 'input') { el.setAttribute('value', v == null ? '' : v); el.value = v == null ? '' : v; }
    else if (v === false || v == null) el.removeAttribute(ten);
    else el.setAttribute(ten, v === true ? '' : String(v));
  }
  node.childNodes.forEach((c) => dung(c, scope, el));
  if (chonGT !== undefined) el.value = chonGT;
  cha.appendChild(el);
}
// Ghi nhớ ô đang gõ để vẽ lại không mất con trỏ
function khoaO(el) { return el && el.id ? '#' + el.id : el && el.getAttribute && el.getAttribute('aria-label') ? '[aria-label="' + el.getAttribute('aria-label') + '"]' : null; }
function veLai() {
  const ae = document.activeElement, k = khoaO(ae), sel = ae && 'selectionStart' in ae ? [ae.selectionStart, ae.selectionEnd] : null;
  const frag = document.createDocumentFragment(), vals = comp.renderVals();
  MAU.childNodes.forEach((c) => dung(c, vals, frag));
  goc.replaceChildren(frag);
  if (k) { const n = goc.querySelector(k); if (n) { n.focus(); if (sel && n.setSelectionRange) try { n.setSelectionRange(sel[0], sel[1]); } catch (e) {} } }
}
window.addEventListener('DOMContentLoaded', () => { comp = new Component({}); veLai(); });
