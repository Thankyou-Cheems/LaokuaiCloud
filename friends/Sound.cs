using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
using Concentus.Structs;
using Concentus.Enums;
using NAudio.Wave;

namespace Laokuai {
sealed class Level {
    double noise=-63, learned, applied;
    int hold, speech;
    public double Gain => applied;
    public static double Db(double a)=>20*Math.Log10(Math.Max(0.00001,a));
    public static double Rms(short[] s){
        double sum=0;foreach(short v in s)sum+=(double)v*v;
        return Db(Math.Sqrt(sum/s.Length)/32768);
    }
    public float Apply(short[] s,bool enabled){
        double db=Rms(s),peak=0;
        foreach(short v in s)peak=Math.Max(peak,Math.Abs((int)v)/32768d);
        if(db<noise+8||db<-49)noise+=.04*(Math.Max(-75,db)-noise);
        bool active=db>Math.Max(-52,noise+10);
        speech=active?speech+1:0;
        if(speech>=6){
            hold=6;
            double target=Math.Min(Math.Max(-12,Math.Min(16,-21-db)),Math.Max(0,-42-noise));
            learned+=Math.Max(-.09,Math.Min(target-learned>10&&noise< -55&&learned<8?.08:.03,target-learned));
        }else if(hold>0)hold--;
        double goal=enabled?Math.Min(learned,hold>0?Math.Max(0,Math.Min(-42-noise,-20-Db(peak))):0):0;
        applied=enabled?applied+(goal<applied?goal-applied:(goal-applied)*.28):0;
        return (float)Math.Pow(10,applied/20);
    }
}
sealed class Gate {
    long until;
    bool held;
    public bool Blocked {get;private set;}
    public bool Step(bool inGame,bool down,long now,bool valid=true){
        if(!valid)return Blocked;
        if(down&&inGame)held=true;
        if(held&&!down){held=false;until=now+200;}
        return Blocked=held||now<until;
    }
    [DllImport("user32.dll")]static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out int id);
    IntPtr last;
    bool squad;
    public bool Poll(bool enabled,long now,Bindings keys){
        if(!enabled){held=false;until=0;return Blocked=false;}
        try{
            var h=GetForegroundWindow();
            if(h==IntPtr.Zero)return Blocked;
            if(h!=last){
                GetWindowThreadProcessId(h,out int pid);
                using(var p=Process.GetProcessById(pid)){
                    string n=p.ProcessName;
                    squad=n.Equals("SquadGame",StringComparison.OrdinalIgnoreCase)||n.Equals("SquadGame-Win64-Shipping",StringComparison.OrdinalIgnoreCase);
                }
                last=h;
            }
            return Step(squad,keys.BlockVoice(),now);
        }catch{return Blocked;}
    }
}

sealed class Sound : IWaveProvider,IDisposable {
    volatile WaveInEvent input;
    volatile bool micFailed;
    readonly WaveOutEvent output=new WaveOutEvent{DesiredLatency=80,NumberOfBuffers=4};
    readonly OpusEncoder encoder=new OpusEncoder(48000,1,OpusApplication.OPUS_APPLICATION_VOIP);
    readonly short[] pcm=new short[960];
    readonly byte[] encoded=new byte[400];
    readonly Group group;
    readonly Gate gate=new Gate();
    volatile bool disposed;
    public volatile bool Suppressed,Speaking,Failed;
    readonly MicOptions options;
    volatile MicChain chain;
    public volatile MicChain Trial;
    readonly object cueLock=new object();
    short[] cue;
    int cuePos;
    public void PlayCue(short[] data){lock(cueLock){cue=data;cuePos=0;}}
    void MixCue(){
        lock(cueLock){
            if(cue==null)return;
            for(int i=0;i<samples.Length&&cuePos<cue.Length;i++)
                samples[i]=(short)Math.Max(-32767,Math.Min(32767,samples[i]+cue[cuePos++]));
            if(cuePos>=cue.Length)cue=null;
        }
    }
    int at=960;
    readonly short[] samples=new short[960];
    public WaveFormat WaveFormat {get;}=new WaveFormat(48000,16,1);
    AudioPort capture;
    int bitrate=24000;
    long nextRate;
    public volatile int Meter;
    public Sound(Group group,AudioPort playback,AudioPort microphone,MicOptions settings){
        options=settings;
        this.group=group;output.DeviceNumber=playback.CheckedNumber();capture=microphone;
    }
    public void ChangeInput(AudioPort port){
        StopInput();capture=port;micFailed=false;
    }
    public void Start(){
        encoder.Bitrate=24000;
        output.Init(this);output.PlaybackStopped+=(o,e)=>{if(!disposed)Failed=true;};
        output.Play();
    }
    void StopInput(){
        var mic=input;input=null;Speaking=false;Suppressed=false;Meter=0;
        var filter=chain;chain=null;filter?.Dispose();
        if(mic==null)return;
        mic.DataAvailable-=Send;
        try{mic.StopRecording();}catch{}
        try{mic.Dispose();}catch{}
    }
    public bool UpdateMicrophone(){
        if(group.Muted||micFailed){
            StopInput();bool ok=!micFailed;micFailed=false;return ok;
        }
        if(input!=null)return true;
        try{
            if(capture==null)return false;
            var mic=new WaveInEvent{DeviceNumber=capture.CheckedNumber(),WaveFormat=new WaveFormat(48000,16,1),BufferMilliseconds=20,NumberOfBuffers=4};
            chain=new MicChain(options);input=mic;
            mic.RecordingStopped+=(o,e)=>{if(input==mic)micFailed=true;};
            mic.DataAvailable+=Send;mic.StartRecording();return true;
        }catch{StopInput();return false;}
    }
    void Send(object sender,WaveInEventArgs e){
        try{
            if(disposed||input!=sender)return;
            Suppressed=gate.Poll(group.Squad,Group.Now,group.Keys);
            if(group.Muted||group.Deaf||group.Room==0||e.BytesRecorded!=1920){Speaking=false;Meter=0;return;}
            var filter=chain;if(filter==null)return;
            Buffer.BlockCopy(e.Buffer,0,pcm,0,1920);
            bool active=filter.Process(pcm,out int level);
            Meter=level;
            Speaking=active&&!Suppressed&&(!group.Keys.PushToTalk||group.Keys.Pressed(5));
            if(!Speaking)return;
            if(Group.Now>=nextRate){
                nextRate=Group.Now+1000;
                int rate=group.VoiceBitrate();
                if(rate!=bitrate){encoder.Bitrate=rate;bitrate=rate;}
            }
            int count=encoder.Encode(pcm,0,960,encoded,0,encoded.Length);
            if(!disposed&&input==sender&&!group.Muted&&(!group.Keys.PushToTalk||group.Keys.Pressed(5))&&!gate.Poll(group.Squad,Group.Now,group.Keys))group.Speak(encoded,count);
        }catch{micFailed=true;}
    }
    public int Read(byte[] buffer,int offset,int count){
        try{
            for(int i=0;i<count;i+=2){
                if(at==960){
                    group.Mix(samples);MixCue();
                    chain?.Reference(samples);Trial?.Reference(samples);at=0;
                }
                short s=samples[at++];buffer[offset+i]=(byte)s;buffer[offset+i+1]=(byte)(s>>8);
            }
        }catch{Array.Clear(buffer,offset,count);Failed=true;}
        return count;
    }
    public void Dispose(){
        disposed=true;
        StopInput();
        try{output.Stop();}catch{}
        try{output.Dispose();}catch{}
    }
}
}
