#!/usr/bin/env python3
"""The announcement: Daggerfall's own opening, its ghosts, you, the world;
only then the port. trailer.py [-d] [SEGMENT..]: -d a draft, SEGMENTs only
those shot again. Pictures: a list of segments cut end to end; sound: a list
of takes laid on the film's own clock, mixed here (numpy). Wants, in $FILM:
the clips (clip.sh: every one named in SEG, and ORIG=1 gate), the game's
movies as vid/NAME.mkv (ffmpeg -i ARENA2/NAME.VID) and its songs as
songs/NAME.wav (daggerfall --shot F --song NAME.HMI --wav OUT --turns 1500);
$ARENA2 the game's own data. Nothing of the game's is kept here."""
import subprocess,sys,os,struct,numpy as np
from concurrent.futures import ThreadPoolExecutor
S=os.environ['FILM'].rstrip('/')+'/'; F=S; V=S+'vid/'; T=S+'tr/'; os.makedirs(T,exist_ok=True)
SND=os.environ['ARENA2'].rstrip('/')+'/DAGGER.SND'
draft='-d' in sys.argv; N='/usr/share/fonts/truetype/noto/'
DISP,TEXT,ITAL=N+'NotoSerifDisplay-Regular.ttf',N+'NotoSerif-Regular.ttf',N+'NotoSerif-Italic.ttf'
GOLD,PALE,DIM='0xD6AE57','0xF0E6D0','0xB9AE9C'
ENC=['-r','60','-pix_fmt','yuv420p','-c:v','libx264','-preset','ultrafast' if draft else 'fast','-crf','20' if draft else '14','-video_track_timescale','60000']
def run(a):
    r=subprocess.run(a,capture_output=True,text=True)
    if r.returncode: sys.exit(' '.join(a)[:900]+'\n'+r.stderr[-2500:])
def text(s,size,y,font=TEXT,col=PALE,t0=0.,t1=99.,d=.35,x='(w-text_w)/2'):
    p=T+'t%d.txt'%(abs(hash((s,size,y,t0)))) ; open(p,'w').write(s)
    return f"drawtext=fontfile={font}:textfile={p}:fontsize={size}:fontcolor={col}:x={x}:y={y}:shadowcolor=black@0.8:shadowx=2:shadowy=2:alpha='clip(min((t-{t0})/{d},({t1}-t)/{d}),0,1)'"
FIT={'port':'null',                                                   # filmed at 1080p
 'film':'scale=1440:1080:flags=lanczos,pad=1920:1080:240:0:black,setsar=1',   # a 4:3 movie
 'wide':'crop=320:112:0:44,scale=1920:806:flags=lanczos,pad=1920:1080:0:137:black,setsar=1'} # its letterboxed band filling the screen
BAR=2.582
SEG=[];AT={};clock=0.
def seg(name,src,ss,d,fit='port',fin=0.,fout=0.,sub=(),vf=None,speed=1.):
    """`d` seconds of film from `ss`; `sub`: (words, from, to) on the segment's clock."""
    global clock
    d=round(d*60)/60; AT[name]=clock; clock+=d; SEG.append((name,src,ss,d,fit,fin,fout,sub,vf,speed))
