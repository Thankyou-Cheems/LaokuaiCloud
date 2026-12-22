using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Runtime.InteropServices;

namespace Laokuai {
sealed class Bindings {
    public static readonly int[] Defaults={66,71,86,0,0,0};
    public readonly int[] Keys;
    public Bindings(int[] keys){Keys=(int[])keys.Clone();}
    public static bool Valid(int[] keys){
        if(keys.Length!=6||keys.Any(k=>k<0||k>2047||k!=0&&(!Allowed(k&255))))return false;
        var set=keys.Where(k=>k!=0).ToArray();
        return set.Distinct().Count()==set.Length;
    }
    static bool Allowed(int code)=>code>=4&&code<=254&&code!=16&&code!=17&&code!=18&&code!=27&&code!=91&&code!=92&&(code<160||code>165);
    public static Bindings Parse(string text){
        var a=text.Split(',').Select(s=>int.TryParse(s,out int k)?k:-1).ToArray();
        return new Bindings(Valid(a)?a:Defaults);
    }
    public override string ToString()=>string.Join(",",Keys);
    public static string Label(int code){
        if(code==0)return "未设置";
        int k=code&255;
        string key=k==4?"鼠标中键":k==5?"鼠标侧键 1":k==6?"鼠标侧键 2":KeyInterop.KeyFromVirtualKey(k).ToString();
        return ((code&256)!=0?"Ctrl + ":"")+((code&512)!=0?"Alt + ":"")+((code&1024)!=0?"Shift + ":"")+key;
    }
    [DllImport("user32.dll")]static extern short GetAsyncKeyState(int key);
    static bool Down(int k)=>GetAsyncKeyState(k)<0;
    public bool Pressed(int i){
        int code=Keys[i];
        if(code==0||!Down(code&255))return false;
        int mods=(Down(17)?256:0)|(Down(18)?512:0)|(Down(16)?1024:0);
        return i<3?(mods&code)==(code&~255):mods==(code&~255);
    }
    public bool BlockVoice()=>Pressed(0)||Pressed(1)||Pressed(2);
    public bool PushToTalk=>Keys[5]!=0;
    public string Summary=>string.Join(" / ",Keys.Take(3).Where(k=>k!=0).Select(Label));

#if !WINDOWS_BRIDGE
    public Bindings Edit(Window owner,bool preview=false){
        var dlg=new Window{Title="唠蒯   /   语音按键",Width=475,SizeToContent=SizeToContent.Height,
            WindowStartupLocation=WindowStartupLocation.CenterOwner,ResizeMode=ResizeMode.NoResize,FontFamily=owner.FontFamily,
            Background=(Brush)new BrushConverter().ConvertFromString("#F5F5EB"),Resources=owner.Resources,FontSize=14};
        if(!preview)dlg.Owner=owner;
        var panel=new StackPanel{Margin=new Thickness(22)};
        dlg.Content=panel;
        panel.Children.Add(new TextBlock{Text="语音按键",FontSize=22,FontWeight=FontWeights.Bold});
        panel.Children.Add(new TextBlock{Text="点选右侧按键，再按新键。支持 Ctrl、Alt、Shift 组合键和鼠标中键、侧键。Esc 取消录入。",TextWrapping=TextWrapping.Wrap,Margin=new Thickness(0,8,0,12)});
        int[] next=(int[])Keys.Clone();int pending=-1;
        var labels=new[]{"丝瓜模式  ·  小队","丝瓜模式  ·  指挥","丝瓜模式  ·  附近","开麦 / 静音","收听 / 关闭收听","按住说话"};
        var slots=new Button[6];
        var status=new TextBlock{TextWrapping=TextWrapping.Wrap,Margin=new Thickness(0,12,0,16),Foreground=Brushes.SaddleBrown};
        var save=new Button{Content="保存按键",Width=128,Background=(Brush)new BrushConverter().ConvertFromString("#FFCC03")};
        Action refresh=()=>{
            for(int i=0;i<slots.Length;i++)slots[i].Content=pending==i?"请按下新键…":Label(next[i]);
            save.IsEnabled=pending<0&&Valid(next);
            status.Text=pending>=0?"正在录入「"+labels[pending]+"」":!Valid(next)?"有重复按键，请重新设置。":
                "前三项仅在 Squad 前台暂停发话，其他按键在语音房全局生效。设置按住说话后，需先开启麦克风。";
        };
        for(int i=0;i<6;i++){
            int j=i;
            var row=new DockPanel{Margin=new Thickness(0,i==3?13:3,0,3)};
            var clear=new Button{Content="清除",Width=58,Margin=new Thickness(6,0,0,0)};
            DockPanel.SetDock(clear,Dock.Right);row.Children.Add(clear);
            clear.Click+=(s,e)=>{next[j]=0;pending=-1;refresh();};
            var label=new StackPanel{Width=151,Orientation=Orientation.Horizontal,VerticalAlignment=VerticalAlignment.Center};
            label.Children.Add(Desktop.Glyph(new[]{"shield","shield","shield","mic","head","talk"}[i],"#625537",17));
            label.Children.Add(new TextBlock{Text=labels[i],FontSize=13,Margin=new Thickness(6,0,0,0),VerticalAlignment=VerticalAlignment.Center});
            row.Children.Add(label);
            slots[i]=new Button{Padding=new Thickness(4,9,4,9),FontSize=13};
            slots[i].Click+=(s,e)=>{pending=j;refresh();};
            row.Children.Add(slots[i]);panel.Children.Add(row);
        }
        Action<int> capture=code=>{
            if(code==27){pending=-1;refresh();return;}
            if(!Allowed(code))return;
            var m=Keyboard.Modifiers;
            next[pending]=code|((m&ModifierKeys.Control)!=0?256:0)|((m&ModifierKeys.Alt)!=0?512:0)|((m&ModifierKeys.Shift)!=0?1024:0);
            pending=-1;refresh();
        };
        dlg.PreviewKeyDown+=(s,e)=>{
            if(pending<0)return;
            e.Handled=true;
            if(!e.IsRepeat)capture(KeyInterop.VirtualKeyFromKey(e.Key==Key.System?e.SystemKey:e.Key==Key.ImeProcessed?e.ImeProcessedKey:e.Key));
        };
        dlg.PreviewMouseDown+=(s,e)=>{
            if(pending<0||e.ChangedButton==MouseButton.Left||e.ChangedButton==MouseButton.Right)return;
            capture(e.ChangedButton==MouseButton.Middle?4:e.ChangedButton==MouseButton.XButton1?5:6);e.Handled=true;
        };
        panel.Children.Add(status);
        var bar=new DockPanel();
        var reset=new Button{Content="恢复默认值",Width=120,HorizontalAlignment=HorizontalAlignment.Left};
        reset.Click+=(s,e)=>{next=(int[])Defaults.Clone();pending=-1;refresh();};
        save.Click+=(s,e)=>{
            try{Network.Save("bindings",string.Join(",",next));dlg.DialogResult=true;}
            catch{status.Text="无法写入按键设置，请检查当前用户的本地权限。";}
        };
        DockPanel.SetDock(save,Dock.Right);bar.Children.Add(save);bar.Children.Add(reset);
        panel.Children.Add(bar);refresh();
        if(preview){
            panel.Measure(new Size(430,800));panel.Arrange(new Rect(0,0,430,panel.DesiredSize.Height));
            panel.UpdateLayout();
            int h=(int)Math.Ceiling(panel.DesiredSize.Height);
            var image=new System.Windows.Media.Imaging.RenderTargetBitmap(430,h,96,96,PixelFormats.Pbgra32);
            var bg=new DrawingVisual();
            using(var ctx=bg.RenderOpen())ctx.DrawRectangle(dlg.Background,null,new Rect(0,0,430,h));
            image.Render(bg);image.Render(panel);
            var png=new System.Windows.Media.Imaging.PngBitmapEncoder();
            png.Frames.Add(System.Windows.Media.Imaging.BitmapFrame.Create(image));
            using(var file=System.IO.File.Create("keys.png"))png.Save(file);
            return this;
        }
        return dlg.ShowDialog()==true?new Bindings(next):this;
    }
#endif
}
}
