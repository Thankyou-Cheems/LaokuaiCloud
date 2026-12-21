using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Security.Cryptography;
using System.Collections.Generic;
using System.Diagnostics;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Threading;
using System.Windows.Media.Imaging;
using Forms=System.Windows.Forms;

namespace Laokuai {
class Desktop {
    readonly Window view;
    T Get<T>(string name) where T:class =>(T)view.FindName(name);
    Button B(string name)=>Get<Button>(name);
    TextBlock T(string name)=>Get<TextBlock>(name);
    CheckBox C(string name)=>Get<CheckBox>(name);
    readonly DispatcherTimer clock=new DispatcherTimer{Interval=TimeSpan.FromMilliseconds(240)};
    readonly string[] rooms={"只联机","开黑大厅","二号小队","三号小队"};
    readonly Dictionary<string,float> volume=new Dictionary<string,float>();
    readonly Dictionary<string,TextBlock> rows=new Dictionary<string,TextBlock>();
    Bindings keys=Bindings.Parse(Network.Load("bindings"));
    readonly DispatcherTimer hotkeys=new DispatcherTimer{Interval=TimeSpan.FromMilliseconds(25)};
    bool editing,wasMic,wasDeaf;
    void ToggleMic(){
        if(group==null||group.Room==0||group.Deaf)return;
        group.Muted=!group.Muted;group.Pulse();Render();
    }
    void ToggleDeaf(){
        if(group==null||group.Room==0)return;
        group.Muted=true;group.Deaf=!group.Deaf;
        sound?.Dispose();sound=null;
        lock(group.Sync)foreach(var p in group.Peers.Values)p.Reset();
        group.Pulse();Render();
        Notify(group.Deaf?"已关闭收听和麦克风":"已恢复收听，麦克风仍保持静音");
    }
    void CheckKeys(){
        if(editing||group==null||group.Room==0)return;
        bool mic=keys.Pressed(3),deaf=keys.Pressed(4);
        if(deaf&&!wasDeaf)ToggleDeaf();else if(mic&&!wasMic)ToggleMic();
        wasMic=mic;wasDeaf=deaf;
    }
    void UpdateKeys(){
        C("Protect").ToolTip="Squad 前台暂停唠蒯发话   "+(keys.Summary.Length>0?keys.Summary:"未设置");
        B("Mic").ToolTip="切换麦克风   "+Bindings.Label(keys.Keys[3]);
        B("Deaf").ToolTip="切换收听   "+Bindings.Label(keys.Keys[4]);
        if(group!=null)group.Keys=keys;
        wasMic=wasDeaf=true;
    }
    Forms.NotifyIcon tray;
    int rpc;
    string local,identity,nick,notice="";
    long nextPoll,nextPulse,retry,started,mark;
    bool busy,quitting,hub;
    Process helper;
    Group group;
    Sound sound;
    static Brush Color(string s)=>(Brush)new BrushConverter().ConvertFromString(s);
    void Notify(string text,int seconds=5){notice=text;mark=Group.Now+seconds*1000;T("Hint").Text=text;}
    static void Contours(Canvas canvas,int x,int y,int count,int radius,string color){
        var brush=Color(color);
        for(int k=0;k<count;k++){
            var line=new System.Windows.Shapes.Polygon{Stroke=brush,StrokeThickness=k%5==0?1.4:.8,Opacity=.19};
            for(int i=0;i<120;i++){
                double t=i*Math.PI/60;
                double r=(radius+k*8)*(1+.13*Math.Cos(3*t+.06*k)+.08*Math.Sin(5*t)+.02*Math.Sin(9*t+k*.3));
                line.Points.Add(new Point(x+r*(1.52*Math.Cos(t)+.4*Math.Sin(t)),y+.81*r*Math.Sin(t)));
            }
            canvas.Children.Insert(0,line);
        }
    }
    public Desktop(){
        using(var stream=typeof(Desktop).Assembly.GetManifestResourceStream("Main.xaml"))view=(Window)XamlReader.Load(stream);
        Contours(Get<Canvas>("Topo"),-15,18,19,7,"#E0C799");
        Contours(Get<Canvas>("Signal"),135,69,11,15,"#735F41");
        Get<TextBox>("Nick").Text=Network.Load("nick");
        Get<PasswordBox>("Pass").Password=Network.Load("group");
        B("Join").Click+=(s,e)=>Connect();
        B("Leave").Click+=(s,e)=>Room(0);
        B("Disconnect").Click+=(s,e)=>Disconnect(true);
        B("Trace").Click+=(s,e)=>{
            try{Clipboard.SetText("唠蒯 01 / EasyTier 2.7.1 / 直连指标为节点时延和丢包率"+Environment.NewLine+string.Join(Environment.NewLine,trace));Notify("已复制近期诊断，不含昵称、地址或密码。");}
            catch{Notify("剪贴板忙，请稍后再试。");}
        };
        B("Copy").Click+=(s,e)=>{if(local!=null)try{Clipboard.SetText(local);Notify("游戏地址已复制");}catch{Notify("请稍后重试复制");}};
        B("Mic").Click+=(s,e)=>ToggleMic();
        B("Deaf").Click+=(s,e)=>ToggleDeaf();
        B("Keys").Click+=(s,e)=>{
            editing=true;
            try{
                if(group!=null){group.Muted=true;group.Pulse();}
                keys=keys.Edit(view);UpdateKeys();
                if(group?.Room>0)Notify("按键设置已关闭，麦克风保持静音");
            }finally{editing=false;}
        };
        UpdateKeys();hotkeys.Tick+=(s,e)=>CheckKeys();
        for(int i=1;i<=3;i++){int r=i;B("R"+i).Click+=(s,e)=>Room(r);}
        clock.Tick+=(s,e)=>Tick();
        view.StateChanged+=(s,e)=>{if(view.WindowState==WindowState.Minimized&&tray!=null)view.Hide();};
        view.Closed+=(s,e)=>{quitting=true;clock.Stop();hotkeys.Stop();Disconnect(false);tray?.Dispose();};
    }
    public void Run(){
        var app=new Application();
        tray=new Forms.NotifyIcon{Text="唠蒯 · 好友联机",Icon=System.Drawing.SystemIcons.Application,Visible=true};
        var menu=new Forms.ContextMenuStrip();
        menu.Items.Add("打开唠蒯",null,(s,e)=>Show());
        menu.Items.Add("退出并断开联机",null,(s,e)=>view.Close());tray.ContextMenuStrip=menu;
        tray.DoubleClick+=(s,e)=>Show();
        view.Loaded+=(s,e)=>{clock.Start();hotkeys.Start();if(Network.Load("auto")=="yes"&&Network.Valid(Network.Load("group")))Connect();};
        app.Run(view);
    }
    public void Screenshot(string file,bool online){
        if(online){
            Get<StackPanel>("Setup").Visibility=Visibility.Collapsed;Get<StackPanel>("Online").Visibility=Visibility.Visible;
            T("Me").Text="青竹";T("State").Text="游戏网络已连接";T("Detail").Text="界面示例 · 模拟数据";
            B("Copy").Content="10.203.217.21   复制";
            T("Count").Text="3 人";Get<StackPanel>("Empty").Visibility=Visibility.Collapsed;
            AddRow(new Peer("10.203.217.22"){Name="晚风",Direct=true,Room=1}).Text="开黑大厅  ·  正在说话\nP2P  ·  良好  28 ms  丢包 0%";
            AddRow(new Peer("10.203.217.28"){Name="折耳",Room=1}).Text="开黑大厅  ·  已静音\n中继  ·  一般  118 ms  丢包 5%";
            AddRow(new Peer("10.203.217.35"){Name="北斗",Room=2}).Text="二号小队  ·  已关闭收听\nP2P  ·  良好  52 ms  丢包 0%";
            T("Voice").Text="开黑大厅  ·  麦克风已静音";T("Hint").Text="语音直连优先  ·  中继限速";
            B("R1").Content="开黑大厅     3 人";B("R2").Content="二号小队     1 人";B("R3").Content="三号小队     0 人";
            B("R1").Background=Color("#FFCC03");B("Mic").IsEnabled=B("Leave").IsEnabled=B("Deaf").IsEnabled=true;
        }else{Get<TextBox>("Nick").Text="";Get<PasswordBox>("Pass").Password="";}
        if(!online)new Bindings(Bindings.Defaults).Edit(view,true);
        var grid=(Grid)view.Content;
        grid.Measure(new Size(804,590));grid.Arrange(new Rect(0,0,804,590));grid.UpdateLayout();
        var image=new RenderTargetBitmap(804,590,96,96,PixelFormats.Pbgra32);
        var panel=new DrawingVisual();
        using(var ctx=panel.RenderOpen())ctx.DrawRectangle(view.Background,null,new Rect(0,0,804,590));
        image.Render(panel);image.Render(grid);var png=new PngBitmapEncoder();png.Frames.Add(BitmapFrame.Create(image));
        using(var f=File.Create(file))png.Save(f);
    }
    readonly Queue<string> trace=new Queue<string>();
    void Sample(string state,Route[] routes=null){
        if(trace.Count>=72)trace.Dequeue();
        string line=DateTime.Now.ToString("HH:mm:ss")+" "+state;
        if(routes!=null&&group!=null){
            var peers=routes.Where(r=>!r.Local&&Network.Address(r.ipv4)).ToArray();
            int direct=peers.Count(r=>r.Direct),relay=peers.Count(r=>r.cost?.StartsWith("relay")==true);
            lock(group.Sync){
                int online=group.Peers.Values.Count(p=>p.Seen>0);
                int voices=group.Peers.Values.Count(p=>Group.Now-p.Decoded<1600);
                line+=" 直连/中继/未知="+direct+"/"+relay+"/"+(peers.Length-direct-relay)+" 在线="+online+" 房间="+group.Room+
                    " 收音人数="+voices+" 本机="+(group.Muted?"静音":sound==null?"等待":sound.Suppressed?"丝瓜模式":sound.Speaking?"发话":"开麦")+
                    " UDP错误="+group.Failures;
            }
            foreach(var r in peers.Where(p=>p.Direct))
                line+=" ["+r.lat_ms+"ms "+r.loss_rate+"]";
        }
        trace.Enqueue(line);
    }
    void Show(){view.Show();view.WindowState=WindowState.Normal;view.Activate();}
    bool connecting;
    async void Connect(){
        if(helper!=null||connecting)return;
        nick=Get<TextBox>("Nick").Text.Trim();var key=Get<PasswordBox>("Pass").Password.Trim();
        if(nick.Length<1||nick.Any(char.IsControl)){Notify("请输入你的昵称");return;}
        if(!Network.Valid(key)){Notify("请粘贴群主提供的完整群密码");return;}
        connecting=true;B("Join").IsEnabled=false;
        try{
            if(!await Runtime.Ensure(view,info=>Notify(info,120))||quitting){Notify("联机准备已取消");return;}
            Network.Check();
            Network.Save("nick",nick);Network.Save("group",key);Network.Save("auto","no");
            rpc=Network.ChoosePort();helper=Network.Launch(rpc);
            started=Group.Now;nextPoll=0;hub=false;Sample("开始联机");
            Get<StackPanel>("Setup").Visibility=Visibility.Collapsed;Get<StackPanel>("Online").Visibility=Visibility.Visible;
            T("Me").Text=nick;T("State").Text="正在创建游戏网络";T("Detail").Text="等待本机网卡和群节点";
            Notify("正在连接好友群…",3);
        }catch(Exception e){Notify(e is InvalidDataException?e.Message:"未能启动联机，请确认系统授权和完整程序包。",12);Disconnect(false);}
        finally{connecting=false;B("Join").IsEnabled=true;}
    }
    void Drop(){
        sound?.Dispose();sound=null;group?.Dispose();group=null;local=null;identity=null;
        rows.Clear();Get<StackPanel>("List").Children.Clear();
    }
    void Disconnect(bool explicitLeave){
        Drop();
        if(helper!=null){Network.Stop(rpc,helper);helper=null;}
        if(explicitLeave){Network.Save("auto","no");Notify("游戏网络已断开");}
        if(Network.Load("auto")!="yes"){Network.Save("group","");Get<PasswordBox>("Pass").Password="";}
        if(quitting)return;
        Get<StackPanel>("Online").Visibility=Visibility.Collapsed;Get<StackPanel>("Setup").Visibility=Visibility.Visible;
        T("State").Text="未连接";T("Detail").Text="EasyTier  2.7.1";Render();
    }
    void Room(int room){
        if(group==null||room==group.Room)return;
        sound?.Dispose();sound=null;
        group.Join(room);wasMic=wasDeaf=true;retry=0;Notify(room==0?"语音已退出，游戏联机保持不变。":"已加入，麦克风默认静音。",3);Render();
    }
    async void Poll(){
        if(busy||helper==null)return;
        busy=true;var host=helper;int port=rpc;
        try{
            var routes=await Task.Run(()=>Network.Read(port));
            if(host!=helper||host.HasExited)return;
            var own=routes.FirstOrDefault(r=>r.Local&&Network.Address(r.ipv4));
            if(own==null||own.hostname!="LK-"+port||!Network.OnAdapter(own.ipv4)){
                if(group!=null)Drop();
                T("State").Text="等待游戏网卡";Sample("等待网卡");return;
            }
            if(local!=own.ipv4){
                Drop();group=new Group(own.ipv4,nick){Keys=keys};local=own.ipv4;
                B("Copy").Content=local+"   复制";nextPulse=0;
            }
            group.Update(routes);
            hub=routes.Any(r=>!r.Local&&r.hostname=="PublicServer_LK-Hub");
            Sample(hub?"已接入":"节点未连接",routes);
            if(hub&&C("Remember").IsChecked==true&&Network.Load("auto")!="yes")Network.Save("auto","yes");
            T("State").Text=hub?"已接入好友群":"本机网卡已就绪";
            T("Detail").Text=hub?"直连优先  ·  中继限速  ·  2.7.1":"尚未连到群节点，请检查密码和网络";
        }catch{
            if(host==helper){
                Sample("状态读取失败");
                T("Detail").Text=Group.Now-started<10000?"正在读取联机状态…":"联机状态读取失败，未重启游戏网络";
                if(group!=null&&!Network.OnAdapter(local))Drop();
            }
        }finally{busy=false;}
    }
    void Tick(){
        if(helper!=null&&helper.HasExited){Notify("联机进程已退出，请检查网卡权限或程序完整性。",12);Disconnect(false);return;}
        var now=Group.Now;
        if(helper!=null&&now>=nextPoll){nextPoll=now+1800;Poll();}
        if(group!=null){
            group.Leveling=C("Balance").IsChecked==true;group.Squad=C("Protect").IsChecked==true;
            group.Talking=sound?.Speaking==true;
            group.Protected=sound?.Suppressed==true;
            if(now>=nextPulse){nextPulse=now+950;group.Pulse();}
            bool active;
            lock(group.Sync)active=!group.Deaf&&group.Room>0&&group.Peers.Values.Any(p=>p.Room==group.Room&&p.Seen>0);
            if(sound!=null&&(!active||sound.Failed)){
                if(sound.Failed){retry=now+6500;Notify("音频设备中断，稍后重试。游戏网络保持连接。",7);}
                sound.Dispose();sound=null;group.Muted=true;
            }
            if(active&&sound==null&&now>=retry){
                try{sound=new Sound(group);sound.Start();}
                catch{sound?.Dispose();sound=null;retry=now+6500;Notify("无法打开默认播放设备，请检查扬声器设置。",7);}
            }
            if(sound!=null&&!sound.UpdateMicrophone()){
                group.Muted=true;group.Pulse();Notify("麦克风不可用，仍可收听。请检查系统授权和默认输入设备。",9);
            }
        }
        Render();
    }
    TextBlock AddRow(Peer p){
        var line=new Grid{Margin=new Thickness(0,7,6,9)};
        var text=new StackPanel{Margin=new Thickness(0,0,120,0)};
        text.Children.Add(new TextBlock{Text=p.Name,FontSize=15,FontWeight=FontWeights.SemiBold,TextTrimming=TextTrimming.CharacterEllipsis});
        var state=new TextBlock{FontSize=12,LineHeight=18,TextTrimming=TextTrimming.CharacterEllipsis,Foreground=Color("#6A5C43"),Margin=new Thickness(0,3,0,0)};
        text.Children.Add(state);line.Children.Add(text);
        var slider=new Slider{Minimum=0,Maximum=2,Width=104,VerticalAlignment=VerticalAlignment.Center,HorizontalAlignment=HorizontalAlignment.Right,Value=p.Volume,ToolTip="调节这位好友在本机的音量"};
        System.Windows.Automation.AutomationProperties.SetName(slider,p.Name+" 的收听音量");
        slider.ValueChanged+=(s,e)=>{p.Volume=(float)slider.Value;volume[p.Id??p.Name]=p.Volume;slider.ToolTip=(int)(p.Volume*100)+"%";};
        line.Children.Add(slider);Get<StackPanel>("List").Children.Add(line);return state;
    }
    void Render(){
        if(quitting)return;
        int room=group?.Room??0,count=0;
        if(group!=null)lock(group.Sync){
            var people=group.Peers.Values.Where(p=>p.Seen>0).OrderBy(p=>p.Id).ToArray();count=people.Length;
            string ids=string.Join("|",people.Select(p=>p.Id+":"+p.Name+":"+p.Endpoint));
            if(ids!=identity){
                rows.Clear();Get<StackPanel>("List").Children.Clear();
                foreach(var p in people){if(volume.TryGetValue(p.Id,out var v))p.Volume=v;rows[p.Id]=AddRow(p);}
                identity=ids;
            }
            foreach(var p in people){
                long now=Group.Now;
                var state=rows[p.Id];
                var voice=p.Voice(group.Deaf?-1:room,now);
                string detail=p.RouteName(now)+"  ·  "+p.Link.Describe(now);
                state.Text=(p.Room>0?rooms[p.Room]+"  ·  ":"")+voice+(p.Volume<.001?"  ·  本地静音":"")+"\n"+detail;
                state.ToolTip="游戏地址  "+p.Endpoint.Address+"\n"+detail+"\n按最近 20 次语音端口探测统计，至少 5 个样本显示等级。";
                state.Foreground=voice=="正在说话"?Color("#355A30"):voice=="连接不稳"||detail.Contains("较差")||detail.Contains("无回包")?Color("#97281F"):Color("#6A5C43");
            }
            for(int i=1;i<=3;i++){B("R"+i).Content=rooms[i]+"     "+(people.Count(p=>p.Room==i)+(room==i?1:0))+" 人";
                B("R"+i).Background=Color(i==room?"#FFCC03":"#E5DCC3");}
        }
        B("Deaf").IsEnabled=B("Leave").IsEnabled=room>0;
        B("Deaf").Content=group?.Deaf==true?"恢复收听":"关闭收听";
        B("Mic").IsEnabled=room>0&&!group.Deaf;
        B("Mic").Content=group==null||group.Muted?"开启麦克风":"静音";
        B("Copy").IsEnabled=local!=null;if(local==null)B("Copy").Content="等待分配地址";
        for(int i=1;i<=3;i++)B("R"+i).IsEnabled=group!=null;
        T("Count").Text=count+" 人";
        Get<StackPanel>("Empty").Visibility=count==0?Visibility.Visible:Visibility.Collapsed;
        T("Wait").Text=group==null?"连接后，这里会显示在线好友":"暂未收到好友的在线信号";
        T("Voice").Text=room==0?"尚未加入语音房":rooms[room]+"  ·  "+(group.Deaf?"已关闭收听和麦克风":sound==null?"等待同房成员或设备":group.Muted?"麦克风已静音":sound.Suppressed?"游戏通话中，唠蒯已暂停发话":sound.Speaking?"正在发话":keys.PushToTalk?"按住 "+Bindings.Label(keys.Keys[5])+" 说话":"麦克风已开启");
        if(Group.Now>=mark)T("Hint").Text=group!=null&&!hub&&(Group.Now-started)>18000?"群节点未响应，请核对密码和网络。已有直连仍可继续使用。":room==0?"退出语音房不会断开游戏网络。":"换房时会自动静音，个人音量只影响你的收听。";
    }
    [STAThread] public static int Main(string[] args){
        try{
            if(args.Length==1&&args[0]=="--test-routes"){
                Network.Check();var routes=Network.Read(29132);
                return routes.Any(r=>r.Local&&r.hostname=="LK-Probe-1"&&Network.Address(r.ipv4))&&
                    routes.Any(r=>!r.Local&&!r.Direct&&r.hostname=="LK-Probe-2"&&Network.Address(r.ipv4)&&!string.IsNullOrEmpty(r.id))?0:2;
            }
            if(args.Length==2&&args[0]=="--prepare"){Runtime.Install(args[1]);return 0;}
            if(args.Length==3&&args[0]=="--lan")return Network.RunHelper(int.Parse(args[1]),int.Parse(args[2]));
            if(args.Length==1&&args[0]=="--test"){Tests.Run();return 0;}
            if(args.Length==1&&args[0]=="--preview"){new Desktop().Screenshot("start.png",false);new Desktop().Screenshot("room.png",true);return 0;}
            using(var mutex=new Mutex(true,@"Local\LaokuaiFriendsUI",out var first)){
                if(first)new Desktop().Run();else MessageBox.Show("唠蒯已在运行，请双击托盘图标。");
            }
            return 0;
        }catch(Exception e){
            if(args.Length==0)MessageBox.Show("启动失败，请检查程序包和系统环境。"+e.GetType().Name);
            else if(args[0]=="--test"||args[0]=="--preview")File.WriteAllText("failure.txt",e.ToString());
            return 1;
        }
    }
}
}
