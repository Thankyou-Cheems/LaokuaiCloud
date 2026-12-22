using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Threading.Tasks;
using NAudio.Wave;

namespace Laokuai {
sealed partial class Group {
    readonly float[] mix=new float[960];
    float mixGain=1;
    public volatile float OutputVolume=1;
    public volatile bool Muted=true,Deaf,Leveling=true,Squad=true;
    public volatile int Room,Rate=24000,Epoch;
    public volatile Bindings Keys=new Bindings(Bindings.Defaults);
    public int VoiceBitrate()=>Rate;
    public void Speak(byte[] frame,int count){
        int epoch=Epoch;
        if(!Muted&&!Deaf&&Room>0)Bridge.Emit(new{kind="frame",epoch,data=Convert.ToBase64String(frame,0,count)});
    }
    public void Dispose(){}
}
sealed class AudioWorker:IDisposable {
    readonly Group group=new Group();
    readonly MicOptions options=new MicOptions();
    Sound sound;
    Profile cfg=new Profile();
    long reportAt,scanAt,retry,watchdog;
    AudioPort[] ports;
    AudioPort input,output;
    Task<AudioPort[]> scanning;
    bool micDown,deafDown;
    WaveInEvent record;
    MicTrial trial;
    WaveOutEvent player;
    RawSourceWaveStream source;
    long stopAt;
    byte[] samples;
    bool testing;
    void CloseSound(){
        sound?.Dispose();sound=null;
    }
    void Mute(string reason){
        group.Muted=true;
        Bridge.Emit(new{kind="mute",text=reason});
    }
    void Remap(){
        if(ports==null)return;
        var mic=AudioPort.Resolve(ports,true,cfg.input);
        var speaker=AudioPort.Resolve(ports,false,cfg.output);
        if(!AudioPort.Same(input,mic)||!AudioPort.Same(output,speaker)){
            StopTrial();
            if(!AudioPort.Same(output,speaker)){CloseSound();retry=0;}
            else sound?.ChangeInput(mic);
            input=mic;output=speaker;
        }
        if(!group.Muted&&(input==null||output==null))Mute("音频设备不可用，已静音。");
    }
    void Configure(Request r){
        watchdog=Group.Now+2500;
        if(r.room!=group.Room||r.deaf!=group.Deaf){
            group.Muted=true;CloseSound();StopTrial();retry=0;
            group.Peers.Clear();
        }
        group.Epoch=r.epoch;
        cfg=r.cfg;group.Room=r.room;group.Deaf=r.deaf;
        group.Muted=r.muted||r.room==0||r.deaf||testing;group.Leveling=cfg.balance;group.Squad=cfg.protect;
        group.Keys=new Bindings(cfg.bindings);group.Rate=r.rate;group.OutputVolume=cfg.master/100f;
        options.Noise=cfg.noise;options.Echo=cfg.echo;options.Threshold=-cfg.threshold;
        lock(group.Sync){
            foreach(string key in group.Peers.Keys.Where(ip=>!r.members.Any(m=>m.ip==ip)).ToArray())group.Peers.Remove(key);
            foreach(var m in r.members){
                if(!group.Peers.TryGetValue(m.ip,out var peer)||m.id!=peer.Id)
                    group.Peers[m.ip]=peer=new Peer(m.ip){Id=m.id,Room=r.room};
                peer.Volume=m.volume;
            }
        }
        Remap();
        if(!cfg.chimes&&!testing)StopPlayback();
    }
    public void Handle(Request r){
        try{
            switch(r.op){
                case "sync":Configure(r);break;
                case "frame":
                    if(group.Deaf||group.Room==0||group.Epoch!=r.epoch)break;
                    if(group.Peers.TryGetValue(r.ip,out var p)){
                        var frame=Convert.FromBase64String(r.data);
                        lock(group.Sync)p.Push(r.seq,frame,Group.Now);
                    }
                    break;
                case "cue":
                    if(output==null||testing||!cfg.chimes||cfg.master==0)break;
                    var signal=Desktop.Chime((Cue)r.cue,cfg.master/100d);
                    if(sound!=null)sound.PlayCue(signal);
                    else {
                        var bytes=new byte[signal.Length*2];Buffer.BlockCopy(signal,0,bytes,0,bytes.Length);Play(bytes);
                    }
                    break;
                case "trial":Test(true);break;
                case "tone":Test(false);break;
                case "cancel":StopTrial();break;
                case "scan":scanAt=0;break;
            }
        }catch{StopTrial();Bridge.Message("音频操作失败，请检查设备或系统授权。");}
    }
    void Play(byte[] pcm){
        StopPlayback();
        samples=pcm;source=new RawSourceWaveStream(new MemoryStream(pcm),new WaveFormat(48000,16,1));
        player=new WaveOutEvent{DeviceNumber=output.CheckedNumber(),DesiredLatency=80};
        player.Init(source);player.Play();stopAt=Group.Now+pcm.Length/96+200;
    }
    void StopPlayback(){
        try{player?.Dispose();}catch{}
        player=null;source?.Dispose();source=null;
        if(samples!=null)Array.Clear(samples,0,samples.Length);
        samples=null;
    }
    void StopRecording(){
        var mic=record;record=null;
        if(sound!=null)sound.Trial=null;
        try{mic?.StopRecording();}catch{}
        try{mic?.Dispose();}catch{}
    }
    void StopTrial(){
        StopRecording();StopPlayback();trial?.Dispose();trial=null;testing=false;
    }
    void Test(bool microphone){
        StopTrial();
        if(output==null||cfg.master==0||microphone&&input==null){Bridge.Message("请检查输入、输出设备与总音量。");return;}
        if(!group.Muted){Bridge.Message("请先静音后测试。");return;}
        testing=true;
        if(!microphone){
            var tone=Desktop.Chime(Cue.Join,cfg.master/100d);
            var bytes=new byte[tone.Length*2];Buffer.BlockCopy(tone,0,bytes,0,bytes.Length);Play(bytes);return;
        }
        var test=new MicTrial(options);
        trial=test;if(sound!=null)sound.Trial=trial.Filter;
        var mic=new WaveInEvent{DeviceNumber=input.CheckedNumber(),WaveFormat=new WaveFormat(48000,16,1),BufferMilliseconds=20,NumberOfBuffers=4};
        record=mic;
        mic.DataAvailable+=(s,e)=>{
            if(record!=mic)return;
            try{if(test.Capture(e.Buffer,e.BytesRecorded))return;}catch{test.Failed=true;}
            try{mic.StopRecording();}catch{}
        };
        mic.StartRecording();stopAt=Group.Now+5050;
    }
    void Devices(long now){
        if(scanning==null&&now>=scanAt){scanning=Task.Run(()=>AudioPort.Scan());scanAt=now+2500;}
        if(scanning==null||!scanning.IsCompleted)return;
        var finished=scanning;scanning=null;
        if(finished.IsFaulted){if(!group.Muted)Mute("读取设备失败。");return;}
        ports=finished.Result;Remap();
        Bridge.Emit(new{kind="devices",ports=ports.Select(p=>new{id=p.Id,name=p.Name,input=p.Input,system=p.Default}).ToArray()});
    }
    void Update(long now){
        Devices(now);
        if(now>watchdog&&!group.Muted)Mute("语音控制超时，已静音。");
        var active=group.Room>0&&!group.Deaf&&group.Peers.Count>0&&output!=null;
        if(sound!=null&&(!active||sound.Failed)){
            if(sound.Failed){Mute("播放已中断，正在重试。");retry=now+3500;}
            CloseSound();
        }
        if(active&&sound==null&&now>=retry){
            sound=new Sound(group,output,input,options){Trial=trial?.Filter};sound.Start();
        }
        if(sound!=null&&!sound.UpdateMicrophone())Mute("麦克风不可用，仍可收听。");
        if(now>=stopAt){
            if(trial!=null){
                StopRecording();
                var data=trial.Finish(cfg.master/100d);trial.Dispose();trial=null;
                if(data==null||!data.Any(v=>v!=0)){StopTrial();Bridge.Message("没有检测到声音，请调高灵敏度。");}
                else Play(data);
            }else if(player!=null)StopTrial();
        }
        bool m=group.Keys.Pressed(3),d=group.Keys.Pressed(4);
        if(group.Room!=0&&!testing){
            if(d&&!deafDown)Bridge.Emit(new{kind="shortcut",key="deaf"});
            else if(m&&!micDown)Bridge.Emit(new{kind="shortcut",key="mic"});
        }
        micDown=m;deafDown=d;
        if(now<reportAt)return;
        reportAt=now+140;
        lock(group.Sync)Bridge.Emit(new{kind="levels",epoch=group.Epoch,
            talking=sound?.Speaking==true,blocked=sound?.Suppressed==true,
            meter=trial?.Meter??sound?.Meter??0,trial=trial!=null?"record":testing?"play":"",
            playing=sound!=null,peers=group.Peers.Select(pair=>new{ip=pair.Key,db=pair.Value.Gain,heard=now-pair.Value.Decoded<550}).ToArray()});
    }
    public void Tick(){
        try{Update(Group.Now);}catch{
            CloseSound();StopTrial();retry=Group.Now+4000;
            Mute("音频设备暂时不可用，游戏网络保持连接。");
        }
    }
    public void Dispose(){StopTrial();CloseSound();}
}
}
