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
partial class Desktop {
    readonly Window view;
    T Get<T>(string name) where T:class =>(T)view.FindName(name);
    Button B(string name)=>Get<Button>(name);
    TextBlock T(string name)=>Get<TextBlock>(name);
    CheckBox C(string name)=>Get<CheckBox>(name);
    readonly DispatcherTimer clock=new DispatcherTimer{Interval=TimeSpan.FromMilliseconds(240)};
    readonly string[] rooms={"只联机","开黑大厅","二号小队","三号小队"};
    readonly Dictionary<string,float> volume=new Dictionary<string,float>();
    readonly Dictionary<string,FriendLine> rows=new Dictionary<string,FriendLine>();
    Bindings keys=Bindings.Parse(Network.Load("bindings"));
    readonly DispatcherTimer hotkeys=new DispatcherTimer{Interval=TimeSpan.FromMilliseconds(25)};
    bool editing,wasMic,wasDeaf;
    void ToggleMic(){
        if(checkUntil!=0&&group?.Muted!=false){Notify("请先结束设备测试。");return;}
        if(group==null||group.Room==0||group.Deaf)return;
        if(group.Muted&&ports!=null&&(microphone==null||speaker==null)){Notify("请点下方箭头选择可用的麦克风和收听设备。");return;}
        group.Muted=!group.Muted;group.Pulse();Render();
        Announce(group.Muted?Cue.Mute:Cue.Unmute);
    }
    void ToggleDeaf(){
        if(group==null||group.Room==0)return;
        if(checkUntil!=0){StopCheck();DrawPanel();}
        group.Muted=true;group.Deaf=!group.Deaf;
        sound?.Dispose();sound=null;
        lock(group.Sync)foreach(var p in group.Peers.Values)p.Reset();
        group.Pulse();Render();
        Announce(group.Deaf?Cue.Deafen:Cue.Listen);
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
        Contours(Get<Canvas>("Topo"),225,18,19,7,"#E0C799");
        Contours(Get<Canvas>("Signal"),212,96,19,15,"#735F41");
        Get<TextBox>("Nick").Text=Network.Load("nick");
        Get<PasswordBox>("Pass").Password=Network.Load("group");
        B("Join").Click+=(s,e)=>Connect();
        B("Leave").Click+=(s,e)=>Room(0);
        B("Disconnect").Click+=(s,e)=>Disconnect(true);
        B("Trace").Click+=(s,e)=>{
            try{Clipboard.SetText("唠蒯 07 / EasyTier 2.7.1 / 直连指标为节点时延和丢包率"+Environment.NewLine+string.Join(Environment.NewLine,trace));Notify("已复制近期诊断，不含昵称、地址或密码。");}
            catch{Notify("剪贴板忙，请稍后再试。");}
        };
        B("Copy").Click+=(s,e)=>CopyAddress(local);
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
        var scroll=Get<ScrollViewer>("Roster");
        scroll.LayoutUpdated+=(s,e)=>{
            if(quitting||scroll.ActualWidth<=0)return;
            double gutter=scroll.ComputedVerticalScrollBarVisibility==Visibility.Visible?SystemParameters.VerticalScrollBarWidth:0;
            var header=Get<Grid>("Columns");
            if(header.Margin.Right!=3+gutter)header.Margin=new Thickness(4,8,3+gutter,0);
        };
        scroll.SizeChanged+=(s,e)=>RowSize();
        B("AllTab").Click+=(s,e)=>SelectRoster(false);
        B("RoomTab").Click+=(s,e)=>SelectRoster(true);
        StaticControls();InitQuickPanel();UpdateKeys();Render();hotkeys.Tick+=(s,e)=>CheckKeys();
        for(int i=1;i<=3;i++){int r=i;B("R"+i).Click+=(s,e)=>Room(r);}
        clock.Tick+=(s,e)=>Tick();
        WindowBehavior();
    }
    void CopyAddress(string value){
        if(string.IsNullOrEmpty(value))return;
        try{Clipboard.SetText(value);Notify("游戏地址已复制");}
        catch{Notify("剪贴板忙，请稍后再试。");}
    }
    public void Screenshot(string file,bool online,bool crowded=false,bool roomTab=false,bool small=false,string panelName=""){
        Master.Value=100;Sensitivity.Value=47;
        C("Noise").IsChecked=C("Echo").IsChecked=C("Chimes").IsChecked=C("Balance").IsChecked=C("Protect").IsChecked=true;
        if(online){
            Get<StackPanel>("Setup").Visibility=Visibility.Collapsed;Get<StackPanel>("Online").Visibility=Visibility.Visible;
            T("Me").Text="青竹";T("State").Text="游戏网络已连接";T("Detail").Text="模拟数据";
            CaptionButton(B("Copy"),"copy","10.203.217.21",pale);
            long now=Group.Now;
            var names=crowded?new[]{"今晚也想要一局不掉线的游戏小队","折耳","北斗","柑橘","青石","云海","竹影","霜叶","小白","阿青","山川","晚风"}:new[]{"晚风","折耳","北斗","柑橘","青石"};
            var people=new List<Peer>();
            for(int i=0;i<names.Length;i++){
                var p=new Peer("10.203.217."+(22+i)){Name=names[i],Id="preview"+i,Room=crowded&&roomTab?(i<11?1:2):i<3?1:i<6?2:i<9?3:0,Muted=i==1,Deaf=i==3,Protected=i==4,Direct=i!=1,Relay=i==1,RouteAt=now,Seen=now,Decoded=i==0?now:0,Volume=new[]{1f,.75f,1.1f,0f,.9f}[i%5]};
                int delay=new[]{28,113,39,51,186}[i%5];
                for(int j=0;j<20;j++){
                    long t=now-20000+j*1000;
                    p.Link.Begin(j,t);if(i!=1||j!=7)p.Link.Ack(j,t+delay);
                }
                if(roomTab&&(i==0||i==2)){
                    var encoder=new Concentus.Structs.OpusEncoder(48000,1,Concentus.Enums.OpusApplication.OPUS_APPLICATION_VOIP);
                    var raw=Enumerable.Range(0,960).Select(j=>(short)((i==0?800:13000)*Math.Sin(j*Math.PI/80))).ToArray();
                    var buf=new byte[400];var bus=new float[960];
                    for(int j=0;j<94;j++){
                        int size=encoder.Encode(raw,0,960,buf,0,400);
                        p.Push(j,buf.Take(size).ToArray(),now);p.Mix(bus,true,now);
                    }
                }
                people.Add(p);
            }
            showRoom=roomTab;
            T("Detail").Text="模拟数据    "+LinkSummary(people,1,now);
            T("Voice").Text="开黑大厅  ·  麦克风已静音";T("Hint").Text="换房时会自动静音，个人音量只影响你的收听。";
            Roster(people.ToArray(),1,"青竹","mute","已静音",false,now);
            if(roomTab&&rows.Values.Any(r=>r.Volume==null)||!roomTab&&rows.Values.Any(r=>r.Volume!=null))throw new Exception("Roster controls mixed");
            if(roomTab&&people.Any(p=>p.Room!=1&&rows.ContainsKey(p.Id)))throw new Exception("Other channel member visible");
            ConfigureBar(1,true,false,false,false,true);
            B("R1").IsEnabled=B("R2").IsEnabled=B("R3").IsEnabled=B("Copy").IsEnabled=true;
            B("Mic").IsEnabled=B("Leave").IsEnabled=B("Deaf").IsEnabled=true;
        }else{Get<TextBox>("Nick").Text="";Get<PasswordBox>("Pass").Password="";}
        if(!online&&!small)new Bindings(Bindings.Defaults).Edit(view,true);
        if(panelName!=""){
            inputId="";outputId="usb";
            ApplyPorts(new[]{
                new AudioPort{Id="usb",Name="耳机  ·  USB Headset"},
                new AudioPort{Id="main",Name="扬声器  ·  Realtek Audio",Default=true,Number=1},
                new AudioPort{Id="mic",Name="麦克风  ·  USB Headset",Input=true,Default=true},
                new AudioPort{Id="mic2",Name="麦克风阵列  ·  Realtek Audio",Input=true,Number=1}
            });
            device="qingzhu";magic=true;
            pane=panelName;DrawPanel();
        }
        var grid=(Grid)view.Content;
        int width=small?894:972,height=small?612:668;
        grid.Measure(new Size(width,height));grid.Arrange(new Rect(0,0,width,height));grid.UpdateLayout();
        RowSize();grid.UpdateLayout();
        var side=online?(FrameworkElement)B("R3"):Get<StackPanel>("Setup");
        if(side.TranslatePoint(new Point(0,side.ActualHeight),grid).Y>B("Lan").TranslatePoint(new Point(),grid).Y)
            throw new Exception("Sidebar overlap "+file);
        var panelRows=Get<StackPanel>("List");
        var viewport=Get<ScrollViewer>("Roster");
        if(crowded&&(panelRows.Children.Count!=12||panelRows.ActualHeight>viewport.ActualHeight+.1||viewport.ScrollableHeight>.1))
            throw new Exception("12-row fit "+panelRows.Children.Count+"/"+panelRows.ActualHeight+"/"+viewport.ActualHeight);
        var image=new RenderTargetBitmap(width,height,96,96,PixelFormats.Pbgra32);
        var panel=new DrawingVisual();
        using(var ctx=panel.RenderOpen())ctx.DrawRectangle(view.Background,null,new Rect(0,0,width,height));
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
            Network.Save("device",device);Network.Save("nick",nick);Network.Save("group",key);Network.Save("auto","no");
            rpc=Network.ChoosePort();helper=Network.Launch(rpc,discovery,device,magic);
            started=Group.Now;nextPoll=0;hub=false;Sample(discovery?"开始联机，已请求转发本机广播":"开始联机，标准模式");
            Get<StackPanel>("Setup").Visibility=Visibility.Collapsed;Get<StackPanel>("Online").Visibility=Visibility.Visible;
            T("Me").Text=nick;T("State").Text="正在创建游戏网络";T("Detail").Text="等待本机网卡和群节点";
            Notify("正在连接好友群…",3);
        }catch(Exception e){Notify(e is InvalidDataException?e.Message:"未能启动联机，请确认系统授权和完整程序包。",12);Disconnect(false);}
        finally{connecting=false;B("Join").IsEnabled=true;}
    }
    void Drop(){
        StopCue();previousMembers=null;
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
        if(group==null)return;
        if(room==group.Room){SelectRoster(room>0);return;}
        showRoom=room>0;Get<ScrollViewer>("Roster").ScrollToTop();
        sound?.Dispose();sound=null;
        group.Join(room);previousMembers=null;lastPeerCue=Group.Now;Announce(room==0?Cue.Leave:Cue.Join);
        wasMic=wasDeaf=true;retry=0;Notify(room==0?"语音已退出，游戏联机保持不变。":"已加入，麦克风默认静音。",3);Render();
    }
    async void Poll(){
        if(busy||helper==null)return;
        busy=true;var host=helper;int port=rpc;
        try{
            var routes=await Task.Run(()=>Network.Read(port));
            if(host!=helper||host.HasExited)return;
            var own=routes.FirstOrDefault(r=>r.Local&&Network.Address(r.ipv4));
            if(own==null||own.hostname!=device||!Network.OnAdapter(own.ipv4)){
                if(group!=null)Drop();
                T("State").Text="等待游戏网卡";Sample("等待网卡");return;
            }
            if(local!=own.ipv4){
                Drop();group=new Group(own.ipv4,nick){Keys=keys,OutputVolume=(float)(Master.Value/100)};local=own.ipv4;
                CaptionButton(B("Copy"),"copy",local,pale);nextPulse=0;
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
                hub=false;T("Detail").Text=Group.Now-started<10000?"正在读取联机状态…":"联机状态读取失败，未重启游戏网络";
                if(group!=null&&!Network.OnAdapter(local))Drop();
            }
        }finally{busy=false;}
    }
    void Tick(){
        TickCheck();
        if(Group.Now>=scanAt&&(pane=="Input"||pane=="Output"||group!=null&&group.Room>0&&!group.Deaf))ScanDevices();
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
            if(active&&sound==null&&speaker!=null&&now>=retry){
                try{sound=new Sound(group,speaker,microphone,options){Trial=trial?.Filter};sound.Start();}
                catch{sound?.Dispose();sound=null;group.Muted=true;retry=now+6500;Notify("无法打开收听设备，请点耳机旁的箭头切换。",7);}
            }
            if(sound!=null&&!sound.UpdateMicrophone()){
                group.Muted=true;group.Pulse();Notify("麦克风不可用，仍可收听。请检查系统授权或切换输入设备。",9);
            }
        }
        NoticeMembers(now);Render();
    }
    bool showRoom;
    FriendLine selfRow;
    void SelectRoster(bool roomOnly){
        showRoom=roomOnly&&group!=null&&group.Room>0;
        Get<ScrollViewer>("Roster").ScrollToTop();
        Render();
    }
    void Roster(Peer[] people,int room,string me,string myIcon,string myStatus,bool deaf,long now){
        if(room==0)showRoom=false;
        int roomCount=room==0?0:1+people.Count(p=>p.Room==room);
        Tab(B("AllTab"),"在线好友",people.Length,!showRoom);
        B("RoomTab").Visibility=room==0?Visibility.Collapsed:Visibility.Visible;
        if(room>0)Tab(B("RoomTab"),rooms[room],roomCount,showRoom);
        T("Who").Text=showRoom?"房间成员":"好友";
        T("LastCol").Text=showRoom?"本地音量":"所在频道";
        Peer[] visible=showRoom?people.Where(p=>p.Room==room).ToArray():people;
        string ids=(showRoom?"room"+room:"all")+string.Join("|",visible.Select(p=>p.Id+":"+p.Name+":"+p.Endpoint));
        if(ids!=identity){
            rows.Clear();Get<StackPanel>("List").Children.Clear();
            selfRow=showRoom?AddSelf(me):null;
            foreach(var p in visible){
                if(volume.TryGetValue(p.Id,out var v))p.Volume=v;
                rows[p.Id]=AddRow(p,showRoom);
            }
            identity=ids;RowSize();
        }
        if(selfRow!=null){
            SetIcon(selfRow.Status,myIcon,myIcon=="talk"?green:muted,myStatus,18);
            selfRow.Channel.Text=myStatus;
            selfRow.Border.Background=Color(myIcon=="talk"?"#E6EEDB":"#EFEEE1");
        }
        foreach(var p in visible)Paint(rows[p.Id],p,deaf?-1:room,now);
        BalanceDisplay(people,room,deaf,now);
        bool empty=people.Length==0&&!showRoom;
        Get<Grid>("Columns").Visibility=empty?Visibility.Collapsed:Visibility.Visible;
        Get<StackPanel>("Empty").Visibility=empty?Visibility.Visible:Visibility.Collapsed;
        for(int i=1;i<=3;i++)Channel(i,people.Count(p=>p.Room==i)+(room==i?1:0),i==room);
    }
    string LinkSummary(IEnumerable<Peer> people,int room,long now){
        int direct=0,relay=0,unknown=0;
        foreach(var p in people){
            if(showRoom&&p.Room!=room)continue;
            switch(p.RouteName(now)){
                case "P2P":direct++;break;
                case "中继":relay++;break;
                default:unknown++;break;
            }
        }
        if(direct+relay+unknown==0)return showRoom?"等待好友加入频道":"直连优先  ·  中继限速  ·  2.7.1";
        return (showRoom?"同房":"全群")+"    "+direct+" 直连     "+relay+" 中继"+(unknown>0?"     "+unknown+" 未知":"");
    }
    void Render(){
        if(quitting)return;
        RefreshTray();
        int room=group?.Room??0;
        if(group!=null)lock(group.Sync){
            var people=group.Peers.Values.Where(p=>p.Seen>0).OrderBy(p=>p.Id).ToArray();
            long reading=Group.Now;
            string myIcon=group.Deaf?"deaf":group.Muted?"mute":group.Protected?"pause":group.Talking?"talk":"mic";
            string status=group.Deaf?"已关闭收听":group.Muted?"已静音":group.Protected?"丝瓜模式暂停":group.Talking?"正在说话":"麦克风已开";
            Roster(people,room,nick,myIcon,status,group.Deaf,reading);
            if(hub)T("Detail").Text=LinkSummary(people,room,reading);
        }
        if(group==null)Roster(Array.Empty<Peer>(),0,"","","",false,Group.Now);
        B("Deaf").IsEnabled=B("Leave").IsEnabled=room>0;
        B("Mic").IsEnabled=room>0&&!group.Deaf;
        B("Copy").IsEnabled=local!=null;if(local==null)CaptionButton(B("Copy"),"copy","等待分配地址",pale);
        for(int i=1;i<=3;i++)B("R"+i).IsEnabled=group!=null;
        T("Wait").Text=group==null?"连接后，这里会显示在线好友":"暂未收到好友的在线信号";
        T("Voice").Text=room==0?"尚未加入语音房":rooms[room]+"  ·  "+(group.Deaf?"已关闭收听和麦克风":sound==null?"等待同房成员或设备":group.Muted?"麦克风已静音":sound.Suppressed?"游戏通话中，唠蒯已暂停发话":sound.Speaking?"正在发话":keys.PushToTalk?"按住 "+Bindings.Label(keys.Keys[5])+" 说话":"麦克风已开启");
        if(room>0&&!group.Deaf&&ports!=null&&speaker==null)T("Voice").Text="收听设备不可用，请点耳机旁的箭头";
        bool meter=sound!=null&&!group.Muted&&!group.Deaf;
        Get<Border>("InputRail").Visibility=meter?Visibility.Visible:Visibility.Collapsed;
        Get<Border>("Meter").Width=meter?sound.Meter*.56:0;
        ConfigureBar(room,group?.Muted!=false,group?.Deaf==true,sound?.Speaking==true,sound?.Suppressed==true,group!=null&&hub);
        if(Group.Now>=mark)T("Hint").Text=group!=null&&!hub&&(Group.Now-started)>18000?"群节点未响应，请核对密码和网络。已有直连仍可继续使用。":room==0?"退出语音房不会断开游戏网络。":"换房时会自动静音，个人音量只影响你的收听。";
    }
    void ExerciseTabs(){
        nick="本机";C("Chimes").IsChecked=false;
        using(group=new Group("127.0.0.40",nick)){
            lock(group.Sync){
                for(int i=1;i<=12;i++){
                    string address="127.0.0."+i;
                    group.Peers[address]=new Peer(address){Id=i.ToString(),Name="队友"+i,Room=i<=4?1:2,Seen=Group.Now};
                }
            }
            Action<string> click=key=>B(key).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Render();
            click("R1");
            if(!showRoom||rows.Count!=4||selfRow==null||!group.Muted)throw new Exception("Room roster");
            var row=rows["1"];
            row.Volume.Value=.65;
            DrawGain(row,.65f,6.02);
            if(row.Gain.Text!="130%"||Math.Abs(row.Live.Width-72.8)>.1||Math.Abs(row.Volume.Value-.65)>.001)throw new Exception("Live gain changed manual volume");
            DrawGain(row,.65f,-6.02);
            if(row.Gain.Text!="33%"||row.Live.Width>=20)throw new Exception("Gain cut");
            DrawGain(row,0,12);
            if(row.Live.Width!=0||row.Gain.Text!="0%")throw new Exception("Muted gain");
            Sensitivity.Value=38;
            if(options.Threshold!=-38)throw new Exception("Sensitivity mapping");
            click("Mic");
            click("AllTab");
            if(showRoom||rows.Count!=12||selfRow!=null||group.Muted||group.Room!=1)throw new Exception("Online tab affected voice");
            click("RoomTab");
            if(group.Muted||Math.Abs(rows["1"].Volume.Value-.65)>.001)throw new Exception("Volume or microphone reset");
            click("AllTab");click("R1");
            if(!showRoom||group.Muted)throw new Exception("Reopening current channel");
            inputId="mic";outputId="";
            var first=new AudioPort{Input=true,Name="USB",Id="mic",Number=1};
            var next=new AudioPort{Input=true,Name="USB",Id="mic",Number=2};
            var playback=new AudioPort{Name="Speaker",Id="out",Default=true};
            ApplyPorts(new[]{first,playback});ApplyPorts(new[]{next,playback});
            Master.Value=73;
            if(microphone!=next||speaker!=playback||group.Muted||group.Room!=1||Math.Abs(group.OutputVolume-.73)>.001)throw new Exception("Device remap");
            ApplyPorts(new[]{playback,new AudioPort{Name="USB",Input=true,Id="other",Default=true}});
            if(!group.Muted||microphone!=null||speaker!=playback||group.Room!=1)throw new Exception("Disconnected microphone");
            ApplyPorts(new[]{next,playback});
            if(!group.Muted||microphone!=next)throw new Exception("Microphone reopened");
            click("Mic");ApplyPorts(new[]{next});
            if(!group.Muted||speaker!=null||group.Room!=1)throw new Exception("Disconnected output");
            click("Lan");if(pane!="Lan")throw new Exception("Missing LAN options");
            var dnsItem=(Button)Get<StackPanel>("Choices").Children[2];
            dnsItem.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            if(pane!="Names"||EditedDevice()!=device||!Unique(device))throw new Exception("MagicDNS panel");
            group.Peers["127.0.0.1"].Host=device;
            if(Unique(device))throw new Exception("Duplicate MagicDNS host");
            click("ClosePane");
            if(pane!=""||discovery)throw new Exception("Broadcast enabled without opt-in");
            click("R2");
            if(rows.Count!=8||!group.Muted||rows.ContainsKey("1"))throw new Exception("Stale room member");
            click("Leave");
            if(group.Room!=0||rows.Count!=12||showRoom||B("RoomTab").Visibility!=Visibility.Collapsed)throw new Exception("Leaving channel");
        }
        group=null;
    }
    [STAThread] public static int Main(string[] args){
        try{
            if(args.Length==1&&args[0]=="--test-routes"){
                Network.Check();var routes=Network.Read(29132);
                return routes.Any(r=>r.Local&&r.hostname=="LK-Probe-1"&&Network.Address(r.ipv4))&&
                    routes.Any(r=>!r.Local&&!r.Direct&&r.hostname=="LK-Probe-2"&&Network.Address(r.ipv4)&&!string.IsNullOrEmpty(r.id))?0:2;
            }
            if(args.Length==2&&args[0]=="--prepare"){Runtime.Install(args[1]);return 0;}
            if(args.Length==6&&args[0]=="--lan"&&(args[3]=="standard"||args[3]=="broadcast")&&(args[5]=="ip"||args[5]=="dns"))
                return Network.RunHelper(int.Parse(args[1]),int.Parse(args[2]),args[3]=="broadcast",args[4],args[5]=="dns");
            if(args.Length>0&&args[0]=="--lan")return 16;
            if(args.Length==1&&args[0]=="--test-devices"){
                var ports=AudioPort.Scan();
                File.WriteAllText("devices-test.txt","Inputs "+ports.Count(p=>p.Input)+"/"+NAudio.Wave.WaveIn.DeviceCount+" outputs "+ports.Count(p=>!p.Input)+"/"+NAudio.Wave.WaveOut.DeviceCount+" defaults "+ports.Count(p=>p.Default));return 0;
            }
            if(args.Length==1&&args[0]=="--test"){Tests.Run();new Desktop().ExerciseTabs();File.AppendAllText("test.txt","Roster, live gain, sensitivity, devices, room switch and leave passed"+Environment.NewLine);return 0;}
            if(args.Length==1&&args[0]=="--preview"){
                new Desktop().Screenshot("start.png",false);
                new Desktop().Screenshot("start-small.png",false,false,false,true);
                new Desktop().Screenshot("room.png",true,false,true);
                new Desktop().Screenshot("crowded.png",true,true);
                new Desktop().Screenshot("room12.png",true,true,true);
                new Desktop().Screenshot("narrow.png",true,true,true,true);
                foreach(var panel in new[]{"Input","Output","Lan","Names"})new Desktop().Screenshot(panel+".png",true,true,true,false,panel);
                return 0;
            }
            if(args.Length==1&&args[0]=="--test-tray"){
                using(var check=new EventWaitHandle(false,EventResetMode.AutoReset))new Desktop().Run(check,true);
                return 0;
            }
            using(var wake=new EventWaitHandle(false,EventResetMode.AutoReset,WakeName))
            using(var mutex=new Mutex(true,@"Local\LaokuaiFriendsUI",out var first)){
                if(first)new Desktop().Run(wake);else wake.Set();
            }
            return 0;
        }catch(Exception e){
            if(args.Length==0)MessageBox.Show("启动失败，请检查程序包和系统环境。"+e.GetType().Name);
            else if(args[0]=="--test"||args[0]=="--test-tray"||args[0]=="--preview")File.WriteAllText("failure.txt",e.ToString());
            return 1;
        }
    }
}
}
