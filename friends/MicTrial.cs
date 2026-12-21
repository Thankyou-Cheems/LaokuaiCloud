using System;
namespace Laokuai {
sealed class MicTrial:IDisposable {
    public readonly MicChain Filter;
    public const int Frames=250;
    readonly byte[] data=new byte[Frames*1920];
    readonly short[] pcm=new short[960];
    int count;
    bool closed;
    public volatile int Meter;
    public volatile bool Open,Failed;
    public MicTrial(MicOptions options){Filter=new MicChain(options);}
    public bool Capture(byte[] buffer,int length){
        lock(data){
            if(closed||count>=Frames)return false;
            if(length!=1920||buffer.Length<length){Failed=true;return false;}
            Buffer.BlockCopy(buffer,0,pcm,0,1920);
            Open=Filter.Process(pcm,out int meter);Meter=meter;
            if(Open)Buffer.BlockCopy(pcm,0,data,count*1920,1920);
            return ++count<Frames;
        }
    }
    public byte[] Finish(double volume){
        lock(data){
            if(closed||count==0||Failed)return null;
            var output=new byte[count*1920];
            for(int i=0;i<output.Length;i+=2){
                var sample=(short)Math.Max(-30000,Math.Min(30000,BitConverter.ToInt16(data,i)*volume));
                output[i]=(byte)sample;output[i+1]=(byte)(sample>>8);
            }
            return output;
        }
    }
    public void Dispose(){
        lock(data){closed=true;Filter.Dispose();Array.Clear(data,0,data.Length);Array.Clear(pcm,0,pcm.Length);}
    }
}
}
