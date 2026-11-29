import json
from reportlab.lib.pagesizes import A4, landscape
from reportlab.lib import colors
from reportlab.lib.styles import ParagraphStyle
from reportlab.platypus import SimpleDocTemplate, Paragraph, Table, TableStyle, Spacer, PageBreak
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
import glob, os, re, sys
ROOT=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.chdir(os.path.join(ROOT,'data'))
def _font(name):          # DejaVu where the system has it (Linux, Homebrew), else the Vera that ships with reportlab
    for base in ('/usr/share/fonts','/Library/Fonts','/System/Library/Fonts','/opt/homebrew/share/fonts',os.path.expanduser('~/Library/Fonts')):
        h=glob.glob(os.path.join(base,'**',name+'.ttf'),recursive=True)
        if h: return h[0]
    import reportlab; return os.path.join(os.path.dirname(reportlab.__file__),'fonts','Vera.ttf' if name=='DejaVuSans' else 'VeraBd.ttf')
fr=[_font('DejaVuSans')]; fb=[_font('DejaVuSans-Bold')]
pdfmetrics.registerFont(TTFont('F',fr[0])); pdfmetrics.registerFont(TTFont('FB',fb[0]))
c=json.load(open('conjuntos.json')); R=json.load(open('regras.json')); imp=c['implicacoes']
sets=['adelf','cfopstd','jperm','camadas','marco','zz']; nome={k:c[k]['nome'] for k in sets}
glob_rules=c['rules']
uso={k:[] for k in R}   # (metodo, etapa)
for s in sets:
    for et,e in c[s]['etapas'].items():
        for r in e.get('rules',[]): uso[r].append((s,et))
for fg,f in c['figuras'].items():
    for r in f.get('rules',[]): uso.setdefault(r,[])
fig_de={k:[fg for fg,f in c['figuras'].items() if k in f.get('rules',[])] for k in R}
def onde(k):
    if k in glob_rules: return 'Global: todos os métodos e etapas'
    out=[]
    u=uso[k]
    if u:
        by={}
        for s,et in u: by.setdefault(et,[]).append(nome[s])
        # agrupa etapas com mesmo conjunto de métodos
        g={}
        for et,ms in by.items(): g.setdefault(tuple(ms),[]).append(et)
        for ms,ets in g.items():
            m = 'todos os métodos' if len(ms)==len(sets) else ('CFOP (3 métodos)' if set(ms)=={nome[x] for x in sets[:3]} else ('Camadas (2 métodos)' if set(ms)=={nome['camadas'],nome['marco']} else ', '.join(ms)))
            out.append(f"{m}: {', '.join(ets)}")
    if fig_de[k]: out.append('Figura(s): '+', '.join(fig_de[k])+' (vale nas etapas que usam a figura)')
    return '<br/>'.join(out) or '—'
def impl(k):
    t=[x for x in imp.get(k,[])]
    return ('Implica: '+', '.join(t)) if t else ''
def area(k):
    if k.startswith('foto-'): return 'Reconhecimento por foto'
    if k.startswith('lista-'): return 'Lista de casos'
    if k.startswith('vista-'): return 'Figura do caso'
    return 'Figura / simulador'
def nome_humano(k): return k
# where each rule is read in the v1 core: the Rust functions that test it (found in the source, not written by hand)
SRC={os.path.relpath(f,os.path.join(ROOT,'crates','rubik-core','src')):open(f).read().splitlines() for f in sorted(glob.glob(os.path.join(ROOT,'crates','rubik-core','src','**','*.rs'),recursive=True))}
def codigo(k):
    hits={}
    for f,L in SRC.items():
        fn=None
        for l in L:
            m=re.search(r'\bfn ([a-z_0-9]+)',l)
            if m: fn=m.group(1)
            if f'"{k}"' in l: hits.setdefault(f,[]).append(fn)
    nota={'vista-planificada':'é o desenho padrão: vale sempre que vista-perspectiva não está ligada (view.rs: diagram_vm)',
          'selecao-manual-so-cores-legais':'sempre aplicada: motor/reading.rs photo_options (foto) e motor/pieces.rs colour_options / legal_colours (simulador livre)'}
    out=['<b>'+f+'</b>: '+', '.join(dict.fromkeys(v)) for f,v in hits.items()]
    if k in nota: out.append(nota[k])
    return '<br/>'.join(out) or '—'