E11,EMP,ARMY,LOGO=V+'anim0011.mkv',V+'dag2.mkv',V+'anim0013.mkv',V+'anim0001.mkv'
c=lambda n,k=None:F+f'{n}/{k or n}.mkv'
# --- the Emperor
seg('palace',E11,.3,4.2,'film',speed=1.25,sub=[('Excuse the gloom\u2026',2.55,4.05)])
seg('gloom',EMP,7.2,3.6,'film',sub=[('\u2026but none may know of this meeting.',1.15,3.5)])
seg('trouble',EMP,13.0,2.9,'film',sub=[('The nature of my trouble is darker still.',.1,2.8)])
seg('king',EMP,17.9,6.3,'film',sub=[('Over a year ago, King Lysandus of Daggerfall',.1,3.3),('died honorably on the field of battle.',3.35,6.2)])
seg('grieve',EMP,34.8,2.9,'film',sub=[('I did grieve for him\u2026',.2,2.4)])
seg('street',c('night'),2.3,2.7,sub=[('\u2026but his spirit does not rest.',.45,2.65)])
seg('army',ARMY,.1,3.7,'wide',sub=[('With a spectral army he haunts his former kingdom\u2026',.3,3.65)])
seg('ghosts',c('ghosts'),.3,5.54,sub=[('\u2026crying for revenge.',.05,1.5)])
seg('dark',None,0,.9)
seg('rest',EMP,105.9,3.25,'film',.25,sub=[('Now, my champion, rest well this night\u2026',.2,3.2)])
seg('sail',EMP,110.35,4.55,'film',sub=[('\u2026for tomorrow you sail for the kingdom of Daggerfall.',.05,4.4)])
seg('logo',LOGO,7.15,3.4,'film',0,.5)
# --- you
seg('map',c('you','map'),.3,2.9,fin=.3)
seg('quiz1',c('you','quiz'),0.,2.7)
seg('quiz2',c('you','quiz'),11.95,2.1)
seg('name',c('face','name'),.4,1.9)
seg('face',c('face'),.4,2.2)
seg('hall',c('hall'),0.,3.95,fin=.3)
# --- the world: cuts on the bars of FDAY___D (first downbeat .61 in)
seg('crane',c('crane'),0.,.61+2*BAR-.35,fin=.35)
seg('mountains',c('mountains'),1.,BAR)
seg('jungle',c('jungle'),.5,BAR)
seg('rain',c('rain'),.6,BAR)
seg('snow',c('snow'),0.,BAR)
seg('dusk',c('dusk'),3.35,BAR)
# --- the port
seg('wipe','wipe',.2,2*BAR)
CARDS=[('Daggerfall, rebuilt in Rust','routine by routine','woods'),
       ('2,792 routines','checked against the original program','street'),
       ('2 to 5 milliseconds a frame','modern renderer, 1920 \u00d7 1200, RTX 3060 Ti','desert')]
for i,(a,b,bg) in enumerate(CARDS): seg(f'card{i}',c(bg),.4+i*.3,BAR,vf=(a,b))
seg('end','end',0,2*BAR+.6,fout=.6)
seg('dark2',None,0,1.5)
seg('last',c('ghosts'),4.15,.85)
seg('dark3',None,0,1.6)
TOTAL=clock
def make(s):
    name,src,ss,d,fit,fin,fout,sub,vf,speed=s; out=T+name+'.mp4'; fl=[]
    if src is None: return run(['ffmpeg','-v','error','-y','-f','lavfi','-i',f'color=c=black:s=1920x1080:r=60:d={d}','-t',str(d)]+ENC+[out])
    if src=='end':
        fl=[text('DAGGERFALL',130,330,DISP,GOLD,.25,d+9),text('an unofficial port to Rust',42,520,TEXT,PALE,.7,d+9),
            text('Needs your own copy of the game.',32,640,TEXT,DIM,1.3,d+9),
            text('An unofficial fan project, not affiliated with Bethesda Softworks or ZeniMax Media.',26,980,TEXT,DIM,1.3,d+9),f'fade=out:st={d-fout}:d={fout}']
        return run(['ffmpeg','-v','error','-y','-ss','0.5','-i',c('mountains'),'-vf','tpad=stop_mode=clone:stop_duration=9,gblur=sigma=10,colorlevels=romax=0.30:gomax=0.30:bomax=0.30,'.replace('colorlevels=romax=0.30:gomax=0.30:bomax=0.30','lutrgb=r=val*0.3:g=val*0.3:b=val*0.34')+','.join(fl),'-t',str(d)]+ENC+[out])
    if src=='wipe':
        a,b=1.45,3.5
        lab=','.join([text('1996',54,70,DISP,PALE,.2,2.2,x='150'),text('now',54,70,DISP,PALE,2.7,d+9,x='w-text_w-150')])
        g=(f"[1:v]fps=60,format=yuv420p,trim=start={ss+a}:end={ss+d+1},setpts=PTS-STARTPTS[m];[0:v]fps=60,format=yuv420p,trim=start={ss}:end={ss+b},setpts=PTS-STARTPTS[o];"
           f"color=c=0xE8C878:s=6x1080:r=60:d={d}[bar];[o][m]xfade=transition=wipeleft:duration={b-a}:offset={a}[x0];"
           f"[x0][bar]overlay=x='W*(1-(t-{a})/{b-a})-3':y=0:eval=frame:enable='between(t,{a},{b})'[x];[x]{lab}[v]")
        return run(['ffmpeg','-v','error','-y','-i',F+'gate_o/gate.mkv','-i',c('gate'),'-filter_complex',g,'-map','[v]','-t',str(d)]+ENC+[out])
    fl=[f'setpts=(PTS-STARTPTS)/{speed}','fps=60',FIT[fit],'tpad=stop_mode=clone:stop_duration=4']
    if vf: fl+=['gblur=sigma=7','lutyuv=y=16+(val-16)*0.42',text(vf[0],74,440,DISP,GOLD,.08,d-.05,.22),text(vf[1],38,560,TEXT,PALE,.3,d-.05,.22)]
    if fin: fl.append(f'fade=in:d={fin}')
    if fout: fl.append(f'fade=out:st={d-fout}:d={fout}')
    fl+=[text(w,46,'640' if name=='palace' else 'h-96',ITAL,PALE,a,b,.18) for w,a,b in sub]
    run(['ffmpeg','-v','error','-y','-ss',str(ss),'-t',str(d*speed+1),'-i',src,'-vf',','.join(fl),'-t',str(d),'-an']+ENC+[out])
