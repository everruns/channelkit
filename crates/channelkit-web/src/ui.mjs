// Render a validated Ui snapshot. The host supplies authorization and transport.
export function renderUi(root, ui, onAction, allowUrl = () => false) {
  const view = document.createDocumentFragment();
  function add(parent, tag, text) {
    const el = document.createElement(tag);
    if (text !== undefined) el.textContent = text;
    parent.append(el);
    return el;
  }
  function approved(raw) {
    if (!URL.canParse(raw)) return false;
    const url = new URL(raw);
    return url.protocol === 'https:' && !url.username && !url.password && allowUrl(url.href);
  }
  function emit(actionId, value) {
    onAction({type: 'action', actionId, value});
  }
  for (const block of ui.blocks) {
    if (block === 'divider') { add(view, 'hr'); continue; }
    const [[kind, data]] = Object.entries(block);
    switch (kind) {
      case 'details': {
        const details = add(view, 'details');
        add(details, 'summary', data.summary);
        add(details, 'p', data.text);
        break;
      }
      case 'bar_chart': {
        const figure = add(view, 'figure');
        add(figure, 'figcaption', data.title);
        const peak = Math.max(1, ...data.points.map(p => p.value));
        for (const point of data.points) {
          const label = add(figure, 'label', point.label + ' · ' + point.value);
          const bar = add(label, 'meter');
          bar.max = peak;
          bar.value = point.value;
        }
        break;
      }
      case 'heading': add(view, 'h2', data); break;
      case 'context': add(view, 'small', data); break;
      case 'text': add(view, 'p', data); break;
      case 'code': add(add(view, 'pre'), 'code', data); break;
      case 'quote': add(view, 'blockquote', data); break;
      case 'badge': add(view, 'strong', data); break;
      case 'callout': add(view, 'aside', data); break;
      case 'fields':
      case 'metric': {
        const dl = add(view, 'dl');
        for (const field of kind === 'metric' ? [data] : data) {
          const pair = add(dl, 'div');
          add(pair, 'dt', field.label);
          add(pair, 'dd', field.value);
        }
        break;
      }
      case 'steps':
      case 'list': {
        const list = add(view, kind === 'steps' ? 'ol' : 'ul');
        for (const item of data) {
          const li = add(list, 'li', kind === 'steps' ? item.label : item);
          if (kind === 'steps') add(li, 'small', ' · ' + item.state);
        }
        break;
      }
      case 'progress': {
        const label = add(view, 'label', data.label + ' · ' + data.percent + '%');
        const bar = add(label, 'progress');
        bar.max = 100;
        bar.value = data.percent;
        break;
      }
      case 'table': {
        const table = add(view, 'table');
        const head = add(add(table, 'thead'), 'tr');
        for (const column of data.columns) add(head, 'th', column.title).scope = 'col';
        const body = add(table, 'tbody');
        for (const row of data.rows) {
          const tr = add(body, 'tr');
          data.columns.forEach((column, i) => {
            add(tr, 'td', row[i] ?? '').style.textAlign = column.align || 'left';
          });
        }
        break;
      }
      case 'image': {
        if (!approved(data.url)) { add(view, 'span', data.alt); break; }
        const img = add(view, 'img');
        img.referrerPolicy = 'no-referrer';
        img.alt = data.alt;
        img.src = data.url;
        break;
      }
      case 'actions': {
        const row = add(view, 'div');
        for (const b of data) {
          if (b.url) {
            if (!approved(b.url)) { add(row, 'span', b.label); continue; }
            const a = add(row, 'a', b.label);
            a.href = b.url;
            a.rel = 'noreferrer';
            if (b.confirm) a.onclick = () => window.confirm(b.confirm);
          } else {
            const button = add(row, 'button', b.label);
            button.type = 'button';
            if (b.primary) button.className = 'primary';
            button.onclick = () => {
              if (!b.confirm || window.confirm(b.confirm)) emit(b.id, b.value ?? '');
            };
          }
        }
        break;
      }
      case 'select': {
        const form = add(view, 'form');
        const select = add(add(form, 'label', data.label), 'select');
        select.multiple = Boolean(data.multiple);
        select.required = true;
        if (!select.multiple) add(select, 'option', 'Choose…').value = '';
        for (const o of data.options) add(select, 'option', o.label).value = o.id;
        add(form, 'button', 'Continue');
        form.onsubmit = event => {
          event.preventDefault();
          emit(data.id, select.multiple
            ? JSON.stringify(Array.from(select.selectedOptions, o => o.value))
            : select.value);
        };
        break;
      }
      case 'form': {
        const form = add(view, 'form');
        const fields = data.inputs.map(field => {
          const input = add(add(form, 'label', field.label), 'input');
          input.type = field.kind;
          if (field.kind === 'number') input.step = 'any';
          input.required = Boolean(field.required);
          return [field.id, input];
        });
        add(form, 'button', data.submit);
        form.onsubmit = event => {
          event.preventDefault();
          const values = fields.map(([key, el]) => [key,
            el.type === 'checkbox' ? String(el.checked) : el.value]);
          emit(data.id, JSON.stringify(Object.fromEntries(values)));
        };
        break;
      }
      default: root.textContent = ui.fallback; return;
    }
  }
  root.replaceChildren(view);
}
