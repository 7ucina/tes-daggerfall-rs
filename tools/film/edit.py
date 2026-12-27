#!/usr/bin/env python3
# edit.py [-d]: the showcase film from the clips in $FILM (clip.sh, music.sh):
# titles, the wipe, the clips crossfaded, captions, sound; -d a quick draft
import subprocess,sys,os
S=os.environ['FILM'].rstrip('/')+'/'; F=S; T=S+'cut/'; os.makedirs(T,exist_ok=True)
draft='-d' in sys.argv
FONT='/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf'; BOLD='/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf'
def run(a):
    r=subprocess.run(a,capture_output=True,text=True)
    if r.returncode: sys.exit(' '.join(a)[:600]+'\n'+r.stderr[-2500:])
def dur(p): return float(subprocess.run(['ffprobe','-v','error','-show_entries','format=duration','-of','csv=p=0',p],capture_output=True,text=True).stdout)
def text(s,size,y,font=FONT,x='(w-text_w)/2',col='0xF0E6D0',a=None,shadow=True):
    p=T+'t%d.txt'%abs(hash((s,size,y))) ; open(p,'w').write(s)
    return f"drawtext=fontfile={font}:textfile={p}:fontsize={size}:fontcolor={col}:x={x}:y={y}"+(':shadowcolor=black@0.75:shadowx=2:shadowy=3' if shadow else '')+(f":alpha='{a}'" if a else '')
ENC=['-r','60','-pix_fmt','yuv420p','-c:v','libx264','-preset','ultrafast' if draft else 'fast','-crf','20' if draft else '12']
def fade(t0,t1,d=0.5): return f"clip(min((t-{t0})/{d},({t1}-t)/{d}),0,1)"
def card(name,d,lines,bg,ss=0):
    vf=','.join(text(s,z,y,f,col=c,shadow=False,a=fade(0.3+0.35*i,d-0.3)) for i,(s,z,y,f,c) in enumerate(lines))
    run(['ffmpeg','-v','error','-y','-ss',str(ss),'-t',str(d),'-i',F+f'{bg}/{bg}.mkv','-vf','tpad=stop_mode=clone:stop_duration=10,gblur=sigma=9,colorlevels=romax=0.36:gomax=0.36:bomax=0.36,'+vf,'-t',str(d)]+ENC+[T+name+'.mkv'])
GOLD='0xC9A24B'; PALE='0xF0E6D0'; DIM='0xC4B9A4'
CAP=text  # captions sit low left
def clip(name,cap,d=None,src=None,ss=0,y='h-110'):
    p=F+(src or f'{name}/{name}.mkv'); L=dur(p)-ss; d=min(d or L,L)
    vf=text(cap,40,y,x='90',a=fade(0.6,d-0.6,0.4)) if cap else 'null'
    run(['ffmpeg','-v','error','-y','-ss',str(ss),'-t',str(d),'-i',p,'-vf',vf]+ENC+[T+name+'.mkv'])
    w=p.replace('.mkv','.wav')
    if os.path.exists(w): run(['ffmpeg','-v','error','-y','-ss',str(ss),'-t',str(d),'-i',w,T+name+'.wav'])
def wipe():
    # the original on the left giving way to the modern renderer
    d=min(dur(F+'gate/gate.mkv'),dur(F+'gate_o/gate.mkv')); a,b=2.0,4.2
    lab=','.join([text('1996 renderer',40,'60',x='140',a=fade(0.3,2.6,0.3)),text('Modern renderer',40,'60',x='w-text_w-140',a=fade(3.4,d-0.2,0.3))])
    g=(f"[1:v]fps=60,format=yuv420p,trim=start={a},setpts=PTS-STARTPTS[m];[0:v]fps=60,format=yuv420p,trim=end={b},setpts=PTS-STARTPTS[o];"
       f"color=c=0xE8C878:s=6x1080:r=60:d={d}[bar];[o][m]xfade=transition=wipeleft:duration={b-a}:offset={a}[x0];"
       f"[x0][bar]overlay=x='W*(1-(t-{a})/{b-a})-3':y=0:eval=frame:enable='between(t,{a},{b})'[x];[x]{lab}[v]")
    run(['ffmpeg','-v','error','-y','-i',F+'gate_o/gate.mkv','-i',F+'gate/gate.mkv','-filter_complex',g,'-map','[v]','-t',str(d)]+ENC+[T+'wipe.mkv'])
    run(['ffmpeg','-v','error','-y','-i',F+'gate/gate.wav',T+'wipe.wav'])
