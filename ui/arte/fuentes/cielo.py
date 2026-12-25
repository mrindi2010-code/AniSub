# Fondo original: anochecer de brasas. Ruido fractal para las nubes, luz desde el horizonte y siluetas.
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
rng=np.random.default_rng(7); W,H=2200,900
def noise(fx,fy,seed):
    r=np.random.default_rng(seed); g=r.random((fy+3,fx+3)); y=np.linspace(0,fy,H,endpoint=False); x=np.linspace(0,fx,W,endpoint=False)
    yi,xi=y.astype(int),x.astype(int); yf,xf=(y-yi)[:,None],(x-xi)[None]; s=lambda t:t*t*t*(t*(t*6-15)+10); yf,xf=s(yf),s(xf)
    a=g[yi][:,xi];b=g[yi][:,xi+1];c=g[yi+1][:,xi];d=g[yi+1][:,xi+1]
    return (a*(1-xf)+b*xf)*(1-yf)+(c*(1-xf)+d*xf)*yf
def fbm(fx,fy,seed,o=6):
    t=np.zeros((H,W));amp=.5
    for k in range(o): t+=amp*noise(fx*2**k,fy*2**k,seed+k); amp*=.52
    return t/t.max()
Y,X=np.mgrid[0:H,0:W]; u,v=X/W,Y/H
hexc=lambda h:np.array([int(h[i:i+2],16) for i in (1,3,5)])/255
def ramp(t,stops):
    t=np.clip(t,0,1); out=np.zeros(t.shape+(3,))
    for (a,ca),(b,cb) in zip(stops,stops[1:]):
        m=(t>=a)&(t<=b); k=((t-a)/(b-a))[...,None]; k=k*k*(3-2*k); out=np.where(m[...,None],hexc(ca)*(1-k)+hexc(cb)*k,out)
    return out
sky=ramp(v,[(0,'#0d090d'),(.35,'#1f0f18'),(.62,'#4a1524'),(.82,'#a02c30'),(1,'#f28a4a')])
cx,cy=.70,.86; d=np.sqrt(((u-cx)*W/H)**2+((v-cy)*1.25)**2)
sun=np.exp(-(d/.16)**2)*1.0+np.exp(-(d/.42)**2)*.55+np.exp(-(d/.9)**2)*.22
sky+=sun[...,None]*hexc('#ff9a55')*.9
# nubes en capas, encendidas por debajo
for seed,fy,lo,h,amt,dk in ((11,5,.50,.30,.85,'#2a101a'),(31,7,.56,.52,.8,'#3a1220'),(57,9,.60,.70,.7,'#51182a')):
    warp=fbm(3,3,seed+90)*.35; n=fbm(4,fy,seed); n2=np.roll(n,-9,axis=0)
    band=np.exp(-((v-h)/.17)**2); m=np.clip((n+warp-lo)/.16,0,1)*band*amt
    lit=np.clip((n-n2)*9+.35,0,1)*np.exp(-(d/.75)**2)
    col=hexc(dk)[None,None]*(1-lit[...,None])+hexc('#ff8d52')*lit[...,None]
    sky=sky*(1-m[...,None])+col*m[...,None]
st=np.zeros((H,W)); 
for _ in range(420):
    x,y=int(rng.random()*W),int(rng.random()**1.7*H*.5); st[y,x]=rng.random()**3
st=np.array(Image.fromarray((st*255).astype('uint8')).filter(ImageFilter.GaussianBlur(.9)),float)/255*5
sky+=st[...,None]*hexc('#ffe6d0')
sky=np.clip(sky,0,1)**.95
img=Image.fromarray((sky*255).astype('uint8')).convert('RGBA')
def layer(draw,blur=0,ss=2):
    l=Image.new('RGBA',(W*ss,H*ss),(0,0,0,0)); draw(ImageDraw.Draw(l),ss); l=l.resize((W,H),Image.LANCZOS)
    return l.filter(ImageFilter.GaussianBlur(blur)) if blur else l
