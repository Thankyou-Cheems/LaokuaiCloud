using System;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Automation;
using System.Windows.Shapes;
using System.Globalization;

namespace Laokuai {
partial class Desktop {
    const string paper="#F5F5EB", muted="#776E59", ink="#293128", pale="#E0C799", gold="#FFCC03", green="#336947", bad="#A33E32";
    static readonly Dictionary<string,string> symbols=new Dictionary<string,string>{
        ["mic"]="M9 6A3 3 0 0 1 15 6V11A3 3 0 0 1 9 11Z M5 10V11A7 7 0 0 0 19 11V10 M12 18V22 M8 22H16",
        ["mute"]="M9 5Q10 2 13 3Q15 3 15 6V10 M9 10V11Q9 14 12 14 M5 10V11A7 7 0 0 0 16 17 M19 10V12L18 14 M12 18V22 M8 22H16 M3 3L21 21",
        ["head"]="M3 16V11A9 9 0 0 1 21 11V16 M3 13H8V21H6Q3 21 3 18Z M21 13H16V21H18Q21 21 21 18Z",
        ["deaf"]="M3 16V11Q3 9 4 7 M7 4Q9 2 12 2A9 9 0 0 1 21 11V17 M3 13H8V21H6Q3 21 3 18Z M21 13H18 M16 17V21H19 M2 2L22 22",
        ["talk"]="M3 10V14 M7.5 6V18 M12 2V22 M16.5 7V17 M21 10V14",
        ["room"]="M3 9H7L12 5V19L7 15H3Z M16 9Q19 12 16 15 M19 6Q25 12 19 18",
        ["silent"]="M2 9H6L11 5V19L6 15H2Z M16 9L22 15 M22 9L16 15",
        ["pause"]="M5 4H9V20H5Z M15 4H19V20H15Z",
        ["warning"]="M12 3L22 21H2Z M12 9V14 M12 17V17.5",
        ["game"]="M3 8Q4 5 7 5H17Q20 5 21 9L23 17Q23 22 19 19L16 16H8L5 19Q1 22 1 17Z M5 11H10 M7.5 8.5V13.5 M16 12H16.2 M19 9H19.2",
        ["link"]="M9 15L15 9 M10 7L13 4A5 5 0 0 1 20 11L17 14 M7 10L4 13A5 5 0 0 0 11 20L14 17",
        ["unplug"]="M9 2V7 M15 2V7 M5 7H19V9Q19 16 12 16Q5 16 5 9Z M12 16V22 M2 2L22 22",
        ["trace"]="M8 5H4V22H20V5H16 M8 2H16V7H8Z M7 14H10L12 10L14 17L16 14H17",
        ["keyboard"]="M2 5H22V19H2Z M6 9H6.3 M10 9H10.3 M14 9H14.3 M18 9H18.3 M6 12H6.3 M10 12H10.3 M14 12H14.3 M18 12H18.3 M8 16H16",
        ["copy"]="M8 8H21V21H8Z M4 16H3V3H16V4",
        ["power"]="M12 2V11 M6 5A9 9 0 1 0 18 5",
        ["leave"]="M9 3H3V21H9 M8 12H22 M17 7L22 12L17 17",
        ["adjust"]="M5 3V8 M5 13V21 M12 3V13 M12 18V21 M19 3V5 M19 10V21 M3 8H7V13H3Z M10 13H14V18H10Z M17 5H21V10H17Z",
        ["shield"]="M12 2L21 6V11Q20 18 12 22Q4 18 3 11V6Z M8 12L11 15L16 9",
        ["relay"]="M3 8H20L16 4 M21 16H4L8 20",
        ["unknown"]="M6 8Q6 3 12 3Q18 3 18 8Q18 11 14 13L12 14V16 M12 20V21",
        ["arrow"]="M3 12H21 M14 5L21 12L14 19",
        ["up"]="M5 15L12 8L19 15",
        ["close"]="M5 5L19 19 M19 5L5 19",
        ["check"]="M4 12L10 18L21 6"
    };
    static readonly Dictionary<string,Geometry> paths=new Dictionary<string,Geometry>();
    internal static FrameworkElement Glyph(string name,string hue,int size=19){
        if(!paths.TryGetValue(name,out var shape)){shape=Geometry.Parse(symbols[name]);shape.Freeze();paths[name]=shape;}
        var canvas=new Canvas{Width=24,Height=24};
        canvas.Children.Add(new Path{Data=shape,Stroke=Color(hue),StrokeThickness=name=="talk"?2.8:1.85,StrokeStartLineCap=PenLineCap.Round,StrokeEndLineCap=PenLineCap.Round,StrokeLineJoin=PenLineJoin.Round});
        return new Viewbox{Width=size,Height=size,Child=canvas,VerticalAlignment=VerticalAlignment.Center};
    }
    static StackPanel Horizontal()=>new StackPanel{Orientation=Orientation.Horizontal,VerticalAlignment=VerticalAlignment.Center};
    static StackPanel Caption(string glyph,string label,string color,int size=18){
        var panel=Horizontal();
        panel.Children.Add(Glyph(glyph,color,size));
        if(!string.IsNullOrEmpty(label))panel.Children.Add(new TextBlock{Text=label,Margin=new Thickness(8,0,0,0),VerticalAlignment=VerticalAlignment.Center,Foreground=Color(color)});
        return panel;
    }
    static void CaptionButton(Button b,string glyph,string label,string color){
        string key=glyph+label+color;
        if(b.Tag as string==key)return;
        b.Tag=key;b.Content=Caption(glyph,label,color);
        AutomationProperties.SetName(b,label.Length==0?b.ToolTip?.ToString()??glyph:label);
    }
    static void SetIcon(ContentControl icon,string name,string color,string hint,int size=21){
        var key=name+color+hint;
        if(icon.Tag as string==key)return;
        icon.Tag=key;icon.Content=Glyph(name,color,size);icon.ToolTip=hint;
        AutomationProperties.SetName(icon,hint);
    }
    void StaticControls(){
        CaptionButton(B("Disconnect"),"power","",pale);
        CaptionButton(B("Join"),"arrow","连接游戏网络",ink);
        CaptionButton(B("Trace"),"trace","复制诊断",ink);
        CaptionButton(B("Keys"),"keyboard","按键设置",ink);
        CaptionButton(B("Leave"),"leave","退出语音","#FFCBAD");
        C("Protect").Content=Caption("shield","丝瓜模式",paper);
        C("Balance").Content=Caption("adjust","动态响度均衡",paper);
        ConfigureBar(0,true,false,false,false,false);
    }
    void ConfigureBar(int room,bool isMuted,bool deaf,bool speak,bool suppressed,bool connected){
        CaptionButton(B("Mic"),isMuted?"mic":"mute",isMuted?"开启麦克风":"静音",ink);
        CaptionButton(B("Deaf"),deaf?"head":"deaf",deaf?"恢复收听":"关闭收听",paper);
        var glyph=room==0?"head":deaf?"deaf":isMuted?"mute":suppressed?"pause":speak?"talk":"mic";
        SetIcon(Get<ContentControl>("SelfIcon"),glyph,speak&&!suppressed&&!isMuted?gold:pale,T("Voice").Text,26);
        SetIcon(Get<ContentControl>("NetIcon"),connected?"link":"unplug",connected?green:muted,T("State").Text,20);
    }
    void Channel(int id,int count,bool active){
        var btn=B("R"+id);
        string text=rooms[id]+"  "+count+" 人";
        if(btn.Tag as string==text+active)return;
        var hue=active?ink:paper;
        btn.Background=Color(active?gold:"#394138");
        var panel=new DockPanel{Width=190};
        var total=new TextBlock{Text=count.ToString("00"),Foreground=Color(active?ink:pale),FontFamily=new FontFamily("Bahnschrift"),FontSize=16,VerticalAlignment=VerticalAlignment.Center};
        DockPanel.SetDock(total,Dock.Right);panel.Children.Add(total);
        panel.Children.Add(Caption(active?"talk":"room",rooms[id],hue,20));btn.Content=panel;
        btn.Tag=text+active;btn.ToolTip=active?"当前频道，"+text:"加入 "+text;
        AutomationProperties.SetName(btn,btn.ToolTip.ToString());
    }
    sealed class FriendLine {
        public Border Border,Avatar;
        public TextBlock Nick,Channel,PathName,Metric,Gain;
        public Border Live;
        public ContentControl Status,Speaker;
        public Border[] Bars;
        public Slider Volume;
        public string Last;
    }
    static TextBlock Label(string text,string color,int font=13)=>new TextBlock{Text=text,FontSize=font,Foreground=Color(color),VerticalAlignment=VerticalAlignment.Center,TextTrimming=TextTrimming.CharacterEllipsis};
    static void Place(Grid grid,FrameworkElement item,int col){Grid.SetColumn(item,col);grid.Children.Add(item);}
    void Tab(Button button,string title,int count,bool selected){
        var key=title+count+selected;
        if(button.Tag as string==key)return;
        button.Tag=key;
        var panel=Horizontal();
        var text=Label(title,selected?ink:muted,17);text.FontWeight=FontWeights.Bold;
        var number=Label(count.ToString("00"),selected?ink:muted,12);number.FontFamily=new FontFamily("Bahnschrift");
        panel.Children.Add(text);
        panel.Children.Add(new Border{Child=number,Padding=new Thickness(6,2,6,1),CornerRadius=new CornerRadius(4),Background=Color(selected?gold:"#E6E6DA"),Margin=new Thickness(8,0,0,0)});
        button.Content=new Border{Child=panel,BorderBrush=selected?Color(ink):Brushes.Transparent,BorderThickness=new Thickness(0,0,0,2),Padding=new Thickness(0,8,0,7)};
        AutomationProperties.SetName(button,title+" "+count+" 人"+(selected?"，当前名单":""));
    }
    static Grid RowGrid(bool room){
        var line=new Grid{Margin=new Thickness(4,0,3,0)};
        foreach(int w in new[]{0,44,180,room?194:126})line.ColumnDefinitions.Add(new ColumnDefinition{Width=line.ColumnDefinitions.Count==0?new GridLength(1,GridUnitType.Star):new GridLength(w)});
        return line;
    }
    void RowSize(){
        var panel=Get<StackPanel>("List");
        double height=Get<ScrollViewer>("Roster").ActualHeight;
        double target=Math.Min(37,Math.Max(30,Math.Floor(height/12)));
        foreach(FrameworkElement item in panel.Children)if(item.Height!=target)item.Height=target;
    }
    void Insert(FriendLine row,Grid grid){
        row.Border=new Border{Height=36,BorderBrush=Color("#DDDED2"),BorderThickness=new Thickness(0,0,0,1),Child=grid};
        Get<StackPanel>("List").Children.Add(row.Border);
    }
    void Person(FriendLine r,Grid line,string name,bool self){
        var cell=new DockPanel{VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(0,0,9,0)};
        var initial=Label(StringInfo.GetNextTextElement(name),ink,12);
        initial.FontWeight=FontWeights.Bold;initial.HorizontalAlignment=HorizontalAlignment.Center;
        r.Avatar=new Border{Width=24,Height=24,CornerRadius=new CornerRadius(12),Child=initial,Margin=new Thickness(0,0,9,0),Background=Color(self?gold:"#E9E4D2")};
        cell.Children.Add(r.Avatar);
        r.Nick=Label(name+(self?"  ·  我":""),ink,13);r.Nick.FontWeight=FontWeights.SemiBold;cell.Children.Add(r.Nick);
        Place(line,cell,0);
        r.Status=new ContentControl{HorizontalAlignment=HorizontalAlignment.Left,VerticalAlignment=VerticalAlignment.Center,Margin=new Thickness(3,0,0,0)};
        Place(line,r.Status,1);
    }
    FriendLine AddSelf(string name){
        var r=new FriendLine();var grid=RowGrid(true);
        Person(r,grid,name,true);
        Place(grid,Label("本机",muted,12),2);
        r.Channel=Label("",muted,12);Place(grid,r.Channel,3);
        Insert(r,grid);return r;
    }
    FriendLine AddRow(Peer p,bool inRoom){
        var r=new FriendLine();
        var line=RowGrid(inRoom);
        Person(r,line,p.Name,false);
        var conn=Horizontal();
        var path=Horizontal();path.Height=14;
        r.Bars=new Border[4];
        for(int j=0;j<4;j++){
            r.Bars[j]=new Border{Width=3,Height=4+j*3,Margin=new Thickness(0,0,2,0),VerticalAlignment=VerticalAlignment.Bottom};
            path.Children.Add(r.Bars[j]);
        }
        r.PathName=Label("",ink,12);r.PathName.Width=40;r.PathName.Margin=new Thickness(6,0,0,0);
        r.Metric=Label("",muted,12);
        conn.Children.Add(path);conn.Children.Add(r.PathName);conn.Children.Add(r.Metric);Place(line,conn,2);
        Insert(r,line);
        if(!inRoom){
            r.Channel=Label("",muted,12);
            Place(line,r.Channel,3);return r;
        }
        var audio=Horizontal();
        var bar=new Grid{Width=124,Margin=new Thickness(5,0,5,0),VerticalAlignment=VerticalAlignment.Center};
        bar.Children.Add(new Border{Background=Color("#C5C6B7"),Margin=new Thickness(6,0,6,0),Height=5,CornerRadius=new CornerRadius(2)});
        r.Live=new Border{Height=5,HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(6,0,0,0),CornerRadius=new CornerRadius(2)};
        bar.Children.Add(r.Live);
        r.Speaker=new ContentControl{VerticalAlignment=VerticalAlignment.Center,Cursor=System.Windows.Input.Cursors.Hand};
        r.Volume=new Slider{Minimum=0,Maximum=2,Tag="live",Value=p.Volume,Foreground=Color(ink),SmallChange=.05,LargeChange=.1};
        bar.Children.Add(r.Volume);
        r.Gain=Label("",muted,12);r.Gain.Width=44;r.Gain.TextAlignment=TextAlignment.Right;
        AutomationProperties.SetName(r.Volume,p.Name+" 的收听音量");
        Action gain=()=>{
            DrawGain(r,p.Volume,0);
            SetIcon(r.Speaker,p.Volume<.001?"silent":"room",p.Volume<.001?bad:muted,p.Volume<.001?"取消本地静音":"仅在本机静音",16);
        };
        double previous=1;
        r.Speaker.MouseLeftButtonUp+=(s,e)=>{if(r.Volume.Value>0){previous=r.Volume.Value;r.Volume.Value=0;}else r.Volume.Value=previous;};
        r.Volume.ValueChanged+=(s,e)=>{p.Volume=(float)r.Volume.Value;volume[p.Id??p.Name]=p.Volume;gain();};
        r.Volume.MouseDoubleClick+=(s,e)=>{r.Volume.Value=1;e.Handled=true;};gain();
        audio.Children.Add(r.Speaker);audio.Children.Add(bar);audio.Children.Add(r.Gain);Place(line,audio,3);
        return r;
    }
    static void DrawGain(FriendLine r,float baseline,double db){
        double value=baseline*Math.Pow(10,db/20);
        string key=baseline+"|"+Math.Round(db,1);
        if(r.Live.Tag as string==key)return;
        r.Live.Tag=key;r.Live.Width=56*Math.Min(2,value);
        string hue=db>.05?green:db<-.05?"#AC6413":"#65775B";
        r.Live.Background=Color(hue);
        r.Gain.Foreground=Color(baseline==0?bad:hue);
        r.Gain.Text=Math.Round(value*100)+"%";
        r.Gain.ToolTip=r.Volume.ToolTip="手动 "+Math.Round(baseline*100)+"%  ·  自动 "+db.ToString("+0.0;-0.0;0.0",CultureInfo.InvariantCulture)+" dB  ·  合计 "+r.Gain.Text+"\n拖动圆点设定基准，双击恢复 100%。彩条满格为 200%，不含总音量和限峰。";
    }
    void Paint(FriendLine r,Peer p,int room,long now){
        string voice=p.Voice(room,now),path=p.RouteName(now),quality=p.Link.Describe(now);
        string id=voice+path+quality+p.Room+"|"+p.Host;
        if(id==r.Last)return;r.Last=id;
        bool speaking=voice=="正在说话"||voice=="正在发话";
        bool alert=voice.Contains("未收到")||voice=="连接不稳";
        string glyph=alert?"warning":speaking?"talk":p.Room==0?"game":p.Deaf?"deaf":p.Muted?"mute":p.Protected?"pause":"mic";
        SetIcon(r.Status,glyph,alert?bad:speaking?green:p.Muted||p.Deaf?"#96604D":muted,voice,18);
        r.Avatar.Background=Color(speaking?"#BFDAA9":p.Room==2?"#D2DEDA":p.Room==3?"#E8DCCF":"#E9E4D2");
        r.Border.Background=Color(speaking?"#E6EEDB":"#00FFFFFF");
        r.Nick.ToolTip=p.Name+"  ·  "+p.Endpoint.Address+"  ·  单击复制 IP"+
            (p.Host==null?"":"\n"+GameNames.Domain(p.Host)+"  ·  右键核对并复制域名");
        if(r.Nick.Tag==null){
            r.Nick.Tag=p.Id;r.Nick.Cursor=System.Windows.Input.Cursors.Hand;
            r.Nick.MouseRightButtonUp+=(s,e)=>CopyName(p);
            r.Nick.MouseLeftButtonUp+=(s,e)=>{
                try{Clipboard.SetText(p.Endpoint.Address.ToString());Notify("已复制 "+p.Name+" 的游戏地址，可粘贴到游戏的 IP 直连框。");}
                catch{Notify("剪贴板忙，请重试。");}
            };
        }
        if(r.Channel!=null){
            r.Channel.Text=rooms[p.Room];r.Channel.Foreground=Color(p.Room==0?muted:ink);
        }
        r.Nick.Foreground=Color(alert?bad:speaking?green:ink);
        if(alert)r.Nick.ToolTip=voice+" · "+r.Nick.ToolTip;
        int level=quality.StartsWith("良好")?4:quality.StartsWith("一般")?3:quality.StartsWith("较差")?1:0;
        string hue=level==4?green:level==3?"#956714":level==1||quality=="无回包"?bad:muted;
        for(int j=0;j<4;j++)r.Bars[j].Background=Color(j<level?hue:"#CCCBBE");
        r.PathName.Text=path;r.PathName.Foreground=Color(hue);
        r.Metric.Text=level==0?quality:quality.Substring(2).Trim().Replace("  丢包","  ·  丢包");
        r.PathName.ToolTip=r.Metric.ToolTip=quality+" · 语音端口往返探测，最近 20 次统计，至少 5 个样本才评估质量。";
        AutomationProperties.SetName(r.Border,p.Name+" "+rooms[p.Room]+" "+voice+" "+path+" "+quality);
    }
}
}
