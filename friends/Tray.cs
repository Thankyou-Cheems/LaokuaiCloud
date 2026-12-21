using System;
using System.IO;
using System.Linq;
using System.Threading;
using System.Windows;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Forms=System.Windows.Forms;
using Icon=System.Drawing.Icon;

namespace Laokuai {
partial class Desktop {
    const string WakeName=@"Local\LaokuaiFriendsShow";
    bool exiting,testingTray,tipShown;
    Icon trayIcon;
    Forms.ToolStripMenuItem trayState,trayMic,trayDeaf,trayCopy,trayName,trayLeave,closeToTray;
    Forms.ToolStripMenuItem[] trayRooms=new Forms.ToolStripMenuItem[3];
    WindowState restoreState=WindowState.Normal;
    static Stream IconStream()=>typeof(Desktop).Assembly.GetManifestResourceStream("Laokuai.ico");
    void WindowBehavior(){
        using(var stream=IconStream()){
            var frames=new IconBitmapDecoder(stream,BitmapCreateOptions.PreservePixelFormat,BitmapCacheOption.OnLoad).Frames;
            view.Icon=frames.First(f=>f.PixelWidth==32);
        }
        view.StateChanged+=(s,e)=>{
            if(view.WindowState!=WindowState.Minimized)restoreState=view.WindowState;
            else if(tray!=null)HideToTray();
        };
        view.Closing+=(s,e)=>{
            if(exiting||tray==null||!closeToTray.Checked)return;
            e.Cancel=true;HideToTray();
            if(!tipShown&&!testingTray){
                tipShown=true;
                tray.ShowBalloonTip(3000,"唠蒯已收到托盘","联机和语音会继续运行。右键托盘图标可静音或退出。",Forms.ToolTipIcon.Info);
            }
        };
        view.Closed+=(s,e)=>{
            quitting=true;ClosePane();clock.Stop();hotkeys.Stop();
            try{if(!testingTray)Disconnect(false);}
            finally{
                if(tray!=null){tray.Visible=false;tray.ContextMenuStrip.Dispose();tray.Dispose();tray=null;}
                trayIcon?.Dispose();
            }
        };
    }
    void HideToTray(){
        ClosePane();view.Hide();
    }
    void Show(){
        if(quitting||exiting)return;
        view.WindowState=restoreState;view.Show();view.Activate();
    }
    void ExitTray(){exiting=true;view.Close();}
    string TrayStatus(){
        string net=local==null?(helper==null?"未联机":"正在联机"):hub?"已联机":"等待群节点";
        if(group==null||group.Room==0)return "唠蒯 · "+net;
        return "唠蒯 · "+net+" · "+rooms[group.Room]+" · "+(group.Deaf?"关闭收听":group.Muted?"已静音":group.Protected?"丝瓜模式暂停":group.Talking?"发话中":"已开麦");
    }
    void RefreshTray(){
        if(tray==null)return;
        var status=TrayStatus();
        if(tray.Text!=status)tray.Text=status;
    }
    void MenuState(){
        int room=group?.Room??0;
        trayState.Text=TrayStatus();
        trayMic.Enabled=room>0&&!group.Deaf;
        trayMic.Text=group?.Muted!=false?"开启麦克风":"麦克风静音";
        trayDeaf.Enabled=trayLeave.Enabled=room>0;
        trayDeaf.Text=group?.Deaf==true?"恢复收听":"关闭收听";
        trayCopy.Enabled=local!=null;trayCopy.Text="复制游戏地址"+(local==null?"":"  "+local);
        trayName.Visible=magic&&local!=null;
        for(int i=0;i<3;i++){
            trayRooms[i].Enabled=group!=null;
            trayRooms[i].Checked=room==i+1;
        }
    }
    void InitTray(){
        using(var stream=IconStream())using(var ico=new Icon(stream,32,32))trayIcon=(Icon)ico.Clone();
        var menu=new Forms.ContextMenuStrip{ShowImageMargin=false,ShowCheckMargin=true};
        Forms.ToolStripMenuItem Item(string name,Action run){
            var item=new Forms.ToolStripMenuItem(name);
            item.Click+=(s,e)=>run();menu.Items.Add(item);return item;
        }
        trayState=Item("唠蒯",Show);trayState.Enabled=false;
        Item("打开唠蒯",Show);
        trayCopy=Item("复制游戏地址",()=>CopyAddress(local));
        trayName=Item("核对并复制 MagicDNS 域名",()=>CopyName(null));
        menu.Items.Add(new Forms.ToolStripSeparator());
        trayMic=Item("开启麦克风",ToggleMic);
        trayDeaf=Item("关闭收听",ToggleDeaf);
        for(int i=1;i<=3;i++){int target=i;trayRooms[i-1]=Item(rooms[i],()=>Room(target));}
        trayLeave=Item("退出语音房",()=>Room(0));
        menu.Items.Add(new Forms.ToolStripSeparator());
        closeToTray=Item("关闭窗口时收进托盘",()=>SaveOption("tray",closeToTray.Checked?"on":"off"));
        closeToTray.CheckOnClick=true;closeToTray.Checked=testingTray||Network.Load("tray")!="off";
        menu.Items.Add(new Forms.ToolStripSeparator());
        Item("退出唠蒯并断开联机",ExitTray);
        menu.Opening+=(s,e)=>MenuState();
        tray=new Forms.NotifyIcon{Icon=trayIcon,ContextMenuStrip=menu,Text=TrayStatus(),Visible=true};
        tray.MouseClick+=(s,e)=>{if(e.Button==Forms.MouseButtons.Left)Show();};
    }
    void Run(EventWaitHandle wake,bool test=false){
        testingTray=test;
        var app=new Application();
        app.SessionEnding+=(s,e)=>exiting=true;
        InitTray();
        var listener=ThreadPool.RegisterWaitForSingleObject(wake,(s,t)=>{
            if(!quitting)view.Dispatcher.BeginInvoke(new Action(Show));
        },null,Timeout.Infinite,false);
        if(test){
            view.Opacity=0;view.ShowInTaskbar=false;
            view.Loaded+=(s,e)=>view.Dispatcher.BeginInvoke(new Action(()=>{
                MenuState();
                if(tray.Icon==null||view.Icon==null||!tray.Visible||trayMic.Enabled||trayCopy.Enabled)throw new Exception("Tray state");
                C("Chimes").IsChecked=false;nick="托盘测试";
                using(group=new Group("127.0.0.41",nick)){
                    MenuState();trayRooms[1].PerformClick();MenuState();
                    if(group.Room!=2||!group.Muted||!trayMic.Enabled||!trayRooms[1].Checked)throw new Exception("Tray room");
                    trayMic.PerformClick();MenuState();
                    if(group.Muted||!TrayStatus().Contains("已开麦"))throw new Exception("Tray mic");
                    trayDeaf.PerformClick();MenuState();
                    if(!group.Deaf||!group.Muted||trayMic.Enabled)throw new Exception("Tray deafen");
                    trayLeave.PerformClick();MenuState();
                    if(group.Room!=0||trayLeave.Enabled)throw new Exception("Tray leave");
                }
                group=null;Render();
                view.Close();
                if(view.IsVisible||quitting)throw new Exception("Close to tray");
                wake.Set();
                var timeout=new DispatcherTimer{Interval=TimeSpan.FromMilliseconds(1200)};
                timeout.Tick+=(x,y)=>{
                    timeout.Stop();
                    if(!view.IsVisible){ExitTray();throw new Exception("Reactivation");}
                    view.WindowState=WindowState.Minimized;
                    if(view.IsVisible)throw new Exception("Minimize");
                    Show();ExitTray();
                };
                timeout.Start();
            }));
        }else view.Loaded+=(s,e)=>{clock.Start();hotkeys.Start();if(Network.Load("auto")=="yes"&&Network.Valid(Network.Load("group")))Connect();};
        try{app.Run(view);}finally{listener.Unregister(null);}
        if(test&&(!quitting||tray!=null))throw new Exception("Exit tray");
    }
}
}
