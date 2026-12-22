using System;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Net;
using System.Security.Cryptography;
using System.Threading.Tasks;
using System.Windows;
using Microsoft.Win32;

namespace Laokuai {
static class Runtime {
    const string Archive="easytier-windows-x86_64-v2.7.1.zip";
    const string Url="https://github.com/EasyTier/EasyTier/releases/download/v2.7.1/"+Archive;
    const string Hash="6279CE18906F345345780B2F0C507125FCAE861A54C45CC62EFE58D5312DE46B";
    public static void Install(string path){
        using(var stream=File.OpenRead(path)){
            using(var sha=SHA256.Create())
                if(BitConverter.ToString(sha.ComputeHash(stream)).Replace("-","")!=Hash)
                    throw new InvalidDataException("EasyTier 压缩包校验失败，请选择官方 Windows x86_64 2.7.1 版。");
            stream.Position=0;
            using(var zip=new ZipArchive(stream,ZipArchiveMode.Read)){
                foreach(var name in new[]{"wintun.dll","Packet.dll","easytier-cli.exe","easytier-core.exe"}){
                    var entry=zip.Entries.Single(e=>e.Name==name);
                    using(var input=entry.Open())using(var output=File.Create(Path.Combine(Network.Home,name)))input.CopyTo(output);
                }
            }
        }
        Network.Check();
    }
    public static async Task<bool> Ensure(Window owner,Action<string> progress){
        try{Network.Check();return true;}catch(IOException){}catch(InvalidDataException){}
        var choice=MessageBox.Show(owner,"联机需要 EasyTier 2.7.1。是否从 GitHub 官方发布页下载并校验 Windows 运行文件（约 41 MB）？\n\n选“否”可使用已下载的 "+Archive+"。","准备游戏网络",MessageBoxButton.YesNoCancel);
        if(choice==MessageBoxResult.Cancel)return false;
        if(choice==MessageBoxResult.Yes){
            progress("正在从 GitHub 获取 EasyTier 2.7.1…");
            string temp=Path.GetTempFileName();
            try{
                using(var client=new WebClient()){
                    if(owner==null)client.DownloadFile(new Uri(Url),temp);
                    else await client.DownloadFileTaskAsync(new Uri(Url),temp);
                }
                await Task.Run(()=>Install(temp));return true;
            }catch(WebException){
                if(owner!=null&&!owner.IsVisible)return false;
                MessageBox.Show(owner,"无法下载，请选择已保存的官方压缩包。","下载未完成");
            }finally{File.Delete(temp);}
        }
        var picker=new OpenFileDialog{Title="选择 EasyTier 2.7.1 官方 Windows x86_64 压缩包",Filter="EasyTier|*.zip",FileName=Archive};
        if(picker.ShowDialog(owner)!=true)return false;
        await Task.Run(()=>Install(picker.FileName));return true;
    }
}
}
