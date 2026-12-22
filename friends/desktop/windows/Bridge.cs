using System;
using System.Diagnostics;
using System.Collections.Generic;
using System.Collections.Concurrent;
using System.Text;
using System.Web.Script.Serialization;
using System.IO;
using System.Linq;
using System.Threading;

namespace Laokuai {
sealed class Profile {
    public string nick="",device="",input="",output="";
    public bool magic,remember=true,broadcast,tray=true,balance=true,protect=true,noise=true,echo=true,chimes=true;
    public int threshold=47,master=100;
    public int[] bindings=Bindings.Defaults;
    internal static Profile Load(){
        bool On(string k)=>Network.Load(k)!="off";
        int Num(string k,int fallback,int min,int max)=>int.TryParse(Network.Load(k),out int v)&&v>=min&&v<=max?v:fallback;
        return new Profile {
            nick=Network.Load("nick"),device=GameNames.Device(Network.Load("device")),
            magic=Network.Load("magic")=="yes",tray=On("tray"),balance=On("Balance"),protect=On("Protect"),
            noise=On("Noise"),echo=On("Echo"),chimes=On("Chimes"),
            input=Network.Load("mic-id"),output=Network.Load("speaker-id"),
            bindings=Bindings.Parse(Network.Load("bindings")).Keys,
            threshold=Num("threshold",47,25,65),master=Num("master",100,0,150)
        };
    }
    internal void Save(){
        void Set(string k,string v){if(Network.Load(k)!=v)Network.Save(k,v);}
        void Flag(string k,bool v)=>Set(k,v?"on":"off");
        Set("device",device);Set("magic",magic?"yes":"no");
        Set("mic-id",input);Set("speaker-id",output);
        Set("threshold",threshold.ToString());Set("master",master.ToString());
        Set("bindings",string.Join(",",bindings));
        Flag("Balance",balance);Flag("Protect",protect);Flag("Echo",echo);Flag("Noise",noise);Flag("Chimes",chimes);Flag("tray",tray);
    }
}
sealed class Member {
    public string ip,id;
    public float volume;
}
sealed class Request {
    public string op,password,host,ip,data;
    public int room,epoch,seq,rate,cue;
    public bool muted,deaf;
    public Profile cfg;
    public Member[] members;
}
static class Bridge {
    static readonly BlockingCollection<object> outgoing=new BlockingCollection<object>(128);
    static readonly BlockingCollection<Request> incoming=new BlockingCollection<Request>(256);
    static volatile bool done;
    public static void Emit(object value){outgoing.TryAdd(value);}
    public static void Message(string text)=>Emit(new{kind="notice",text});
    static void Read(){
        try{
            using(var reader=new StreamReader(Console.OpenStandardInput(),new UTF8Encoding(false))){
                var parser=new JavaScriptSerializer();string line;
                while((line=reader.ReadLine())!=null){
                    if(line.Length>131072)break;
                    var r=parser.Deserialize<Request>(line);
                    if(r==null||r.op=="quit")break;
                    incoming.Add(r);
                }
            }
        }catch{}finally{done=true;}
    }
    static void Write(){
        try{
            using(var writer=new StreamWriter(Console.OpenStandardOutput(),new UTF8Encoding(false)){AutoFlush=true}){
                var json=new JavaScriptSerializer();
                foreach(var v in outgoing.GetConsumingEnumerable())writer.WriteLine(json.Serialize(v));
            }
        }catch{done=true;}
    }
    [STAThread] public static int Main(string[] args){
        try{
            if(args.Length==6&&args[0]=="--lan"&&(args[3]=="standard"||args[3]=="broadcast")&&(args[5]=="ip"||args[5]=="dns"))
                return Network.RunHelper(int.Parse(args[1]),int.Parse(args[2]),args[3]=="broadcast",args[4],args[5]=="dns");
            if(args.Length==2&&args[0]=="--prepare"){Runtime.Install(args[1]);return 0;}
            if(args.Length==1&&args[0]=="--wire-check")return CheckDecoder();
            if(args.Length==1&&args[0]=="--audio-check"){
                var report=new List<string>(); AudioChecks.Run(report);
                File.WriteAllLines("audio-check.txt",report);return 0;
            }
            if(args.Length!=1||(args[0]!="--network"&&args[0]!="--audio"&&args[0]!="--offline-check"))return 2;
            new Thread(Read){IsBackground=true}.Start();
            var output=new Thread(Write){IsBackground=true};output.Start();
            if(args[0]=="--offline-check"){
                Emit(new{kind="profile",cfg=new Profile{nick="离线自检",device="lk-test"},saved=false,auto=false});
                while(!done)if(incoming.TryTake(out var req,100)&&req.op=="save"&&req.cfg.master==83)Message("offline-ok");
            }else if(args[0]=="--network"){
                using(var mutex=new Mutex(true,@"Local\LaokuaiFriendsUI",out var first)){
                    if(!first)Emit(new{kind="busy"});
                    else using(var lan=new Lan()){
                        lan.Init();
                        while(!done)if(incoming.TryTake(out var req,100))lan.Command(req);
                    }
                }
            }else using(var audio=new AudioWorker()){
                Emit(new{kind="ready"});
                while(!done){
                    if(incoming.TryTake(out var request,10))audio.Handle(request);
                    audio.Tick();
                }
            }
            outgoing.CompleteAdding();output.Join(500);return 0;
        }catch{return 3;}
    }
    static int CheckDecoder(){
        var peer=new Peer("127.0.0.231");
        string line;int seq=0;var bus=new float[960];int heard=0;
        using(var reader=new StreamReader(Console.OpenStandardInput(),Encoding.ASCII)){
            while((line=reader.ReadLine())!=null){
                if(line.Length>600)return 3;
                peer.Push(++seq,Convert.FromBase64String(line),Group.Now);
                Array.Clear(bus,0,bus.Length);peer.Mix(bus,true,Group.Now);
                if(bus.Any(v=>Math.Abs(v)>80))heard++;
            }
        }
        return heard>=2?0:4;
    }
}
sealed class Lan:IDisposable {
    Process helper;
    int rpc;
    bool remember,connected,temporary;
    string name;
    bool Saved=>Network.Valid(Network.Load("group"));
    public void Init(){
        Bridge.Emit(new{kind="profile",cfg=Profile.Load(),saved=Saved,auto=Network.Load("auto")=="yes"&&Saved});
    }
    void Start(Request r){
        if(helper!=null)return;
        var cfg=r.cfg;
        remember=cfg.remember;
        var password=string.IsNullOrEmpty(r.password)?Network.Load("group"):r.password;
        if(!Network.Valid(password)||!GameNames.Valid(cfg.device)||cfg.nick.Length<1||cfg.nick.Length>16||cfg.nick.Any(char.IsControl)){
            Failed("请检查昵称、设备名和群密码。");return;
        }
        if(!Runtime.Ensure(null,Bridge.Message).GetAwaiter().GetResult()){Failed("已取消联机准备。");return;}
        Network.Check();
        cfg.Save();Network.Save("nick",cfg.nick);Network.Save("auto","no");Network.Save("group",password);
        temporary=!remember;
        name=cfg.device;connected=false;
        rpc=Network.ChoosePort();helper=Network.Launch(rpc,cfg.broadcast,name,cfg.magic);
        Bridge.Emit(new{kind="launched"});
    }
    void Poll(){
        if(helper==null)return;
        if(helper.HasExited){Dispose();Failed("联机进程已退出，请检查权限或文件。");return;}
        var routes=Network.Read(rpc);
        var local=routes.FirstOrDefault(r=>r.Local&&r.hostname==name&&Network.Address(r.ipv4));
        bool hub=routes.Any(r=>!r.Local&&r.hostname=="PublicServer_LK-Hub");
        string ip=local!=null&&Network.OnAdapter(local.ipv4)?local.ipv4:"";
        if(ip!=""&&hub&&!connected){
            if(remember)Network.Save("auto","yes");else ClearTemporary();
            connected=true;
        }
        var peers=routes.Where(r=>!r.Local&&Network.Address(r.ipv4)&&!string.IsNullOrEmpty(r.id))
            .Select(r=>new{ip=r.ipv4,id=r.id,host=GameNames.Valid(r.hostname)?r.hostname:"",route=r.Direct?1:r.cost?.StartsWith("relay")==true?2:0}).ToArray();
        Bridge.Emit(new{kind="routes",ip,hub,peers});
    }
    void Failed(string text)=>Bridge.Emit(new{kind="stopped",text,saved=Saved});
    public void Command(Request r){
        try{
            switch(r.op){
                case "start":Start(r);break;
                case "poll":Poll();break;
                case "save":r.cfg.Save();break;
                case "verify":Verify(r);break;
                case "copy":
                    System.Windows.Clipboard.SetText(r.data);
                    Bridge.Message(r.host=="fallback"?"域名不可用，已复制虚拟 IP。":"已复制到剪贴板。");break;
                case "stop":
                    Dispose();Network.Save("auto","no");Network.Save("group","");Failed("已断开并清除本机群密码。");break;
                case "pause":
                    Dispose();Network.Save("auto","no");Failed("已断开，可修改网络设置。");break;
            }
        }catch{
            if(r.op=="start"){Dispose();Failed("启动失败，请检查 EasyTier 文件和 Windows 授权。");}
            else if(r.op=="pause"||r.op=="stop")Failed("退出不完整，请检查游戏网络和本机保存的密码。");
            else if(r.op=="poll")Bridge.Emit(new{kind="pollError"});
            else Bridge.Message("本机操作未完成，请重试。");
        }
    }
    async void Verify(Request r){
        bool ok=await GameNames.Verify(r.host,r.ip);
        Bridge.Emit(new{kind="verified",r.ip,r.host,ok});
    }
    void ClearTemporary(){
        if(temporary){Network.Save("group","");temporary=false;}
    }
    public void Dispose(){
        try{if(helper!=null)Network.Stop(rpc,helper);}
        finally{helper=null;ClearTemporary();}
    }
}
}
