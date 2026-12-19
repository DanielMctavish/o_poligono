//! Os scripts que o Polígono roda dentro das páginas: ler os resultados do
//! Google, achar o que clicar e o campo onde digitar.

pub const GOOGLE_JS: &str = r#"(() => {
  const out = [], seen = new Set();
  for (const h of document.querySelectorAll('#search a h3, #rso a h3')) {
    const a = h.closest('a');
    if (!a || !a.href || seen.has(a.href) || a.href.includes('google.com/search')) continue;
    seen.add(a.href);
    let b = h;
    for (let i = 0; i < 7 && b.parentElement; i++) { b = b.parentElement; if (b.innerText.length > h.innerText.length + 80) break; }
    out.push({ t: h.innerText, u: a.href, s: b.innerText.replace(h.innerText, '').replace(/\s+/g, ' ').slice(0, 320) });
    if (out.length >= 8) break;
  }
  const box = document.querySelector('[data-attrid="wa:/description"], .kno-rdesc, [data-tts="answers"], .hgKElc, .IZ6rdc, .kp-header');
  const top = box ? box.innerText.replace(/\s+/g, ' ').slice(0, 700) : '';
  const head = document.body ? document.body.innerText.slice(0, 3000) : '';
  const captcha = location.href.includes('/sorry/') || /unusual traffic|tráfego incomum|não sou um robô|not a robot/i.test(head);
  return JSON.stringify({ r: out, top, captcha });
})()"#;

pub const CLICK_JS: &str = r#"(t) => {
  t = t.toLowerCase().trim();
  const vis = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
  const els = [...document.querySelectorAll('a,button,[role=button],[role=link],[role=tab],input[type=submit],input[type=button],summary,label')];
  let best = null;
  for (const e of els) {
    const s = (e.innerText || e.value || e.getAttribute('aria-label') || e.title || '').trim().toLowerCase();
    if (!s || !vis(e)) continue;
    if (s === t) { best = e; break; }
    if (!best && s.includes(t)) best = e;
  }
  if (!best) return 'NAO_ACHEI';
  best.scrollIntoView({ block: 'center' });
  best.click();
  return (best.innerText || best.value || best.getAttribute('aria-label') || '').trim().slice(0, 80);
}"#;

pub const FOCUS_JS: &str = r#"(c) => {
  c = c.toLowerCase().trim();
  const vis = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
  const els = [...document.querySelectorAll('input:not([type=hidden]):not([type=submit]):not([type=button]):not([type=checkbox]):not([type=radio]):not([type=file]),textarea,[contenteditable=true]')];
  const lab = e => { let s = [e.placeholder, e.name, e.id, e.getAttribute('aria-label'), e.title].join(' ');
    if (e.labels) for (const l of e.labels) s += ' ' + l.innerText; return s.toLowerCase(); };
  const el = els.find(e => vis(e) && c && lab(e).includes(c)) || els.find(vis);
  if (!el) return 'NAO_ACHEI';
  el.scrollIntoView({ block: 'center' });
  el.focus();
  if ('value' in el) el.value = '';
  return lab(el).replace(/\s+/g, ' ').trim().slice(0, 60) || el.tagName.toLowerCase();
}"#;

/// Texto para a parte de consulta de uma URL (espaço vira +).
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