from concurrent.futures import ThreadPoolExecutor
jobs=[
 lambda:card('title',4.0,[('DAGGERFALL',120,400,BOLD,GOLD),('rebuilt in Rust, routine by routine',46,570,FONT,PALE),('an unofficial fan project',30,660,FONT,DIM)],'mountains'),
 wipe,
 lambda:clip('street','Sun, shadows and grass'),
 lambda:clip('crane','Whole towns, not the nearest 75 metres'),
 lambda:clip('dusk','Shadows that follow the sun'),
 lambda:clip('night','Lamplight and lit windows'),
 lambda:clip('rain','Wet streets in the rain'),
 lambda:clip('snow','Snow in its season',d=4.0),
 lambda:clip('mountains','Optional real terrain'),
 lambda:clip('jungle',None,d=4.0),
 lambda:clip('hall','Firelight in Privateer\u2019s Hold'),
 lambda:clip('fight','The original\u2019s rules, underneath it all',ss=1.1,y='745'),
 lambda:card('facts',6.0,[('The same game underneath',64,300,BOLD,GOLD),('2,792 routines checked against the original program',40,470,FONT,PALE),('The new renderer only reads the game, never changes it',40,550,FONT,PALE),('2\u20135 ms a frame at 1920\u00d71200 on an RTX 3060 Ti',40,630,FONT,PALE)],'hall'),
 lambda:card('end',5.0,[('DAGGERFALL in Rust',80,360,BOLD,GOLD),('You need your own copy of the game',40,510,FONT,PALE),('Unofficial fan project. Not affiliated with or endorsed by',28,640,FONT,DIM),('Bethesda Softworks or ZeniMax Media.',28,685,FONT,DIM)],'dusk',1),
]
with ThreadPoolExecutor(3) as ex:
    for r in [ex.submit(j) for j in jobs]: r.result()
order=['title','wipe','street','crane','dusk','night','rain','snow','mountains','jungle','hall','fight','facts','end']
X=0.5; D=[dur(T+n+'.mkv') for n in order]
inp=[];g=[];last='[0:v]';at=0;starts=[0]
for n in order: inp+=['-i',T+n+'.mkv']
for i in range(1,len(order)):
    at+=D[i-1]-X; starts.append(at)
    g.append(f"{last}[{i}:v]xfade=transition=fade:duration={X}:offset={at:.4f}[v{i}]"); last=f'[v{i}]'
total=at+D[-1]
g.append(f"{last}fade=t=in:d=0.6,fade=t=out:st={total-1:.3f}:d=1,format=yuv420p[v]")
k=len(order); mix=[]
for n,s,d in zip(order,starts,D):
    if os.path.exists(T+n+'.wav') and n not in('title','facts','end'):
        inp+=['-i',T+n+'.wav']
        g.append(f"[{k}:a]afade=t=in:d=0.4,afade=t=out:st={d-0.5:.3f}:d=0.5,adelay={int(s*1000)}:all=1,volume=1.0[a{k}]"); mix.append(f'[a{k}]'); k+=1
inp+=['-i',F+'music.wav']
g.append(f"[{k}:a]atrim=0:{total:.3f},volume={os.environ.get('MUSIC','0.8')},afade=t=in:d=1,afade=t=out:st={total-3:.3f}:d=3[mu]")
g.append(''.join(mix)+f"[mu]amix=inputs={len(mix)+1}:normalize=0:duration=longest,loudnorm=I=-16:TP=-1.5:LRA=11,aresample=48000[a]")
out=S+('film-draft.mp4' if draft else 'daggerfall-showcase.mp4')
run(['ffmpeg','-v','error','-y']+inp+['-filter_complex',';'.join(g),'-map','[v]','-map','[a]','-t',f'{total:.3f}','-r','60','-c:v','libx264','-preset','veryfast' if draft else 'medium','-crf','24' if draft else '18','-pix_fmt','yuv420p','-c:a','aac','-b:a','192k','-movflags','+faststart',out])
print(out,round(total,2),'s',os.path.getsize(out)>>20,'MB'); print(list(zip(order,[round(s,2) for s in starts])))