sB=ParagraphStyle('b',fontName='F',fontSize=7.6,leading=9.6)
sH=ParagraphStyle('h',fontName='FB',fontSize=8,leading=10,textColor=colors.white)
sN=ParagraphStyle('n',fontName='FB',fontSize=7.6,leading=9.6)
sT=ParagraphStyle('t',fontName='FB',fontSize=17,leading=21,spaceAfter=4)
sS=ParagraphStyle('s',fontName='F',fontSize=9,leading=12,textColor=colors.HexColor('#444444'),spaceAfter=8)
sG=ParagraphStyle('g',fontName='FB',fontSize=11,leading=14,spaceBefore=10,spaceAfter=4)
OUT=sys.argv[1] if len(sys.argv)>1 else os.path.join(ROOT,'docs','Regras_Implementadas_v5.pdf')
doc=SimpleDocTemplate(OUT,pagesize=landscape(A4),leftMargin=28,rightMargin=28,topMargin=30,bottomMargin=30,title='Regras implementadas — Rubik')
st=[Paragraph('Regras implementadas no código — v1 (núcleo Rust)',sT),
 Paragraph(f'Catálogo regras.json: {len(R)} regras. Cada regra tem um nome (usado no código, em conjuntos.json e nas conversas), uma descrição curta e o escopo onde vale: método, etapa ou funcionalidade. Regras em "Global" valem para todos os métodos; as demais são ligadas por etapa em conjuntos.json (campo rules) ou herdadas da figura do caso. Quando uma regra implica outra, ligar a primeira liga também a segunda. Na v1 toda regra é lida só no núcleo Rust (crates/rubik-core): a coluna Código lista as funções que testam cada regra, achadas no próprio código-fonte quando o PDF é gerado.',sS)]
grupos=[('Lista de casos e listas de movimentos',lambda k:k.startswith(('lista-','algs-'))),('Reconhecimento por foto',lambda k:k.startswith('foto-')),('Figura, cartão e simulador de algoritmo',lambda k:k.startswith(('vista-','girar-','abrir-','simulador-revelar','simulador-toque'))),('Abas, seleção de cores e simulador livre (sem etapa)',lambda k:k.startswith(('aba-','simulador-livre','selecao-','lupa-')))]
_g=list(grupos)
_cov=lambda k:any(f(k) for _,f in _g)
grupos.append(('Outras',lambda k:not _cov(k)))
W=[118,230,205,95,95]
for tit,f in grupos:
    if not any(f(k) for k in R): continue
    st.append(Paragraph(tit,sG))
    rows=[[Paragraph(x,sH) for x in ['Nome da regra','O que faz','Onde se aplica','Implica','Código']]]
    for k,v in R.items():
        if not f(k): continue
        rows.append([Paragraph(k,sN),Paragraph(v,sB),Paragraph(onde(k),sB),Paragraph(', '.join(imp.get(k,[])) or '—',sB),Paragraph(codigo(k),sB)])
    t=Table(rows,colWidths=W,repeatRows=1)
    t.setStyle(TableStyle([('BACKGROUND',(0,0),(-1,0),colors.HexColor('#2b4a7a')),('VALIGN',(0,0),(-1,-1),'TOP'),('GRID',(0,0),(-1,-1),0.3,colors.HexColor('#bbbbbb')),('ROWBACKGROUNDS',(0,1),(-1,-1),[colors.white,colors.HexColor('#f3f6fa')])]))
    st.append(t)
st.append(Spacer(1,8))
st.append(Paragraph('Métodos: '+'; '.join(nome.values())+'. Etapas CFOP: F2L, OLL, PLL. Etapas Camadas: Branco L1, Faixa L2, Cruz L3, Quinas L3. ZZ: EOLine e F2L (R U L) intuitivos, OCLL, PLL.',sS))
doc.build(st)
