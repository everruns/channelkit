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
      case 'plot': renderPlot(view, data); break;
      case 'chart': renderChart(view, data); break;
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

// ChartSpec v1 shares its data and stacking rules with tuika-charts.
// https://github.com/everruns/tuika/blob/main/crates/tuika-charts/src/chart_spec.rs
export function renderPlot(parent, spec) {
  const type = spec.series[0].type;
  const labels = spec.x.labels ?? spec.x.values.map(String);
  const format = spec.y?.unit ? {type:'unit',unit:spec.y.unit} : {type:'number'};
  const standalone = ['donut','gauge','sparkline'].includes(type);
  return renderChart(parent, {...spec, labels, format, type:standalone ? type : 'plot'});
}

// Takes a server-validated Chart. Only numeric coordinates and local colors enter SVG attributes.
export function renderChart(parent, chart) {
  const {labels, series, type, format = {type:'number'}} = chart;
  const colors = ['#2169d7','#008672','#d05d16','#9350c4','#bb386e','#0786a3','#ad7800','#65778b'];
  const ink = i => 'var(--chart-' + (i+1) + ',' + colors[i] + ')';
  const radial = type === 'donut' || type === 'gauge';
  const gauge = type === 'gauge';
  const rows = series.map((s,i) => ({...s, index:i}));
  const hidden = new Set();
  const value = n => {
    if (format.type === 'currency') return format.currency + ' ' + n;
    if (format.type === 'unit') return n + ' ' + format.unit;
    return String(n) + (format.type === 'percent' || gauge ? '%' : '');
  };
  function el(root, tag, text) {
    const node = document.createElement(tag);
    if (text !== undefined) node.textContent = text;
    root.append(node);
    return node;
  }
  const figure = el(parent, 'figure');
  figure.className = 'ck-chart';
  el(figure, 'figcaption', chart.title);
  const keys = el(figure, 'div');
  keys.className = 'ck-legend';
  const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
  svg.setAttribute('viewBox','0 0 620 280');
  svg.setAttribute('role','group');
  svg.setAttribute('aria-label',chart.title);
  svg.style.width = '100%';
  svg.style.display = 'block';
  figure.append(svg);
  const readout = el(figure, 'output');
  readout.setAttribute('aria-live','polite');
  function draw(tag, attrs, text) {
    const node = document.createElementNS(svg.namespaceURI,tag);
    for (const [key,val] of Object.entries(attrs)) node.setAttribute(key,String(val));
    if (text !== undefined) node.textContent = text;
    svg.append(node);
    return node;
  }
  function label(x,y,text,anchor='middle',size=14) {
    return draw('text',{x,y,'text-anchor':anchor,'font-size':size,fill:'currentColor'},text);
  }
  function inspect(node, text) {
    node.setAttribute('tabindex','0');
    node.setAttribute('role','img');
    node.setAttribute('aria-label',text);
    node.onfocus = node.onpointerenter = node.onclick = () => { readout.textContent = text; };
  }
  const names = type === 'donut' ? labels : series.map(s => s.name);
  names.forEach((name,i) => {
    const button = el(keys, !radial && names.length > 1 ? 'button' : 'span', name);
    button.style.borderLeft = '4px solid ' + ink(i);
    button.style.paddingLeft = '6px';
    button.style.marginRight = '10px';
    if (button.tagName !== 'BUTTON') return;
    button.type = 'button';
    button.setAttribute('aria-pressed','true');
    button.onclick = () => {
      if (hidden.has(i)) hidden.delete(i);
      else if (hidden.size < names.length-1) hidden.add(i);
      button.setAttribute('aria-pressed',String(!hidden.has(i)));
      button.style.opacity = hidden.has(i) ? '0.55' : '1';
      plot();
    };
  });
  function rings() {
    const values = series[0].values;
    const sum = values.reduce((a,b)=>a+b,0);
    const circumference = Math.PI*200;
    const ring = {cx:310,cy:139,r:100,fill:'none','stroke-width':38};
    draw('circle',{...ring,stroke:'currentColor',opacity:0.09});
    let offset=0;
    values.forEach((v,i)=>{
      const length = circumference*v/(gauge?100:sum);
      if (length === 0) return;
      const arc = draw('circle',{...ring,stroke:ink(i),transform:'rotate(-90 310 139)',
        'stroke-dasharray':length+' '+circumference,'stroke-dashoffset':-offset});
      inspect(arc, labels[i]+' · '+value(v)+(gauge?'':' · '+(100*v/sum).toFixed(1)+'%'));
      offset+=length;
    });
    const total=value(sum);
    label(310,143,total,'middle',Math.min(26,220/total.length));
    label(310,168,gauge?labels[0]:'Total','middle',13);
    readout.textContent=labels.map((l,i)=>l+' '+value(values[i])).join(' · ');
  }
  function sample(s,i) {
    return s.lower ? value(s.lower[i])+'…'+value(s.values[i]) : value(s.values[i]);
  }
  function portable() {
    const horizontal = chart.orientation === 'horizontal';
    const percent = chart.stack === 'percent';
    const stacked = percent || chart.stack === 'normal';
    const refs = chart.references ?? [];
    const xs = chart.x.values ?? labels.map((_,i)=>i);
    const n = xs.length;
    const bars = rows.filter(s=>s.type==='bar').length;
    const gap = n===1 ? 1 : Math.min(...xs.slice(1).map((v,i)=>v-xs[i]));
    const pad = bars || n===1 ? gap/2 : 0;
    const span = xs[n-1]-xs[0]+2*pad;
    const pos = v=>(v-xs[0]+pad)/span;
    // Keep totals and domains stable when a legend entry is hidden.
    const totals = xs.map((_,i)=>rows.reduce((a,s)=>a+s.values[i],0));
    const sums = xs.map(()=>0);
    const ranges = rows.map(s=>s.values.map((v,i)=>{
      if (!stacked) return [s.lower?.[i] ?? (['bar','area'].includes(s.type)?0:v),v];
      const base = sums[i];
      sums[i] += percent ? (totals[i] ? v/totals[i]*100 : 0) : v;
      return [base,sums[i]];
    }));
    const domain = [0,...(percent?[100]:ranges.flat(2)),...refs.filter(r=>r.axis==='y').map(r=>r.value)];
    const [lo,hi] = chart.y?.domain ?? [Math.min(...domain),Math.max(...domain)];
    const val = v=>(v-lo)/(hi-lo||1);
    const xy = (p,v)=>horizontal ? [76+500*v,30+200*p] : [76+500*p,230-200*v];
    const line = (a,b,dashed,opacity=1)=>draw('path',{d:'M'+a+'L'+b,stroke:'currentColor',
      opacity,'stroke-dasharray':dashed?'6 4':'none'});
    for(let i=0;i<=4;i++) {
      const f=i/4, a=xy(0,f);
      line(a,xy(1,f),false,0.14);
      const tick=Number((lo+f*(hi-lo||1)).toPrecision(3))+(percent?'%':'');
      if(horizontal) label(a[0],256,tick);
      else label(67,a[1]+4,tick,'end',12);
    }
    let previous=-1, slot=0;
    xs.forEach((x,i)=>{
      if(pos(x)-previous<0.19) return;
      previous=pos(x);
      const a=xy(previous,0);
      const text=Array.from(labels[i]).slice(0,8).join('');
      if(horizontal) label(68,a[1]+4,text,'end',12);
      else label(a[0],256,text);
    });
    rows.forEach((s,j)=>{
      const group=0.76*gap/span, fill=ink(j);
      const offset = s.type==='bar' && !stacked ? slot++ : 0;
      if(hidden.has(j)) return;
      let d='';
      ranges[j].forEach(([base,v],i)=>{
        const p=pos(xs[i]);
        if(s.type==='bar'){
          const w=stacked?group:group/bars, left=p-group/2+w*offset;
          const [x,y]=xy(left,val(base)), [a,b]=xy(left+w,val(v));
          draw('rect',{x:Math.min(x,a),y:Math.min(y,b),width:Math.abs(x-a),height:Math.abs(y-b),fill});
          return;
        }
        const [cx,cy]=xy(p,val(v));
        d+=i && s.type==='step' ? 'H'+cx+'V'+cy : (i?'L':'M')+cx+','+cy;
        if(s.markers || s.type==='scatter') draw('circle',{cx,cy,r:4,fill});
      });
      if(['bar','scatter'].includes(s.type)) return;
      if(['area','band'].includes(s.type)){
        let area=d;
        for(let i=n-1;i>=0;i--) area+='L'+xy(pos(xs[i]),val(ranges[j][i][0]));
        draw('path',{d:area+'Z',fill,opacity:0.32});
      }
      if(s.type!=='band') draw('path',{d,stroke:fill,'stroke-width':3,
        'stroke-dasharray':s.dashed?'7 5':'none',fill:'none'});
    });
    for(const r of refs) {
      const point=f=>r.axis==='x'?xy(pos(r.value),f):xy(f,val(r.value));
      line(point(0),point(1),r.dashed);
    }
    xs.forEach((x,i)=>{
      const a=i ? (pos(xs[i-1])+pos(x))/2 : 0;
      const b=i+1<n ? (pos(x)+pos(xs[i+1]))/2 : 1;
      const hit=draw('rect',{fill:'transparent',...(horizontal ?
        {x:70,y:30+200*a,width:512,height:200*(b-a)} :
        {x:76+500*a,y:24,width:500*(b-a),height:212})});
      const detail=labels[i]+' · '+rows.filter(s=>!hidden.has(s.index))
        .map(s=>s.name+' '+sample(s,i)).join(' · ');
      inspect(hit,detail);
      if(i===n-1) readout.textContent=detail;
    });
  }
  if(type==='plot'){
    const info = [chart.y?.title,chart.stack==='percent'?'Percent stack · raw samples':chart.y?.unit,
      ...(chart.references??[]).map(r=>r.label+' ('+r.axis+'='+r.value+')')].filter(Boolean);
    if(info.length) el(figure,'small',info.join(' · '));
  }
  let start=0;
  function plot() {
    svg.replaceChildren();
    if(type==='plot') { portable(); return; }
    if (radial) { rings(); return; }
    const active = rows.filter(s=>!hidden.has(s.index));
    const bars = type === 'bar' || type === 'stacked_bar';
    const stack = type === 'stacked_bar';
    const spark = type === 'sparkline';
    const n = labels.length-start;
    const lo = Array(n).fill(0), hi = Array(n).fill(0);
    const marks = active.map(s=>s.values.slice(start).map((v,i)=>{
      const totals = v<0 ? lo : hi;
      const base = stack ? totals[i] : 0;
      totals[i] = stack ? base+v : (v<0?Math.min(totals[i],v):Math.max(totals[i],v));
      return {v,base};
    }));
    const min = Math.min(...lo,chart.threshold??0);
    const max = Math.max(...hi,chart.threshold??0);
    const step = 510/(bars?n:n-1);
    const x = i=>76+(i+(bars?0.5:0))*step;
    const y = v=>230-200*(v-min)/(max-min||1);
    if (!spark) for (let i=0;i<=4;i++) {
      const v=min+(max-min||1)*i/4;
      draw('path',{d:'M76 '+y(v)+'h510',stroke:'currentColor',opacity:0.14});
      label(66,y(v)+5,Number(v.toPrecision(3)),'end',13);
    }
    const stride=Math.ceil((n-1)/4);
    for(let i=0;i<n;i++){
      if (i===0 || i===n-1 || (!spark && i%stride===0 && n-i-1>=stride)) {
        const name=Array.from(labels[start+i]);
        label(x(i),260,name.length>8?name.slice(0,7).join('')+'…':name.join(''));
      }
    }
    marks.forEach((points,j)=>{
      const fill=ink(active[j].index);
      if (bars) {
        const w=step*0.74/(stack?1:active.length);
        points.forEach(({v,base},i)=>draw('rect',{fill,x:x(i)-step*0.37+(stack?0:j*w),
          y:Math.min(y(base),y(base+v)),width:w,height:Math.abs(y(base)-y(base+v))}));
      } else {
        const d=points.map(({v},i)=>(i?'L':'M')+x(i)+' '+y(v)).join(' ');
        if(type==='area') draw('path',{d:d+' L586 '+y(0)+' L76 '+y(0)+'Z',fill,opacity:0.14});
        draw('path',{d,stroke:fill,'stroke-width':3.5,'stroke-linejoin':'round',fill:'none'});
        if (!spark && n<25) points.forEach(({v},i)=>draw('circle',{cx:x(i),cy:y(v),r:4,fill}));
      }
    });
    if(chart.threshold!=null) {
      draw('path',{d:'M76 '+y(chart.threshold)+'h510',stroke:'currentColor','stroke-dasharray':'6 4'});
      label(584,17,'Threshold · '+value(chart.threshold),'end',13);
    }
    for(let i=0;i<n;i++){
      const detail=labels[start+i]+' · '+active.map(s=>s.name+' '+value(s.values[start+i])).join(' · ');
      const left=Math.max(65,x(i)-step/2);
      const hit=draw('rect',{x:left,y:24,width:Math.min(597,x(i)+step/2)-left,height:213,fill:'transparent'});
      inspect(hit,detail);
      if(i===n-1) readout.textContent=detail;
    }
  }
  if(type!=='plot' && !radial && labels.length>6){
    const zoom=el(keys,'button','Last 6');
    zoom.type='button';
    zoom.onclick=()=>{
      start=start?0:labels.length-6;
      zoom.textContent=start?'Show all':'Last 6';
      plot();
    };
  }
  plot();
  const details=el(figure,'details');
  el(details,'summary','View data');
  const table=el(details,'table');
  const header=el(el(table,'thead'),'tr');
  for(const name of ['Label',...series.map(s=>s.name)]) el(header,'th',name).scope='col';
  const body=el(table,'tbody');
  labels.forEach((l,i)=>{
    const row=el(body,'tr');
    el(row,'th',l).scope='row';
    for(const s of series) el(row,'td',sample(s,i));
  });
  return figure;
}
