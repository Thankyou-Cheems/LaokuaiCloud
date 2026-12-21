using System;
using System.Linq;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using NAudio.CoreAudioApi;
using NAudio.Wave;

namespace Laokuai {
sealed class AudioPort {
    public string Id,Name;
    public bool Input,Default;
    public int Number;
    public int CheckedNumber(){
        if(Endpoint(Input,Number)!=Id)throw new InvalidOperationException("设备已更换");
        return Number;
    }
    public static int Meter(double db)=>(int)Math.Max(0,Math.Min(100,(db+60)*100/60));
    public static AudioPort Resolve(IEnumerable<AudioPort> ports,bool input,string id)=>
        ports.FirstOrDefault(p=>p.Input==input&&(string.IsNullOrEmpty(id)?p.Default:p.Id==id));
    public static bool Same(AudioPort a,AudioPort b)=>a==b||a!=null&&b!=null&&a.Number==b.Number&&a.Id==b.Id&&a.Input==b.Input;
    [DllImport("winmm.dll")] static extern int waveInMessage(IntPtr device,uint msg,IntPtr data,IntPtr size);
    [DllImport("winmm.dll")] static extern int waveOutMessage(IntPtr device,uint msg,IntPtr data,IntPtr size);
    static string Endpoint(bool input,int n){
        var device=new IntPtr(n);
        int Query(uint msg,IntPtr data,int size)=>input?waveInMessage(device,msg,data,new IntPtr(size)):waveOutMessage(device,msg,data,new IntPtr(size));
        var length=Marshal.AllocHGlobal(4);
        try{
            if(Query(0x812,length,0)!=0)return null;
            int size=Marshal.ReadInt32(length);
            if(size<4||size>65536||size%2!=0)return null;
            var value=Marshal.AllocHGlobal(size);
            try{return Query(0x811,value,size)==0?Marshal.PtrToStringUni(value,size/2).TrimEnd('\0'):null;}
            finally{Marshal.FreeHGlobal(value);}
        }finally{Marshal.FreeHGlobal(length);}
    }
    public static AudioPort[] Scan(){
        var ports=new List<AudioPort>();
        using(var api=new MMDeviceEnumerator()){
            foreach(bool input in new[]{true,false}){
                var flow=input?DataFlow.Capture:DataFlow.Render;
                string preferred=null;
                try{using(var dev=api.GetDefaultAudioEndpoint(flow,Role.Multimedia))preferred=dev.ID;}catch(COMException){}
                int count=input?WaveIn.DeviceCount:WaveOut.DeviceCount;
                for(int n=0;n<count;n++){
                    string id=Endpoint(input,n);
                    if(string.IsNullOrEmpty(id))continue;
                    try{
                        using(var dev=api.GetDevice(id))
                            ports.Add(new AudioPort{Input=input,Number=n,Name=dev.FriendlyName,Id=id,Default=string.Equals(id,preferred,StringComparison.OrdinalIgnoreCase)});
                    }catch(COMException){}
                }
            }
        }
        return ports.ToArray();
    }
}
}
