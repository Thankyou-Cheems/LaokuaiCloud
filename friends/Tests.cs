using System;
using System.IO;
using System.Linq;
using System.Threading;
using System.Collections.Generic;
using Concentus.Enums;
using Concentus.Structs;

namespace Laokuai {
static class Tests {
    static void Check(bool pass,string name){if(!pass)throw new Exception(name);}
    public static void Run(){
        Network.Check();
        var report=new List<string>();
        AudioChecks.Run(report);
        if(GameNames.Domain("team-45")!="team-45.lk.home.arpa"||GameNames.Device("team-45")!="team-45"||
            !GameNames.Valid(GameNames.Device(""))||new[]{"--option","test -p 0","-test","test-","www.example","localhost","中文","a",new string('a',25)}.Any(GameNames.Valid))
            throw new Exception("DNS labels");
        var expectedAddress=System.Net.IPAddress.Parse("10.203.217.45");
        Check(GameNames.Options("lk-01",true).Contains("--accept-dns true --tld-dns-zone lk.home.arpa.")&&
            GameNames.Options("lk-01",false).EndsWith("--accept-dns false")&&GameNames.Matches(new[]{expectedAddress},expectedAddress.ToString())&&
            !GameNames.Matches(new[]{expectedAddress,System.Net.IPAddress.Loopback},expectedAddress.ToString())&&!GameNames.Matches(new[]{expectedAddress},"10.203.217.25"),"MagicDNS scope and fallback");
        report.Add("Stable hostname, opt-in zone and ambiguous or stale DNS fallback passed");
        Check(!Network.GameOptions(false).Contains("broadcast")&&Network.GameOptions(true).Contains("--enable-udp-broadcast-relay true")&&Network.GameOptions(false).Contains("--listeners udp://0.0.0.0:0"),"broadcast opt in");
        Check(AudioPort.Meter(-90)==0&&AudioPort.Meter(-30)==50&&AudioPort.Meter(2)==100,"meter");
        var ports=new[]{new AudioPort{Id="a",Input=true,Default=true},new AudioPort{Id="b",Default=true}};
        Check(AudioPort.Resolve(ports,false,"")==ports[1]&&AudioPort.Resolve(ports,true,"b")==null&&AudioPort.Resolve(ports,true,"")==ports[0],"direction and default");
        report.Add("Game settings, meter, default and explicit audio endpoints passed");
        var custom=Bindings.Parse("5,6,86,321,581,116");
        Check(custom.Keys[0]==5&&custom.PushToTalk&&Bindings.Parse(custom.ToString()).Keys.SequenceEqual(custom.Keys),"binding roundtrip");
        Check(!Bindings.Valid(new[]{66,66,0,0,0,0})&&Bindings.Parse("broken").Keys.SequenceEqual(Bindings.Defaults),"binding validation");
        Check(Bindings.Valid(new[]{0,0,0,0,0,0})&&Bindings.Label(321)=="Ctrl + A","key label and clearing");
        var sample=new Quality();
        for(int i=0;i<20;i++){
            sample.Begin(i,i*1000);sample.Ack(99,i*1000+4);
            if(i!=1)sample.Ack(i,i*1000+45);
        }
        Check(sample.Samples==20&&sample.Loss==5&&sample.Latency==45&&sample.Describe(20000).Contains("一般"),"probe samples");
        Check(sample.Describe(23000)=="无回包","stale");
        sample.Begin(20,20000);sample.Ack(20,20009);sample.Begin(21,21000);sample.Ack(21,21045);
        Check(sample.Loss==0&&sample.Samples==20,"loss expiry");
        sample.Clear();Check(sample.Describe(30000)=="测速中","route transition");
        report.Add("Custom keys, invalid settings, RTT, loss, stale replies and window expiry passed");
        Check(Network.Valid(new string('A',16))&&Network.Valid(new string('4',64)),"password boundaries");
        Check(!Network.Valid(new string('A',15))&&!Network.Valid(new string('a',65))&&!Network.Valid("not a valid password"),"password rejection");
        report.Add("Group password boundaries and invalid characters passed");
        var gate=new Gate();
        Check(!gate.Step(false,true,0),"outside");
        Check(gate.Step(true,true,10)&&gate.Step(false,true,100)&&gate.Step(false,false,200)&&gate.Step(false,false,399)&&!gate.Step(false,false,400),"gate");
        report.Add("Squad foreground, hold across focus loss and 200ms release passed");
        var l=new Level();
        var voice=Enumerable.Range(0,960).Select(i=>(short)(800*Math.Sin(2*Math.PI*i/80))).ToArray();
        var zero=new short[960];var loud=voice.Select(x=>(short)(x*34)).ToArray();
        for(int i=0;i<200;i++)l.Apply(voice,true);
        Check(l.Gain>5,"boost");double boost=l.Gain;
        Check(l.Apply(loud,true)<=1.001,"shout");
        for(int i=0;i<100;i++)l.Apply(zero,true);
        Check(l.Gain<=0.01,"silence");report.Add("Steady soft tone "+boost.ToString("F2")+" dB, shout and silence boost released");
        for(int i=0;i<300;i++)l.Apply(loud,true);
        Check(l.Gain< -4&&l.Apply(loud,false)==1&&l.Gain==0,"cut and bypass");
        var opus=new OpusEncoder(48000,1,OpusApplication.OPUS_APPLICATION_VOIP);
        var compressed=new byte[400];var groups=new List<Group>();
        try{
            for(int i=1;i<=12;i++)groups.Add(new Group("127.0.0."+i,"Tester"+i));
            for(int i=0;i<12;i++){
                var g=groups[i];
                lock(g.Sync)for(int j=1;j<=12;j++)if(i+1!=j){string ip="127.0.0."+j;g.Peers[ip]=new Peer(ip){Id=j.ToString()};}
                g.Join(1);
            }
            foreach(var g in groups)g.Pulse();
            Thread.Sleep(300);
            foreach(var g in groups)lock(g.Sync)Check(g.Peers.Values.All(p=>p.Room==1),"12 peers");
            var receiver=groups[0].Peers["127.0.0.2"];
            receiver.RouteAt=Group.Now;receiver.Relay=true;
            Check(groups[0].VoiceBitrate()==16000,"relay rate");
            receiver.Deaf=true;
            Check(groups[0].VoiceBitrate()==24000,"inactive relay");
            receiver.Deaf=false;receiver.Relay=false;
            Check(groups[0].VoiceBitrate()==24000,"direct rate");
            report.Add("Active relay 16 kb/s, inactive relay and direct 24 kb/s passed");
            int n=opus.Encode(voice,0,960,compressed,0,400);
            groups[0].Speak(compressed,n);Thread.Sleep(60);
            Check(groups[1].Peers["127.0.0.1"].Received==0,"muted");
            foreach(var g in groups)g.Muted=false;
            for(int i=0;i<5;i++){
                opus.Bitrate=i<3?16000:24000;
                n=opus.Encode(voice,0,960,compressed,0,400);
                foreach(var g in groups)g.Speak(compressed,n);
                Thread.Sleep(25);
            }
            Thread.Sleep(150);
            int decoded=0, peak=0;
            foreach(var g in groups){
                for(int k=0;k<4;k++){g.Mix(zero);peak=Math.Max(peak,zero.Max(v=>Math.Abs((int)v)));}
                decoded+=g.Peers.Values.Count(p=>p.Decoded>0);
            }
            Check(decoded==132&&peak>0&&peak<=23191,"decoded="+decoded+" peak="+peak);
            groups[0].OutputVolume=0;groups[0].Mix(zero);
            Check(zero.All(x=>x==0),"master volume zero");
            report.Add("12 loopback nodes, "+decoded+" decoded directions, peak "+peak);
            groups[11].Join(2);Thread.Sleep(200);
            var statusPeer=groups[0].Peers["127.0.0.12"];
            groups[11].Deaf=true;groups[11].Pulse();Thread.Sleep(120);
            Check(statusPeer.Deaf&&statusPeer.Voice(1,Group.Now)=="已关闭收听","deaf presence");
            groups[11].Join(1);groups[11].Muted=false;groups[11].Protected=true;groups[11].Pulse();Thread.Sleep(150);
            Check(statusPeer.Voice(1,Group.Now)=="丝瓜模式暂停","protected presence");
            groups[11].Protected=false;groups[11].Talking=true;groups[11].Pulse();Thread.Sleep(150);
            Check(statusPeer.Voice(1,Group.Now).Contains("未收到"),"one-way voice status");
            groups[11].Join(2);Thread.Sleep(100);
            foreach(var g in groups)g.Pulse();
            Thread.Sleep(200);
            foreach(var g in groups)lock(g.Sync)Check(g.Peers.Values.All(p=>p.Link.Latency>=0),"probe echo");
            report.Add("12 node probe echoes, deafen, Squad suppression and missing audio indicators passed");
            var peer=groups[11].Peers["127.0.0.1"];int prior=peer.Received;
            groups[0].Speak(compressed,n);Thread.Sleep(100);
            Check(peer.Received==prior,"room isolation");
            groups[11].Join(1);Thread.Sleep(180);groups[0].Speak(compressed,n);Thread.Sleep(100);
            Check(peer.Received>prior,"room return");report.Add("Muted sender, separate room and rejoin passed");
        }finally{foreach(var g in groups)g.Dispose();}
        File.WriteAllLines("test.txt",report);
    }
}
}
