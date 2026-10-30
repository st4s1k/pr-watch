import math, subprocess, os
S=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PW=S+"/ref/pw.iconset/icon_512x512.png"
def squircle(n=5,c=512,r=412,N=120):
    pts=[]
    for i in range(N):
        t=2*math.pi*i/N; ct,st=math.cos(t),math.sin(t)
        x=c+r*math.copysign(abs(ct)**(2/n),ct); y=c+r*math.copysign(abs(st)**(2/n),st)
        pts.append(f"{x:.1f},{y:.1f}")
    return "M"+" L".join(pts)+"Z"
SQ=squircle()
def body(id,c1,c2,extra=""):
    return f'<defs><linearGradient id="g{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{c1}"/><stop offset="1" stop-color="{c2}"/></linearGradient><clipPath id="c{id}"><path d="{SQ}"/></clipPath></defs><path d="{SQ}" fill="url(#g{id})"/><g clip-path="url(#c{id})">{extra}<path d="{SQ}" fill="none" stroke="#fff" stroke-opacity=".18" stroke-width="6"/></g>'
def A():
    rows=[(330,.78),(512,.5),(694,.9)]
    s=""
    for i,(y,f) in enumerate(rows):
        s+=f'<rect x="230" y="{y-52}" width="564" height="104" rx="52" fill="#3a2406" fill-opacity=".35"/>'
        s+=f'<rect x="230" y="{y-52}" width="{104+(564-104)*f:.0f}" height="104" rx="52" fill="#fff8ea"/>'
    return body("A","#ffc84a","#f39a12",s)
def B():
    m='<g fill="none" stroke="#fff" stroke-width="60" stroke-linecap="round" stroke-linejoin="round"><circle cx="330" cy="350" r="64"/><circle cx="330" cy="700" r="64"/><circle cx="690" cy="700" r="64"/><path d="M330 414 V636"/><path d="M690 636 V480 Q690 350 570 350 H470"/><path d="M530 290 L470 350 L530 410"/></g>'
    badge='<circle cx="735" cy="305" r="130" fill="#ffb21e"/><circle cx="735" cy="305" r="130" fill="none" stroke="#2a1470" stroke-width="22"/><g fill="none" stroke="#2a1470" stroke-width="40" stroke-linecap="round" stroke-linejoin="round"><path d="M705 255 L655 305 L705 355"/><path d="M765 255 L815 305 L765 355"/></g>'
    return body("B","#8a5cff","#3c1ba3",m+badge)
def C():
    s='<path d="M300 512 H724" stroke="#c4c9d4" stroke-width="64" stroke-linecap="round"/><path d="M300 512 H512" stroke="#1f9d63" stroke-width="64" stroke-linecap="round"/>'
    s+='<circle cx="300" cy="512" r="95" fill="#1fb872"/><circle cx="512" cy="512" r="95" fill="#ffab1a"/><circle cx="724" cy="512" r="78" fill="#eef0f4" stroke="#8b92a1" stroke-width="40"/>'
    s+='<path d="M255 515 L290 550 L345 478" fill="none" stroke="#fff" stroke-width="40" stroke-linecap="round" stroke-linejoin="round"/>'
    return body("C","#f7f8fb","#d5d9e2",s)
def D():
    s='<path d="M232 690 A280 280 0 0 1 792 690" fill="none" stroke="#fff" stroke-opacity=".35" stroke-width="84" stroke-linecap="round"/>'
    s+='<path d="M232 690 A280 280 0 0 1 612 428" fill="none" stroke="#fff" stroke-width="84" stroke-linecap="round"/>'
    s+='<path d="M512 690 L650 470" stroke="#3a0f08" stroke-width="56" stroke-linecap="round"/><circle cx="512" cy="690" r="68" fill="#3a0f08"/>'
    return body("D","#ff8a5f","#d9372a",s)
def term():
    s='<path d="M300 380 L460 512 L300 644" fill="none" stroke="#eaeaea" stroke-width="70" stroke-linecap="round" stroke-linejoin="round"/><path d="M520 664 H730" stroke="#eaeaea" stroke-width="70" stroke-linecap="round"/>'
    return body("T","#3d3d42","#101012",s)
def pw():
    import base64; return '<image href="data:image/png;base64,'+base64.b64encode(open(PW,"rb").read()).decode()+'" x="0" y="0" width="1024" height="1024"/>'
ICONS={"A":A(),"B":B(),"C":C(),"D":D(),"T":term(),"P":pw()}
NAMES={"A":"A lanes","B":"B PR mark + dev badge","C":"C pipeline","D":"D gauge"}
def use(k,x,y,sz):
    return f'<g transform="translate({x},{y}) scale({sz/1024})">{ICONS[k]}</g>'
