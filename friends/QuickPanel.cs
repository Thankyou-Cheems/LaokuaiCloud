using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Threading.Tasks;
using NAudio.Wave;
using System.IO;
using System.Windows.Automation;
using System.Globalization;

namespace Laokuai {
partial class Desktop {
    string pane="",inputId=Network.Load("mic-id"),outputId=Network.Load("speaker-id");
    bool scanning,discovery;
    long scanAt;
    AudioPort[] ports;
    AudioPort microphone,speaker;
    Slider Master=>Get<Slider>("OutputVolume");
    void SaveOption(string key,string value){
        try{Network.Save(key,value);}catch{Notify("当前设置已生效，未能保存到本机。");}
    }
    void InitQuickPanel(){
        CaptionButton(B("Input"),"up","",ink);CaptionButton(B("Output"),"up","",paper);
        CaptionButton(B("ClosePane"),"close","",paper);
        CaptionButton(B("Lan"),"game","游戏联机设置",pale);
        B("ClosePane").Click+=(s,e)=>ClosePane();
        Get<Grid>("Overlay").MouseLeftButtonDown+=(s,e)=>{if(e.OriginalSource==s)ClosePane();};
        view.PreviewKeyDown+=(s,e)=>{if(e.Key==Key.Escape&&pane!=""){ClosePane();e.Handled=true;}};
        view.Deactivated+=(s,e)=>ClosePane();
        foreach(string name in new[]{"Input","Output","Lan"})B(name).Click+=(s,e)=>{
            if(pane==name){ClosePane();return;}
            ClosePane();pane=name;DrawPanel();if(name!="Lan")ScanDevices();
        };
        foreach(string key in new[]{"Balance","Protect"}){
            var c=C(key);c.IsChecked=Network.Load(key)!="off";
            c.Click+=(s,e)=>{SaveOption(key,c.IsChecked==true?"on":"off");Render();};
        }
        if(int.TryParse(Network.Load("master"),out int v)&&v>=0&&v<=150)Master.Value=v;
        Master.ValueChanged+=(s,e)=>{
            T("Percent").Text=Master.Value+"%";
            if(group!=null)group.OutputVolume=(float)(Master.Value/100);
        };
        Master.MouseDoubleClick+=(s,e)=>{Master.Value=100;e.Handled=true;};
        B("DeviceCheck").Click+=(s,e)=>TestPort();
    }
    void ClosePane(){
        StopCheck();
        if(pane=="Output")SaveOption("master",Master.Value.ToString(CultureInfo.InvariantCulture));
        pane="";Get<Grid>("Overlay").Visibility=Visibility.Collapsed;
    }
    void Option(string title,bool selected,Action click,string icon){
        var row=new DockPanel();
        var glyph=Glyph(selected?"check":icon,selected?ink:pale,17);
        row.Children.Add(glyph);
        var label=Label(title,selected?ink:paper);
        label.Margin=new Thickness(10,0,0,0);row.Children.Add(label);
        row.Width=254;
        var button=new Button{Content=row,Height=38,Padding=new Thickness(6,0,6,0),ToolTip=title,Margin=new Thickness(0,2,0,2),
            Background=Color(selected?gold:"#3A4439")};
        AutomationProperties.SetName(button,title+(selected?"，已选中":""));
        button.Click+=(s,e)=>click();Get<StackPanel>("Choices").Children.Add(button);
    }
    void DrawPanel(){
        if(pane=="")return;
        bool lan=pane=="Lan",input=pane=="Input";
        var symbol=lan?"game":input?"mic":"head";
        Get<Grid>("Overlay").Visibility=Visibility.Visible;
        var box=Get<Border>("Flyout");
        box.HorizontalAlignment=lan?HorizontalAlignment.Left:HorizontalAlignment.Right;
        box.Margin=lan?new Thickness(16,0,0,14):new Thickness(0,0,input?165:26,10);
        Get<ContentControl>("PaneTitle").Content=Caption(symbol,lan?"游戏联机设置":input?"麦克风":"收听设备",paper);
        Get<StackPanel>("Choices").Children.Clear();
        Get<StackPanel>("Master").Visibility=pane=="Output"?Visibility.Visible:Visibility.Collapsed;
        T("Percent").Text=Master.Value+"%";
        B("DeviceCheck").Visibility=lan?Visibility.Collapsed:Visibility.Visible;
        if(lan){
            Option("标准联机   ·   UDP 直连优先",!discovery,()=>ChooseLan(false),symbol);
            Option("搜房辅助   ·   转发 UDP 广播",discovery,()=>ChooseLan(true),"link");
            T("PaneHint").Text="先联机再启动游戏。搜不到房间时，点房主昵称复制虚拟 IP，或尝试搜房辅助。\n\n辅助会将本机物理网卡发出的 UDP 广播（可能含其他应用的数据）转给群友。只在可信的私人网络使用，退出后关闭。"+
                (helper==null?"":"\n更换模式需要重新联机，会中断当前游戏和语音。");
            return;
        }
        var id=input?inputId:outputId;
        var selected=input?microphone:speaker;
        B("DeviceCheck").Content=input?"测试麦克风  ·  本地电平 5 秒":"播放测试音";
        B("DeviceCheck").IsEnabled=selected!=null;

        Option("跟随系统默认",id=="",()=>SelectPort(input,""),symbol);
        if(ports!=null)foreach(var port in ports.Where(p=>p.Input==input)){
            string title=port.Name;
            if(ports.Count(p=>p.Input==input&&p.Name==port.Name)>1)title+=" ("+(port.Number+1)+")";
            Option(title,port.Id==id,()=>SelectPort(input,port.Id),symbol);
        }
        T("PaneHint").Text=ports==null?"正在读取设备…":selected==null?"所选设备不可用，请重新选择。":(id==""?"系统默认  ·  ":"已选择  ·  ")+selected.Name;
    }
    void ChooseLan(bool enabled){
        ClosePane();
        if(discovery==enabled||connecting)return;
        bool reconnectRequested=helper!=null;
        if(reconnectRequested){
            if(MessageBox.Show(view,"切换模式将断开游戏和语音，再重新连接游戏网络。现在切换吗？","切换联机模式",MessageBoxButton.YesNo,MessageBoxImage.Warning,MessageBoxResult.No)!=MessageBoxResult.Yes)return;
            Disconnect(false);
            if(Get<PasswordBox>("Pass").Password.Length==0)Notify("请重新输入群密码并连接。");
        }
        discovery=enabled;CaptionButton(B("Lan"),"game",enabled?"搜房辅助已选用":"游戏联机设置",pale);
        if(reconnectRequested&&Get<PasswordBox>("Pass").Password.Length>0)Connect();
    }
    void SelectPort(bool input,string id){
        if(input)inputId=id;else outputId=id;
        SaveOption(input?"mic-id":"speaker-id",id);
        ApplyPorts(ports??Array.Empty<AudioPort>());ClosePane();scanAt=0;
        Notify(input?"麦克风选择已更新":"收听设备选择已更新");
    }
    async void ScanDevices(){
        if(scanning)return;
        scanning=true;scanAt=Group.Now+2300;
        try{
            var found=await Task.Run(()=>AudioPort.Scan());
            if(!quitting)ApplyPorts(found);
        }catch{if(!quitting)Notify("读取音频设备失败，请检查 Windows 声音设置。");}
        finally{scanning=false;}
    }
    void ApplyPorts(AudioPort[] found){
        var mic=AudioPort.Resolve(found,true,inputId);
        var play=AudioPort.Resolve(found,false,outputId);
        bool inputChanged=!AudioPort.Same(mic,microphone),outputChanged=!AudioPort.Same(play,speaker);
        bool refresh=ports==null||!found.Select(p=>p.Id+p.Name+p.Default).SequenceEqual(ports.Select(p=>p.Id+p.Name+p.Default));
        ports=found;microphone=mic;speaker=play;
        if(inputChanged||outputChanged)StopCheck();
        if(outputChanged){sound?.Dispose();sound=null;retry=0;}
        if(inputChanged)sound?.ChangeInput(mic);
        if(group!=null&&group.Room>0&&((inputChanged&&mic==null)||(outputChanged&&play==null)||!group.Muted&&(mic==null||play==null))){
            group.Muted=true;group.Pulse();Notify("音频设备已断开，麦克风保持静音。请点箭头重新选设备。");
        }
        if(refresh){
            B("Input").ToolTip="选择麦克风  ·  "+(mic?.Name??"不可用");
            B("Output").ToolTip="选择收听设备  ·  "+(play?.Name??"不可用");
            if(pane=="Input"||pane=="Output")DrawPanel();
        }
    }
    WaveInEvent checkIn;
    WaveOutEvent checkOut;
    RawSourceWaveStream tone;
    volatile int testMeter;
    long checkUntil;
    void StopCheck(){
        checkUntil=0;
        var mic=checkIn;checkIn=null;
        try{mic?.Dispose();}catch{}
        try{checkOut?.Dispose();}catch{}
        checkOut=null;tone?.Dispose();tone=null;
        Get<Border>("TestRail").Visibility=Visibility.Collapsed;
    }
    void TestPort(){
        if(checkUntil!=0){StopCheck();DrawPanel();return;}
        try{
            var format=new WaveFormat(48000,16,1);
            if(pane=="Input"){
                if(group!=null&&!group.Muted){T("PaneHint").Text="请先静音后再做本地测试。开麦时可直接看底部电平。";return;}
                var mic=new WaveInEvent{DeviceNumber=microphone.CheckedNumber(),WaveFormat=format,BufferMilliseconds=40};
                checkIn=mic;testMeter=0;
                int remaining=48000*2*5;
                mic.DataAvailable+=(s,e)=>{
                    if(checkIn!=mic||e.BytesRecorded<2)return;
                    remaining-=e.BytesRecorded;
                    if(remaining<=0){try{mic.StopRecording();}catch{}return;}
                    double sum=0;
                    for(int i=0;i+1<e.BytesRecorded;i+=2){double x=BitConverter.ToInt16(e.Buffer,i);sum+=x*x;}
                    testMeter=AudioPort.Meter(Level.Db(Math.Sqrt(sum/(e.BytesRecorded/2))/32768));
                };
                mic.StartRecording();
                checkUntil=Group.Now+5000;
                Get<Border>("TestLevel").Width=0;
                Get<Border>("TestRail").Visibility=Visibility.Visible;
                T("PaneHint").Text="请说话，观察下方电平。声音不保存，也不发送。";
            }else if(pane=="Output"){
                if(Master.Value==0){T("PaneHint").Text="收听音量为零，请先调高音量。";return;}
                var samples=new short[19200];
                for(int i=0;i<samples.Length;i++)
                    samples[i]=(short)(Master.Value*24*Math.Sin(Math.PI*i/samples.Length)*Math.Sin(2*Math.PI*523.25*i/48000));
                var data=new byte[samples.Length*2];Buffer.BlockCopy(samples,0,data,0,data.Length);
                tone=new RawSourceWaveStream(new MemoryStream(data),format);
                checkOut=new WaveOutEvent{DeviceNumber=speaker.CheckedNumber(),DesiredLatency=80};
                checkOut.Init(tone);checkOut.Play();checkUntil=Group.Now+650;
            }
            B("DeviceCheck").Content="停止测试";
        }catch{StopCheck();T("PaneHint").Text="无法打开设备，请检查授权、占用情况或重新选择。";}
    }
    void TickCheck(){
        if(checkUntil==0)return;
        if(Group.Now>=checkUntil){StopCheck();DrawPanel();return;}
        if(checkIn!=null)Get<Border>("TestLevel").Width=testMeter*3.12;
    }
    void BalanceDisplay(Peer[] peers,int room,bool deaf,long now){
        bool on=C("Balance").IsChecked==true;
        int active=0;
        T("AutoCol").Visibility=showRoom?Visibility.Visible:Visibility.Collapsed;
        foreach(var p in peers){
            bool audible=room>0&&!deaf&&p.Room==room&&p.Volume>0&&Master.Value>0&&now-p.Decoded<550;
            if(audible)active++;
            if(!showRoom||p.Room!=room)continue;
            var cell=rows[p.Id].Auto;
            string text=!on?"关闭":!audible?"—":p.Gain.ToString("+0.0;-0.0;0.0",CultureInfo.InvariantCulture);
            if(cell.Text==text)continue;
            cell.Text=text;cell.Foreground=Color(!on||!audible?muted:p.Gain>0?green:p.Gain<0?"#975717":ink);
        }
        T("BalanceState").Text=!on?"仅使用手动音量":room==0?"加入语音后按人调节":deaf||Master.Value==0?"收听已关闭":active>0?"正在均衡  ·  "+active+" 人":"等待队友说话";
    }
}
}
