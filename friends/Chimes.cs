using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using NAudio.Wave;

namespace Laokuai {
enum Cue { Join,Leave,Arrive,Depart,Mute,Unmute,Deafen,Listen }
partial class Desktop {
    static readonly int[][] notes={
        new[]{440,660,880},new[]{880,660,440},new[]{554,740},new[]{740,554},
        new[]{392,294},new[]{392,587},new[]{440,330,220},new[]{220,330,440}
    };
    internal static short[] Chime(Cue cue,double volume){
        var tones=notes[(int)cue];
        var result=new short[tones.Length*3360];
        for(int j=0;j<tones.Length;j++)for(int i=0;i<3120;i++){
            double envelope=Math.Min(1,i/240d)*Math.Pow(1-i/3120d,1.6);
            result[j*3360+i]=(short)(volume*2550*envelope*Math.Sin(2*Math.PI*tones[j]*i/48000));
        }
        return result;
    }
#if !WINDOWS_BRIDGE
    WaveOutEvent cueOutput;
    RawSourceWaveStream cueSource;
    long cueEnd,lastPeerCue;
    HashSet<string> previousMembers;
    Cue? pendingCue;
    void StopCue(){
        pendingCue=null;sound?.PlayCue(null);
        try{cueOutput?.Dispose();}catch{}
        cueOutput=null;cueSource?.Dispose();cueSource=null;
    }
    void Announce(Cue cue){
        StopCue();
        if(quitting||C("Chimes").IsChecked!=true||Master.Value==0||checkUntil!=0||group?.Deaf==true&&cue!=Cue.Deafen)return;
        if(ports==null){pendingCue=cue;cueEnd=Group.Now+1300;ScanDevices();return;}
        if(speaker==null)return;
        try{
            var pcm=Chime(cue,Master.Value/100);
            if(sound!=null&&!sound.Failed){sound.PlayCue(pcm);return;}
            var data=new byte[pcm.Length*2];Buffer.BlockCopy(pcm,0,data,0,data.Length);
            cueSource=new RawSourceWaveStream(new MemoryStream(data),new WaveFormat(48000,16,1));
            cueOutput=new WaveOutEvent{DeviceNumber=speaker.CheckedNumber(),DesiredLatency=75};
            cueOutput.Init(cueSource);cueOutput.Play();cueEnd=Group.Now+550;
        }catch{StopCue();}
    }
    void NoticeMembers(long now){
        if(cueOutput!=null&&now>=cueEnd)StopCue();
        if(pendingCue.HasValue&&ports!=null&&now<cueEnd)Announce(pendingCue.Value);
        if(now>=cueEnd)pendingCue=null;
        if(group==null||group.Room==0){previousMembers=null;return;}
        HashSet<string> current;
        lock(group.Sync)current=new HashSet<string>(group.Peers.Values.Where(p=>p.Seen>0&&p.Room==group.Room).Select(p=>p.Id));
        if(previousMembers!=null&&!group.Deaf&&now-lastPeerCue>=1200){
            bool arrival=current.Except(previousMembers).Any();
            if(arrival||previousMembers.Except(current).Any()){
                Announce(arrival?Cue.Arrive:Cue.Depart);lastPeerCue=now;
            }
        }
        previousMembers=current;
    }
#endif
}
}
