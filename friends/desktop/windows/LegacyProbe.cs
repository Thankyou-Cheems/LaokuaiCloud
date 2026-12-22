using System;
using System.Linq;
using System.Threading;
using Concentus.Structs;
using Concentus.Enums;
namespace Laokuai {
static class LegacyProbe {
    public static int Main(){
        using(var group=new Group("127.0.0.231","旧版队友")){
            var peer=new Peer("127.0.0.232"){Id="rust"};
            lock(group.Sync)group.Peers["127.0.0.232"]=peer;
            group.Join(1);group.Muted=false;
            var encoder=new OpusEncoder(48000,1,OpusApplication.OPUS_APPLICATION_VOIP);
            var samples=Enumerable.Range(0,960).Select(i=>(short)(4600*Math.Sin(Math.PI*i/80))).ToArray();
            var buf=new byte[400];var mixed=new short[960];
            bool heard=false;
            for(int i=0;i<180;i++){
                if(i%10==0)group.Pulse();
                int count=encoder.Encode(samples,0,960,buf,0,400);
                group.Speak(buf,count);
                Thread.Sleep(20);group.Mix(mixed);
                if(mixed.Any(x=>Math.Abs((int)x)>80))heard=true;
                lock(group.Sync){
                    if(heard&&peer.Received>=6&&peer.Name=="新版队友"&&peer.Link.Latency>=0&&peer.Room==1)return 0;
                }
            }
            return 4;
        }
    }
}
}