# montes lejanos
def hills(col,base,amp,seed):
    r=np.random.default_rng(seed); ph=r.random(5)*6
    def f(dr,ss):
        p=[(0,H*ss)]+[(x*ss,(base-amp*(.5*np.sin(x/310+ph[0])+.3*np.sin(x/140+ph[1])+.12*np.sin(x/61+ph[2])))*ss) for x in range(0,W+1,4)]+[(W*ss,H*ss)]; dr.polygon(p,fill=col)
    return f
img.alpha_composite(layer(hills((110,30,42,235),742,46,3),1.2)); img.alpha_composite(layer(hills((64,20,32,250),790,38,5),.6))
# tejados
def roofs(col,base,seed,hmin,hmax,wmin,wmax,win):
    r=np.random.default_rng(seed)
    def f(dr,ss):
        x=-40
        while x<W+40:
            w=r.uniform(wmin,wmax); h=r.uniform(hmin,hmax); y=base-h; k=r.random()
            if k<.6: dr.polygon([((x-14)*ss,y*ss),((x+w*.5)*ss,(y-h*.42)*ss),((x+w+14)*ss,y*ss)],fill=col)
            else: dr.rectangle([x*ss,(y-10)*ss,(x+w)*ss,y*ss],fill=col); dr.rectangle([(x+w*.2)*ss,(y-34)*ss,(x+w*.2+3)*ss,y*ss],fill=col); dr.line([((x+w*.2-12)*ss,(y-28)*ss),((x+w*.2+15)*ss,(y-28)*ss)],fill=col,width=2*ss)
            dr.rectangle([x*ss,y*ss,(x+w)*ss,H*ss],fill=col)
            if win:
                for _ in range(int(w/46)):
                    if r.random()<.55: a=x+r.uniform(10,w-26); b=y+r.uniform(12,max(14,h*.5)); dr.rectangle([a*ss,b*ss,(a+13)*ss,(b+15)*ss],fill=(255,196,110,230))
            x+=w+r.uniform(-6,22)
    return f
img.alpha_composite(layer(roofs((38,14,24,255),850,21,28,66,70,150,False),.5)); img.alpha_composite(layer(roofs((18,9,14,255),905,8,46,104,110,230,True)))
# postes y cables
def poles(dr,ss):
    c=(14,7,11,255); P=[(-60,470),(520,520),(1120,500),(1690,540),(2290,500)]
    for x,y in P:
        dr.line([(x*ss,y*ss),(x*ss,H*ss)],fill=c,width=11*ss)
        for k,wd in ((26,74),(62,58)): dr.line([((x-wd)*ss,(y+k)*ss),((x+wd)*ss,(y+k)*ss)],fill=c,width=6*ss); [dr.rectangle([(x+q*wd-4)*ss,(y+k-13)*ss,(x+q*wd+4)*ss,(y+k)*ss],fill=c) for q in (-.9,-.45,.45,.9)]
        dr.rounded_rectangle([(x+8)*ss,(y+92)*ss,(x+36)*ss,(y+146)*ss],6*ss,fill=c)
    for (x0,y0),(x1,y1) in zip(P,P[1:]):
        for k,q,sag in ((13,-66,52),(13,-33,60),(13,33,66),(13,66,58),(49,-50,74),(49,50,82)):
            pts=[((x0+q+(x1-x0)*t)*ss,(y0+k+(y1-y0)*t+sag*4*t*(1-t))*ss) for t in np.linspace(0,1,60)]; dr.line(pts,fill=(14,7,11,235),width=int(2.2*ss),joint='curve')
img.alpha_composite(layer(poles))
# brasas
def embers(dr,ss):
    for _ in range(210):
        x=(cx+rng.normal(0,.26))*W; y=(1-rng.random()**1.4)*H*.98; r=rng.uniform(.8,3.1); a=int(rng.uniform(90,255)); dr.ellipse([(x-r)*ss,(y-r)*ss,(x+r)*ss,(y+r)*ss],fill=(255,int(rng.uniform(140,225)),90,a))
e=layer(embers); img.alpha_composite(e.filter(ImageFilter.GaussianBlur(5))); img.alpha_composite(e)
img=img.convert('RGB'); img.save('cielo.png'); img.resize((1100,450),Image.LANCZOS).save('cielo_v.png'); img.save('cielo.jpg',quality=86); import os; print(os.path.getsize('cielo.jpg')//1024,'KB')
