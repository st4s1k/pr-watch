import re,sys
lines=open(sys.argv[1]).read().split('\n')
start=int(sys.argv[2]); end=int(sys.argv[3]); minc=int(sys.argv[4])
def fn(sym):
    # take idents after crate hash: pattern digits+ident
    ids=re.findall(r'(?<![A-Za-z0-9])(\d{1,2})([a-z_][a-zA-Z0-9_]*)', sym)
    # iterate scanning sequentially for proper decoding
    out=[];i=0
    for m in re.finditer(r'(\d+)', sym):
        pass
    toks=[]
    pos=0
    while pos<len(sym):
        m=re.compile(r'(\d+)').match(sym,pos)
        if m and m.start()==pos:
            n=int(m.group(1)); s=m.end(); ident=sym[s:s+n]
            if len(ident)==n and re.match(r'^[A-Za-z_][A-Za-z0-9_]*$',ident):
                toks.append(ident); pos=s+n; continue
        pos+=1
    return '::'.join(t for t in toks if not re.match(r'^[A-Za-z0-9]{10,13}$',t) or '_' in t)[:110]
for l in lines[start-1:end]:
    m=re.match(r'^([ +!:|]*)(\d+)\s+(\S+)\s+\(in [^)]*\)(?: \+ \d+)?\s+\[0x[0-9a-f]+\]\s*(\S+)?',l)
    if not m: continue
    cnt=int(m.group(2))
    if cnt<minc: continue
    depth=len(m.group(1))//2
    print(f"{cnt:6d} {' '*min(depth,30)}{fn(m.group(3))}  {m.group(4) or ''}")
