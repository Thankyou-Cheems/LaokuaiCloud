using System;
using System.Runtime.InteropServices;

namespace Laokuai {
sealed class MicOptions {
    public volatile bool Noise=true,Echo=true;
    public volatile int Threshold=-47;
}
sealed class MicChain:IDisposable {
    const string Lib="LaokuaiDSP.dll";
    [DllImport(Lib)] static extern IntPtr speex_echo_state_init(int frame,int filter);
    [DllImport(Lib)] static extern void speex_echo_state_destroy(IntPtr state);
    [DllImport(Lib)] static extern int speex_echo_ctl(IntPtr state,int key,ref int value);
    [DllImport(Lib)] static extern void speex_echo_playback(IntPtr state,short[] audio);
    [DllImport(Lib)] static extern void speex_echo_capture(IntPtr state,short[] audio,[Out] short[] result);
    [DllImport(Lib)] static extern IntPtr speex_preprocess_state_init(int frame,int rate);
    [DllImport(Lib)] static extern void speex_preprocess_state_destroy(IntPtr state);
    [DllImport(Lib)] static extern int speex_preprocess_ctl(IntPtr state,int key,ref int value);
    [DllImport(Lib,EntryPoint="speex_preprocess_ctl")] static extern int LinkEcho(IntPtr state,int key,IntPtr echo);
    [DllImport(Lib)] static extern int speex_preprocess_run(IntPtr state,[In,Out] short[] audio);
    readonly object sync=new object();
    readonly short[] clean=new short[960];
    readonly MicOptions options;
    IntPtr echo,noise;
    bool closed,hasNoise,hasEcho;
    int hang;
    public MicChain(MicOptions settings){options=settings;}
    void Reset(){
        if(noise!=IntPtr.Zero){speex_preprocess_state_destroy(noise);noise=IntPtr.Zero;}
        if(echo!=IntPtr.Zero){speex_echo_state_destroy(echo);echo=IntPtr.Zero;}
        hang=0;
    }
    void Configure(bool denoise,bool cancel){
        Reset();
        int rate=48000,enabled=1,reduction=-18;
        if(cancel){
            echo=speex_echo_state_init(960,9600);
            if(echo==IntPtr.Zero||speex_echo_ctl(echo,24,ref rate)!=0)throw new InvalidOperationException("Echo setup");
        }
        if(denoise){
            noise=speex_preprocess_state_init(960,rate);
            if(noise==IntPtr.Zero||speex_preprocess_ctl(noise,0,ref enabled)!=0||speex_preprocess_ctl(noise,18,ref reduction)!=0||
                cancel&&LinkEcho(noise,24,echo)!=0)throw new InvalidOperationException("Noise setup");
        }
        hasEcho=cancel;hasNoise=denoise;
    }
    public void Reference(short[] frame){
        if(frame.Length!=960)throw new ArgumentException();
        lock(sync)if(echo!=IntPtr.Zero)speex_echo_playback(echo,frame);
    }
    public bool Process(short[] frame,out int meter){
        if(frame.Length!=960)throw new ArgumentException();
        lock(sync){
            meter=0;if(closed)return false;
            bool denoise=options.Noise,cancel=options.Echo;
            if(denoise!=hasNoise||cancel!=hasEcho)Configure(denoise,cancel);
            if(cancel){
                speex_echo_capture(echo,frame,clean);
                Array.Copy(clean,frame,960);
            }
            if(denoise)speex_preprocess_run(noise,frame);
            double db=Level.Rms(frame);
            meter=AudioPort.Meter(db);
            if(db>options.Threshold)hang=13;
            if(hang==0)return false;
            hang--;return true;
        }
    }
    public void Dispose(){lock(sync){closed=true;Reset();}}
}
}