# --- sound
SR=48000; MIX=np.zeros((int((TOTAL+1)*SR),2),np.float32)
def pcm(p,ss,d,raw=None):
    inp=['-f','u8','-ar','11025','-ac','1','-i','-'] if raw else ['-ss',str(ss),'-t',str(d),'-i',p]
    o=subprocess.run(['ffmpeg','-v','error']+inp+['-ac','2','-ar',str(SR),'-af','highpass=f=35','-f','f32le','-'],input=raw,capture_output=True).stdout
    return np.frombuffer(o,np.float32).reshape(-1,2).copy()
def lay(x,at,db=0,fi=.02,fo=.05):
    n=len(x); a=int(at*SR); g=np.ones(n,np.float32); i,o=int(fi*SR),int(fo*SR)
    g[:i]*=np.sin(np.linspace(0,np.pi/2,i))**1; g[n-o:]*=np.cos(np.linspace(0,np.pi/2,o))
    x=x*g[:,None]*10**(db/20); e=min(a+n,len(MIX)); MIX[a:e]+=x[:e-a]
def snd(i):
    d=open(SND,'rb').read(); n=struct.unpack('<H',d[:2])[0]; t=len(d)-8*n
    sizes=[struct.unpack('<HHI',d[t+8*k:t+8*k+8])[2] for k in range(n)]; o=t-sum(sizes); return d[o+sum(sizes[:i]):o+sum(sizes[:i+1])]
def film(p,ss,d,at,db=0,fi=.06,fo=.12): lay(pcm(p,ss,d),at,db,fi,fo)
def verb(x,t=1.8,wet=.5):
    n=int(t*SR); r=np.random.default_rng(7).standard_normal((n,2))*np.exp(-np.linspace(0,7,n))[:,None]; L=len(x)+n; m=1<<(L-1).bit_length()
    y=np.fft.irfft(np.fft.rfft(np.vstack([x,np.zeros((m-len(x),2))]),axis=0)*np.fft.rfft(np.vstack([r,np.zeros((m-n,2))]),axis=0),axis=0)[:L]
    y*=np.abs(x).max()/np.abs(y).max()*wet; y[:len(x)]+=x; return y.astype(np.float32)
