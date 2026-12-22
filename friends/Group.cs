using System;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Collections.Generic;
using System.Net;
using System.Net.Sockets;
using System.Threading;
using Concentus.Structs;

namespace Laokuai {
sealed class Peer {
    public readonly IPEndPoint Endpoint;
    public string Name,Id,Host;
    public int Room;
    public bool Direct,Relay,Muted,Deaf,Talking,Protected;
    public readonly Quality Link=new Quality();
    public long RouteAt;
    public string RouteName(long now)=>now-RouteAt>5500?"路径未知":Direct?"P2P":Relay?"中继":"路径未知";
    public string Voice(int mine,long now){
        if(now-Seen>2700)return "连接不稳";
        if(Room==0)return "只联机";
        if(Deaf)return "已关闭收听";
        if(Muted)return "已静音";
        if(Protected)return "丝瓜模式暂停";
        if(Room==mine&&now-Decoded<550)return "正在说话";
        if(Talking)return Room==mine?"发话中，未收到声音":"正在发话";
        return "麦克风已开";
    }
    public float Volume=1;
    public long Seen,Decoded;
    public int Received;
    public double Gain=>level.Gain;
    readonly Level level=new Level();
    readonly SortedDictionary<int,byte[]> frames=new SortedDictionary<int,byte[]>();
    readonly short[] pcm=new short[960];
    OpusDecoder decoder;
    int next=-1,gaps;
    long lastPacket;
    public Peer(string ip){Endpoint=new IPEndPoint(IPAddress.Parse(ip),Network.Port);}
    public void Reset(){frames.Clear();next=-1;decoder=null;Decoded=0;lastPacket=0;gaps=0;}
    public void Push(int seq,byte[] packet,long now){
        if(now-lastPacket>450)Reset();
        if(seq<next||frames.ContainsKey(seq))return;
        if(frames.Count>=8){frames.Clear();next=-1;}
        frames[seq]=packet;lastPacket=now;Received++;
    }
    public void Mix(float[] bus,bool normalize,long now){
        if(next<0){
            if(frames.Count<3&&now-lastPacket<65)return;
            if(frames.Count==0)return;
            next=frames.First().Key;
        }
        if(decoder==null)decoder=new OpusDecoder(48000,1);
        bool found=frames.TryGetValue(next,out var compressed);
        if(!found&&++gaps>2){next=-1;return;}
        if(found){frames.Remove(next);gaps=0;}
        next++;
        int count;
        try{count=decoder.Decode(compressed,0,compressed?.Length??0,pcm,0,960,false);}catch{Reset();return;}
        if(found)Decoded=now;
        float gain=level.Apply(pcm,normalize)*Volume;
        for(int i=0;i<count;i++)bus[i]+=pcm[i]*gain;
    }
}
sealed partial class Group:IDisposable {
    static readonly Stopwatch Timer=Stopwatch.StartNew();
    public static long Now=>Timer.ElapsedMilliseconds+10000;
    public readonly Dictionary<string,Peer> Peers=new Dictionary<string,Peer>();
    public readonly object Sync=new object();
#if !WINDOWS_BRIDGE
    readonly UdpClient socket;
    readonly Thread reader;
    readonly byte[] nickname;
    readonly float[] mix=new float[960];
    readonly string myIp;
    volatile bool closed;
    public volatile bool Muted=true,Squad=true,Leveling=true,Deaf,Talking,Protected;
    public volatile Bindings Keys=new Bindings(Bindings.Defaults);
    long nextProbe;
    int probe;
    public volatile int Room;
    public int Failures;
    int sequence;
    float mixGain=1;
    public Group(string ip,string name){
        myIp=ip;
        nickname=Encoding.UTF8.GetBytes(name);
        socket=new UdpClient(AddressFamily.InterNetwork);
        try{
            socket.ExclusiveAddressUse=true;socket.Client.ReceiveTimeout=500;
            socket.Client.Bind(new IPEndPoint(IPAddress.Parse(ip),Network.Port));
            socket.Client.IOControl((IOControlCode)(-1744830452),new byte[]{0},null);
            reader=new Thread(Receive){IsBackground=true};reader.Start();
        }catch{socket.Close();throw;}
    }
    public void Update(Route[] routes){
        lock(Sync){
            var seen=new HashSet<string>();
            foreach(var r in routes){
                if(r.ipv4==myIp||r.Local||!Network.Address(r.ipv4)||!seen.Add(r.ipv4))continue;
                if(!Peers.TryGetValue(r.ipv4,out var peer)||peer.Id!=r.id)
                    Peers[r.ipv4]=peer=new Peer(r.ipv4){Id=r.id};
                peer.Host=GameNames.Valid(r.hostname)?r.hostname:null;
                bool relay=r.cost?.StartsWith("relay",StringComparison.Ordinal)==true;
                if(peer.Direct!=r.Direct||peer.Relay!=relay)peer.Link.Clear();
                peer.Direct=r.Direct;peer.Relay=relay;peer.RouteAt=Now;
            }
            foreach(string ip in Peers.Keys.Where(k=>!seen.Contains(k)).ToArray())Peers.Remove(ip);
        }
    }
    byte[] Packet(byte kind,byte[] data,int count){
        var packet=new byte[count+10];
        packet[0]=76;packet[1]=75;packet[2]=1;packet[3]=kind;packet[4]=(byte)Room;packet[5]=(byte)((Muted?1:0)|(Deaf?2:0)|(Talking&&!Muted?4:0)|(Protected&&!Muted?8:0));
        Buffer.BlockCopy(BitConverter.GetBytes(sequence),0,packet,6,4);
        Buffer.BlockCopy(data,0,packet,10,count);
        return packet;
    }
    void Send(byte[] packet,Peer p){
        try{socket.Send(packet,packet.Length,p.Endpoint);}catch(SocketException){Interlocked.Increment(ref Failures);}
    }
    public void Join(int room){
        lock(Sync){Muted=true;Deaf=Talking=Protected=false;Room=room;foreach(var p in Peers.Values)p.Reset();}
        Pulse();
    }
    public void Pulse(){
        lock(Sync){
            long now=Now;
            bool test=now>=nextProbe;
            if(test){nextProbe=now+850;probe++;}
            var packet=Packet(0,nickname,nickname.Length);
            if(test)Buffer.BlockCopy(BitConverter.GetBytes(probe),0,packet,6,4);
            else packet[5]|=16;
            foreach(var p in Peers.Values){
                if(p.Seen!=0&&Now-p.Seen>4400){p.Seen=0;p.Room=0;p.Reset();p.Link.Clear();}
                if(test)p.Link.Begin(probe,now);
                Send(packet,p);
            }
        }
    }
    public int VoiceBitrate(){
        lock(Sync){
            long now=Now;
            foreach(var peer in Peers.Values)
                if(peer.Room==Room&&!peer.Deaf&&now-peer.Seen<=4400&&peer.RouteName(now)=="中继")return 16000;
            return 24000;
        }
    }
    public void Speak(byte[] audio,int count){
        lock(Sync){
            if(Deaf||Muted||Room==0||closed)return;
            sequence++;
            var packet=Packet(1,audio,count);
            foreach(var p in Peers.Values)
                if(!p.Deaf&&p.Room==Room&&Now-p.Seen<=4400)Send(packet,p);
        }
    }
    void Receive(){
        while(!closed){
            try{
                IPEndPoint from=null;var b=socket.Receive(ref from);
                if(from.Port!=Network.Port||b.Length<=10||b.Length>410||b[0]!=76||b[1]!=75||b[2]!=1||b[4]>3)continue;
                lock(Sync){
                    if(!Peers.TryGetValue(from.Address.ToString(),out var p))continue;
                    if(b[3]==0&&b.Length<=74){
                        var name=Encoding.UTF8.GetString(b,10,b.Length-10);
                        if(name.Any(char.IsControl)||name.Length>16)continue;
                        if(p.Room!=b[4]||p.Name!=name)p.Reset();
                        p.Room=b[4];p.Muted=(b[5]&1)!=0;p.Deaf=(b[5]&2)!=0;
                        p.Talking=(b[5]&4)!=0;p.Protected=(b[5]&8)!=0;p.Name=name;p.Seen=Now;
                        if((b[5]&16)==0){b[3]=2;Send(b,p);}
                    }else if(b[3]==2&&b.Length<=74){
                        p.Link.Ack(BitConverter.ToInt32(b,6),Now);
                    }else if(b[3]==1&&!Deaf&&Room!=0&&Room==b[4]&&p.Room==Room&&Now-p.Seen<=4400){
                        var frame=new byte[b.Length-10];Buffer.BlockCopy(b,10,frame,0,frame.Length);
                        p.Push(BitConverter.ToInt32(b,6),frame,Now);
                    }
                }
            }catch(SocketException ex){if(!closed&&ex.SocketErrorCode!=SocketError.TimedOut){Interlocked.Increment(ref Failures);Thread.Sleep(60);}}
            catch(ObjectDisposedException){return;}
        }
    }
    public volatile float OutputVolume=1;
#endif
    public void Mix(short[] samples){
        Array.Clear(mix,0,mix.Length);
        lock(Sync){
            foreach(var p in Peers.Values)if(Room>0&&p.Room==Room)p.Mix(mix,Leveling,Now);
        }
        float peak=1,volume=OutputVolume;
        foreach(var sample in mix)peak=Math.Max(peak,Math.Abs(sample)*volume);
        float goal=Math.Min(1,23190f/peak);
        mixGain=goal<mixGain?goal:mixGain+(goal-mixGain)*.16f;
        for(int i=0;i<960;i++)samples[i]=(short)(mix[i]*volume*mixGain);
    }
#if !WINDOWS_BRIDGE
    public void Dispose(){
        if(closed)return;
        closed=true;socket.Close();reader.Join(1200);
    }
#endif
}
}