def svg(w,h,inner,bg=""):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{bg}{inner}</svg>'
def dock(k,dark,x,y,w=360):
    fill="#2c2c30" if dark else "#ffffff"; op=".72" if dark else ".6"
    s=f'<rect x="{x}" y="{y}" width="{w}" height="84" rx="22" fill="{fill}" fill-opacity="{op}" stroke="#fff" stroke-opacity="{.2 if dark else .8}"/>'
    for i,kk in enumerate(["P",k,"T"]): s+=use(kk,x+18+i*(64+30),y+10,64)
    return s
def wall(dark,x,y,w,h,id):
    a,b=("#1b1b2e","#3a2c5a") if dark else ("#bcd4f5","#f1d9e8")
    return f'<defs><linearGradient id="w{id}" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient></defs><rect x="{x}" y="{y}" width="{w}" height="{h}" rx="10" fill="url(#w{id})"/>'
def run(cmd): subprocess.run(cmd,check=True)
def png(svgf,out,w=None,dpi=144):
    c=["rsvg-convert","-o",out,svgf]
    if w: c[1:1]=["-w",str(w)]
    else: c[1:1]=["-z","2"]
    run(c)
    run(["sips","-s","dpiWidth","144","-s","dpiHeight","144",out])
def write(p,t): open(p,"w").write(t)
# per variant
for k in "ABCD":
    write(f"{S}/gen/{k}.svg",svg(1024,1024,ICONS[k]))
    run(["rsvg-convert","-w","1024","-o",f"{S}/{k}-1024.png",f"{S}/gen/{k}.svg"])
    for n in (128,32,16): run(["rsvg-convert","-w",str(n),"-o",f"{S}/{k}-{n}.png",f"{S}/gen/{k}.svg"])
    for n in (1024,128,32,16): run(["sips","-s","dpiWidth","144","-s","dpiHeight","144",f"{S}/{k}-{n}.png"])
    for dark in (0,1):
        nm="dark" if dark else "light"
        inner=wall(dark,0,0,420,130,nm)+dock(k,dark,30,24,360)
        write(f"{S}/gen/{k}-dock-{nm}.svg",svg(420,130,inner))
        png(f"{S}/gen/{k}-dock-{nm}.svg",f"{S}/{k}-dock-{nm}.png")
# sheet
W,H=1500,1800
inner='<style>text{font-family:Helvetica,Arial,sans-serif;fill:#222}</style>'
bg='<rect width="100%" height="100%" fill="#f4f4f6"/>'
inner+='<text x="30" y="44" font-size="26" font-weight="700">Devboard icon options</text><text x="30" y="68" font-size="14">Shown today: no icon is set, so the Dock shows the generic exec icon. PR Watch is the blue-teal pull request mark. Sizes shown: 1024 (scaled), 128, 32, 16 at real size; docks hold PR Watch, the option, Terminal.</text>'
for i,k in enumerate("ABCD"):
    y=100+i*420
    inner+=f'<text x="30" y="{y+22}" font-size="22" font-weight="700">{NAMES[k]}</text>'
    inner+=use(k,30,y+34,300)
    inner+=use(k,360,y+34,128)+use(k,360+148,y+34,32)+use(k,360+148+52,y+34,16)
    inner+=f'<text x="360" y="{y+190}" font-size="12">128 / 32 / 16 px</text>'
    inner+=wall(0,360,y+210,420,130,"l"+k)+dock(k,0,390,y+234)
    inner+=wall(1,800,y+210,420,130,"d"+k)+dock(k,1,830,y+234)
    inner+=f'<text x="360" y="{y+360}" font-size="12">light</text><text x="800" y="{y+360}" font-size="12">dark</text>'
    # also 16 and 32 on light/dark tiles
    inner+='<rect x="660" y="'+str(y+34)+'" width="260" height="70" rx="8" fill="#fff" stroke="#ddd"/><rect x="940" y="'+str(y+34)+'" width="260" height="70" rx="8" fill="#232327"/>'
    for j,n in enumerate((128*0+64,32,16)): pass
    for j,n in enumerate((48,32,16)):
        inner+=use(k,680+j*70,y+45,n)+use(k,960+j*70,y+45,n)
    inner+=f'<text x="660" y="{y+124}" font-size="12">48 / 32 / 16 px on light and dark</text>'
write(f"{S}/gen/sheet.svg",svg(W,H,inner,bg))
png(f"{S}/gen/sheet.svg",f"{S}/devboard-icon-sheet.png")
