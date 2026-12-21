using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Diagnostics;
using System.Net;
using System.Net.NetworkInformation;
using System.Security.Cryptography;
using System.Threading;
using System.Web.Script.Serialization;
using System.Collections.Generic;
using System.Text.RegularExpressions;
using System.Runtime.InteropServices;

namespace Laokuai {
public sealed class Route {
    public string ipv4, cost, hostname, lat_ms, loss_rate, id;
    public bool Local => cost=="Local";
    public bool Direct => cost=="p2p";
}

static class Network {
    public const string Group="lk-friends-v1", Prefix="10.203.217.", Adapter="Laokuai-Friends";
    public const int Port=39177;
    public static readonly string Home=AppDomain.CurrentDomain.BaseDirectory;
    public static readonly string Data=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"LaokuaiFriends");
    static string PathOf(string file)=>Path.Combine(Data,file);
    public static string Load(string file){
        try{return Encoding.UTF8.GetString(ProtectedData.Unprotect(File.ReadAllBytes(PathOf(file)),null,DataProtectionScope.CurrentUser));}
        catch{return "";}
    }
    public static void Save(string file,string text){
        Directory.CreateDirectory(Data);
        var temp=PathOf(file+".new");
        File.WriteAllBytes(temp,ProtectedData.Protect(Encoding.UTF8.GetBytes(text),null,DataProtectionScope.CurrentUser));
        if(File.Exists(PathOf(file)))File.Replace(temp,PathOf(file),null);else File.Move(temp,PathOf(file));
    }
    public static bool Valid(string key)=>Regex.IsMatch(key??"",@"\A[a-zA-Z0-9_-]{16,64}\z");
    public static bool Address(string ip)=>ip!=null&&ip.StartsWith(Prefix,StringComparison.Ordinal)&&IPAddress.TryParse(ip,out var a)&&a.ToString()==ip&&a.GetAddressBytes()[3]>0&&a.GetAddressBytes()[3]<255;
    public static bool OnAdapter(string ip)=>NetworkInterface.GetAllNetworkInterfaces().Any(n=>n.Name==Adapter&&n.OperationalStatus==OperationalStatus.Up&&n.GetIPProperties().UnicastAddresses.Any(a=>a.Address.ToString()==ip));
    static string Checked(string name,string hash){
        string file=Path.Combine(Home,name);
        using(var sha=SHA256.Create())using(var stream=File.OpenRead(file))
            if(BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","")!=hash)throw new InvalidDataException("请重新解压完整的唠蒯测试包");
        return file;
    }
    public static void Check(){
        Checked("easytier-core.exe","F0EBBA93149FAD5F520B9F35486F97459E5CBC949A70B9617B051E7E5260DAA9");
        Checked("easytier-cli.exe","F37C5232D00A06A261EAB22D048128F4F3300179EC37D5C7FDE311880345A85A");
        Checked("Packet.dll","C7C03A87EAC7243CCBE331554624B18803010B740E311FC8CFDDB573096EACAC");
        Checked("wintun.dll","E5DA8447DC2C320EDC0FC52FA01885C103DE8C118481F683643CACC3220DAFCE");
    }
    static ProcessStartInfo StartInfo(string file,string args){
        var start=new ProcessStartInfo(Path.Combine(Home,file),args){UseShellExecute=false,WorkingDirectory=Home,CreateNoWindow=true};
        foreach(string name in start.EnvironmentVariables.Keys.Cast<string>().ToList())
            if(name.StartsWith("ET_",StringComparison.OrdinalIgnoreCase))start.EnvironmentVariables.Remove(name);
        return start;
    }
    public static Route[] Read(int port){
        var si=StartInfo("easytier-cli.exe","-p 127.0.0.1:"+port+" -o json peer");
        si.RedirectStandardOutput=true;si.StandardOutputEncoding=Encoding.UTF8;
        using(var p=Process.Start(si)){
            var json=p.StandardOutput.ReadToEndAsync();
            if(!p.WaitForExit(2600)){p.Kill();throw new TimeoutException();}
            if(p.ExitCode!=0||!json.Wait(800))throw new IOException();
            return new JavaScriptSerializer().Deserialize<Route[]>(json.Result);
        }
    }
    public static Process Launch(int rpc,bool discovery,string host,bool magic){
        if(!GameNames.Valid(host))throw new InvalidDataException("请检查联机设备名。");
        return Process.Start(new ProcessStartInfo(Process.GetCurrentProcess().MainModule.FileName,
            "--lan "+Process.GetCurrentProcess().Id+" "+rpc+" "+(discovery?"broadcast":"standard")+" "+host+" "+(magic?"dns":"ip")){UseShellExecute=true,Verb="runas",WindowStyle=ProcessWindowStyle.Hidden});
    }
    public static string GameOptions(bool discovery){
        return "--default-protocol udp --listeners udp://0.0.0.0:0 --lazy-p2p false --disable-relay-data true --private-mode true"+
            (discovery?" --enable-udp-broadcast-relay true":"");
    }
    [DllImport("kernel32.dll")]static extern bool AttachConsole(int id);
    [DllImport("kernel32.dll")]static extern bool FreeConsole();
    [DllImport("kernel32.dll")]static extern uint GetConsoleProcessList(int[] ids,int length);
    [DllImport("kernel32.dll")]static extern bool SetConsoleCtrlHandler(IntPtr handler,bool ignore);
    [DllImport("kernel32.dll")]static extern bool GenerateConsoleCtrlEvent(uint ctrl,uint group);
    static bool StopCore(Process child){
        if(child.HasExited)return true;
        if(!AttachConsole(child.Id))return false;
        try{
            var ids=new int[3];
            if(GetConsoleProcessList(ids,ids.Length)!=2||!ids.Contains(child.Id)||!ids.Contains(Process.GetCurrentProcess().Id))return false;
            return SetConsoleCtrlHandler(IntPtr.Zero,true)&&GenerateConsoleCtrlEvent(0,0)&&child.WaitForExit(7000);
        }finally{FreeConsole();}
    }
    public static int RunHelper(int parentId,int rpc,bool discovery,string host,bool magic){
        if(!GameNames.Valid(host))return 16;
        if(rpc<24000||rpc>27999)return 12;
        using(var parent=Process.GetProcessById(parentId)){
            if(!string.Equals(parent.MainModule.FileName,Process.GetCurrentProcess().MainModule.FileName,StringComparison.OrdinalIgnoreCase))return 13;
            var key=Load("group"); if(!Valid(key))return 14;
            Check();
            var args="--network-name "+Group+" --secure-mode true "+GameNames.Options(host,magic)+
                " --instance-name LK-"+rpc+" --rpc-portal 127.0.0.1:"+rpc+
                " --dev-name "+Adapter+" --dhcp 10.203.217.0/24 "+GameOptions(discovery)+
                " --peers udp://124.221.119.113:3478 tcp://124.221.119.113:11015 --console-log-level error";
            var start=StartInfo("easytier-core.exe",args);
            start.EnvironmentVariables["ET_NETWORK_SECRET"]=key;
            var stop=PathOf("stop."+rpc);
            using(var et=Process.Start(start)){
                try{
                    while(!et.WaitForExit(450)&&!parent.HasExited&&!File.Exists(stop)){}
                }finally{
                    if(!StopCore(et)&&!et.HasExited){et.Kill();et.WaitForExit(2500);}
                    if(et.HasExited)CleanupRules(start.FileName);
                }
                return parent.HasExited||File.Exists(stop)?0:15;
            }
        }
    }
    static void CleanupRules(string executable){
        try{
            dynamic policy=Activator.CreateInstance(Type.GetTypeFromProgID("HNetCfg.FwPolicy2"));
            foreach(string direction in new[]{"Inbound","Outbound"}){
                foreach(string protocol in new[]{"TCP","UDP","ICMP","ALL"}){
                    string rule="EasyTier "+Adapter+" - "+protocol+" Protocol ("+direction+")";
                    try{policy.Rules.Remove(rule);}catch(COMException){}
                }
                try{policy.Rules.Remove("EasyTier "+executable+" ("+direction+")");}catch(COMException){}
            }
        }catch(COMException){}
    }
    public static int ChoosePort(){
        var ports=IPGlobalProperties.GetIPGlobalProperties().GetActiveTcpListeners().Select(ep=>ep.Port).ToArray();
        var random=new Random();
        for(int i=0;i<128;i++){
            int p=random.Next(24000,28000);
            if(!ports.Contains(p)&&!File.Exists(PathOf("stop."+p)))return p;
        }
        throw new IOException();
    }
    public static void Stop(int rpc,Process host){
        if(host==null)return;
        if(!host.HasExited){File.WriteAllText(PathOf("stop."+rpc),"stop");if(!host.WaitForExit(11000))return;}
        File.Delete(PathOf("stop."+rpc));host.Dispose();
    }
}
}
