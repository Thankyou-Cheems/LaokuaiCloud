using System;
using System.Linq;
using System.Net;
using System.Net.Sockets;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using Microsoft.Win32;
using System.Windows;
using System.Windows.Controls;

namespace Laokuai {
static class GameNames {
    public const string Zone="lk.home.arpa";
    public static bool Valid(string label)=>Regex.IsMatch(label??"",@"\A[a-z0-9][a-z0-9-]{0,22}[a-z0-9]\z")&&label!="localhost";
    public static string Device(string label)=>Valid(label)?label:"lk-"+Guid.NewGuid().ToString("N").Substring(0,8);
    public static string Domain(string label)=>Valid(label)?label+"."+Zone:null;
    public static string Options(string label,bool enabled){
        if(!Valid(label))throw new ArgumentException();
        return "--hostname "+label+(enabled?" --accept-dns true --tld-dns-zone "+Zone+".":" --accept-dns false");
    }
    public static bool Matches(IPAddress[] results,string ip){
        var addresses=results.Where(a=>a.AddressFamily==AddressFamily.InterNetwork).Select(a=>a.ToString()).Distinct().ToArray();
        return Network.Address(ip)&&addresses.Length==1&&addresses[0]==ip;
    }
    static bool ScopedRule(){
        using(var root=Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig")){
            if(root==null)return false;
            foreach(var id in root.GetSubKeyNames())using(var key=root.OpenSubKey(id)){
                if(key?.GetValue("Comment") as string=="EasyTier Magic DNS"&&key.GetValue("Name") is string[] names&&names.Any(n=>n.Trim('.').Equals(Zone,StringComparison.OrdinalIgnoreCase)))return true;
            }
        }
        return false;
    }
    public static async Task<bool> Verify(string host,string ip){
        if(!Valid(host)||!Network.Address(ip))return false;
        try{
            if(!await Task.Run(()=>ScopedRule()))return false;
            var lookup=Dns.GetHostAddressesAsync(Domain(host)+".");
            if(await Task.WhenAny(lookup,Task.Delay(2300))!=lookup)return false;
            return Matches(await lookup,ip);
        }catch{return false;}
    }
}

#if !WINDOWS_BRIDGE
partial class Desktop {
    string device=GameNames.Device(Network.Load("device"));
    bool magic=Network.Load("magic")=="yes",resolving;
    void InitNames(){
        B("ApplyNames").Click+=(s,e)=>SaveNames();
        B("MyName").Click+=(s,e)=>CopyName(null);
        B("Copy").MouseRightButtonUp+=(s,e)=>CopyName(null);
        Get<TextBox>("DeviceName").TextChanged+=(s,e)=>{
            var name=EditedDevice();
            T("SampleName").Text=GameNames.Domain(name)??"用 2–24 位英文、数字或中间的短横线";
        };
    }
    string EditedDevice()=>Get<TextBox>("DeviceName").Text.Trim().ToLowerInvariant();
    void NamePanel(){
        pane="Names";DrawPanel();
    }
    void SaveNames(){
        string name=EditedDevice();
        if(!GameNames.Valid(name)){T("SampleName").Text="请用 2–24 个字母或数字，短横线只能放中间";return;}
        bool enabled=C("Magic").IsChecked==true;
        if(connecting){Notify("正在连接，请稍后再改。");return;}
        if(name==device&&magic==enabled){ClosePane();return;}
        if(group!=null)lock(group.Sync)if(group.Peers.Values.Any(p=>p.Host==name)){
            T("SampleName").Text="同群已有这个设备名，请换一个。";return;
        }
        bool reconnect=helper!=null;
        if(reconnect&&MessageBox.Show(view,"保存后将重新连接游戏网络，当前对局和语音会中断。现在继续吗？","MagicDNS 设置",MessageBoxButton.YesNo,MessageBoxImage.Warning,MessageBoxResult.No)!=MessageBoxResult.Yes)return;
        try{Network.Save("device",name);Network.Save("magic",enabled?"yes":"no");}
        catch{T("SampleName").Text="保存失败，请检查本机配置目录。";return;}
        ClosePane();
        if(reconnect)Disconnect(false);
        device=name;magic=enabled;
        if(reconnect&&Get<PasswordBox>("Pass").Password.Length>0)Connect();
        else Notify("已保存，连接游戏网络后生效。");
    }
    bool Unique(string host){
        if(group==null||!GameNames.Valid(host))return false;
        lock(group.Sync)return group.Peers.Values.Count(p=>p.Host==host)+(device==host?1:0)==1;
    }
    async void CopyName(Peer peer){
        if(resolving||local==null||group==null)return;
        if(!magic){NamePanel();return;}
        var session=group;
        string host=peer==null?device:peer.Host;
        string ip=peer==null?local:peer.Endpoint.Address.ToString();
        resolving=true;
        try{
            Notify("正在核对 MagicDNS 和游戏地址…");
            bool verified=Unique(host)&&await GameNames.Verify(host,ip);
            if(session!=group||quitting)return;
            if(peer!=null)lock(session.Sync){
                if(!session.Peers.TryGetValue(ip,out var current)||current!=peer||current.Host!=host||current.Seen==0){
                    Notify("好友状态已变化，请重试。");return;
                }
            }
            bool ok=verified&&Unique(host);
            string address=ok?GameNames.Domain(host):ip;
            Clipboard.SetText(address);
            Notify(ok?"已核对并复制 "+address:"域名尚未生效或有重名，已改为复制 IP "+ip+"。",7);
        }catch{Notify("复制失败，请稍后重试。");}
        finally{resolving=false;}
    }
}
#endif
}