def sound():
    A=AT; W=lambda n,k=None:c(n,k).replace('.mkv','.wav'); M=lambda n:S+f'songs/{n}.wav'
    film(EMP,7.2-A['gloom'],10.8-(7.2-A['gloom']),0,6,1.2)
    film(EMP,12.9,3.0,A['trouble']-.1,6); film(EMP,17.8,6.4,A['king']-.1,6)
    film(EMP,34.7,5.7,A['grieve']-.1,8); film(EMP,41.5,5.5,A['army']+.1,6,.1,.7)
    # the wraith: the song that swells with it, its cry, the blows
    lay(pcm(M('11FM'),1.4,5.54),A['ghosts'],3,.2,.02)
    # (its own cry and blows, as the game played them)
    lay(verb(pcm(W('ghosts'),.3,5.5),1.6,.25),A['ghosts'],-1,.6,.05)
    film(EMP,105.8,3.4,A['rest']-.05,4,.15); film(EMP,110.25,4.7,A['sail']-.1,4)
    film(LOGO,7.2,3.4,A['logo']+.05,3,.01,.6)
    # you
    lay(pcm(M('FDUNGN4'),2.6,A['crane']-A['map']+.3),A['map'],4,.5,.5)
    for n,t in(('quiz1',1.0),('quiz2',.2)): lay(verb(pcm(None,0,0,snd(16)),1.2,.4),A[n]+t,-2)
    film(W('hall'),0,3.6,A['hall'],3)
    # the world, on to the end
    lay(pcm(M('FDAY___D'),.35,A['dark2']-A['crane']),A['crane'],-.5,.05,2.4)
    for n,s0,db in(('crane',0,2),('mountains',1,2),('jungle',.5,2),('rain',.6,3),('snow',0,2)): film(W(n),s0,BAR if n!='crane' else 5.4,A[n],db,.1,.2)
    film(W('gate'),.2,2*BAR,A['wipe'],0,.1,.3)
    # the last word
    film(EMP,107.9,1.25,A['dark2']+.1,6,.05,.12)
    lay(verb(pcm(None,0,0,snd(455)),1.8,.5)[:int(2.4*SR)],A['last']-.1,-4,.01,.8); film(W('ghosts'),4.15,.85,A['last'],3)
    x=MIX[:int(TOTAL*SR)]
    x.astype(np.float32).tofile(T+'mix.f32')
if __name__=='__main__':
    only=[a for a in sys.argv[1:] if a in AT]
    with ThreadPoolExecutor(4) as ex:
        s=ex.submit(sound); list(ex.map(make,[s for s in SEG if not only or s[0] in only])); s.result()
    open(T+'list.txt','w').write(''.join(f"file '{s[0]}.mp4'\n" for s in SEG))
    raw=['-f','f32le','-ar',str(SR),'-ac','2','-i',T+'mix.f32']; g=0.
    for _ in range(3):
        o=subprocess.run(['ffmpeg','-hide_banner']+raw+['-af',f'volume={g}dB,alimiter=limit=0.84:level=false:attack=3:release=80,ebur128','-f','null','-'],capture_output=True,text=True).stderr
        I=float(o.rsplit('I:',1)[1].split('LUFS')[0]); g+=-15.5-I
    print(f'gain {g:.1f} dB from {I} LUFS')
    run(['ffmpeg','-v','error','-y','-f','concat','-safe','0','-i',T+'list.txt','-f','f32le','-ar',str(SR),'-ac','2','-i',T+'mix.f32','-map','0:v','-map','1:a','-c:v','copy',
         '-af',f'volume={g}dB,alimiter=limit=0.84:level=false:attack=3:release=80','-c:a','aac','-b:a','256k','-ar','48000','-t',f'{TOTAL:.3f}','-movflags','+faststart',S+'trailer.mp4'])
    for k,v in AT.items(): print(f'{k}@{v:.2f}',end=' ')
    print('total %.2f'%TOTAL)
