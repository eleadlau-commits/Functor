const PX_PER_PT = 4 / 3;

export function createPages(host, fn, onDraw = () => {}) {
  let on = false;
  let src = null;
  let shown = null;
  let wanted = null;
  let running = false;
  let timer = 0;

  async function run() {
    if (running) return;
    running = true;
    try {
      while (wanted !== null) {
        const next = wanted;
        wanted = null;
        const out = await fn.pages(next);
        if (wanted === null) {
          shown = next;
          draw(out);
        }
      }
    } catch (e) {
      host.dataset.error = String(e);
    } finally {
      running = false;
    }
  }

  function draw(out) {
    host.style.setProperty('--fn-sheet-width', `${out.width * PX_PER_PT}px`);
    host.style.setProperty('--fn-sheet-ratio', `${out.width} / ${out.height}`);
    const total = out.pages.length;
    out.pages.forEach((svg, i) => {
      let sheet = host.children[i];
      if (!sheet) {
        sheet = document.createElement('figure');
        sheet.className = 'fn-sheet';
        const paper = document.createElement('div');
        paper.className = 'fn-sheet-paper';
        const label = document.createElement('figcaption');
        label.className = 'fn-sheet-n';
        sheet.append(paper, label);
        host.append(sheet);
      }
      const paper = sheet.firstChild;
      if (paper.svg !== svg) {
        paper.innerHTML = svg;
        paper.svg = svg;
      }
      sheet.lastChild.textContent = `${i + 1} / ${total}`;
    });
    while (host.children.length > total) host.lastChild.remove();
    onDraw();
  }

  function want(now) {
    if (!on || src === null || src === shown) return;
    clearTimeout(timer);
    const go = () => {
      wanted = src;
      run();
    };
    if (now) go();
    else timer = setTimeout(go, 250);
  }

  return {
    update(text) {
      src = text;
      want(false);
    },
    show(value) {
      on = value;
      host.hidden = !on;
      want(true);
    },
  };
}
