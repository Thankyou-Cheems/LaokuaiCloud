using System;
using System.Collections.Generic;
using System.Linq;

namespace Laokuai {
static class AudioChecks {
    public static void Run(List<string> report){
        var settings=new MicOptions{Echo=false,Noise=false};
        var cues=new HashSet<string>();
        foreach(Cue cue in Enum.GetValues(typeof(Cue))){
            var audio=Desktop.Chime(cue,.75);
            if(audio.Max()<1000||audio.Length>12000||!cues.Add(string.Join(",",audio.Where((x,i)=>i%137==0))))throw new Exception("Cue "+cue);
        }
        using(var trial=new MicTrial(settings)){
            var audio=Enumerable.Range(0,960).Select(i=>(short)(3000*Math.Sin(i*.12))).ToArray();
            var block=new byte[1920];Buffer.BlockCopy(audio,0,block,0,1920);
            for(int i=0;i<250;i++)
                if(trial.Capture(block,1920)!=(i<249))throw new Exception("Trial duration");
            var playback=trial.Finish(.5);
            if(playback.Length!=480000||BitConverter.ToInt16(playback,20)!=audio[10]/2)throw new Exception("Trial gain");
            trial.Dispose();
            if(trial.Finish(1)!=null||trial.Capture(block,1920))throw new Exception("Trial after dispose");
        }
        report.Add("Eight cues, 5 s memory-only trial, playback volume and cancellation passed");
        var frame=new short[960];
        var random=new Random(21);
        using(var mic=new MicChain(settings)){
            for(int i=0;i<960;i++)frame[i]=(short)(300*Math.Sin(i*.09));
            var original=frame.ToArray();
            settings.Threshold=-35;
            if(mic.Process(frame,out int meter)||meter==0||!frame.SequenceEqual(original))throw new Exception("Gate or bypass");
            settings.Threshold=-55;
            if(!mic.Process(frame,out meter))throw new Exception("Sensitivity");
            Array.Clear(frame,0,960);
            for(int i=0;i<14;i++)mic.Process(frame,out meter);
            if(mic.Process(frame,out meter))throw new Exception("Gate release");
            settings.Noise=true;
            double reduction=0;
            for(int t=0;t<250;t++){
                for(int i=0;i<960;i++)frame[i]=(short)random.Next(-480,481);
                double before=Level.Rms(frame);
                mic.Process(frame,out meter);
                if(t>=200)reduction+=(before-Level.Rms(frame))/50;
            }
            report.Add("Steady noise reduction "+reduction.ToString("F1")+" dB");
            if(reduction<5)throw new Exception(report.Last());
            settings.Noise=false;settings.Echo=true;
            var history=new Queue<short[]>();
            double attenuation=0,voice=0;
            for(int t=0;t<450;t++){
                var source=new short[960];
                for(int i=0;i<960;i++)source[i]=(short)random.Next(-7000,7001);
                history.Enqueue(source);
                var delayed=history.Count>5?history.Dequeue():new short[960];
                for(int i=0;i<960;i++)frame[i]=(short)(delayed[i]*.4+(t>=400?2800*Math.Sin(i*Math.PI/80):0));
                mic.Reference(source);
                double input=Level.Rms(frame);
                mic.Process(frame,out meter);
                if(t>=300&&t<400)attenuation+=(input-Level.Rms(frame))/100;
                if(t>=410)voice+=Level.Rms(frame)/40;
            }
            report.Add("100 ms simulated echo reduction "+attenuation.ToString("F1")+" dB, local tone "+voice.ToString("F1")+" dBFS");
            if(attenuation<8||voice< -34)throw new Exception(report.Last());
            settings.Noise=true;
            for(int i=0;i<100;i++){
                for(int j=0;j<960;j++)frame[j]=(short)(2500*Math.Sin(j*.077));
                mic.Reference(new short[960]);mic.Process(frame,out meter);
            }
            if(meter<10)throw new Exception("Combined filters suppressed local tone");
        }
    }
}
}
