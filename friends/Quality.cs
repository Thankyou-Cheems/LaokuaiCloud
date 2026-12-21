using System;
using System.Collections.Generic;
using System.Linq;

namespace Laokuai {
sealed class Quality {
    readonly Queue<int> window=new Queue<int>();
    int token;
    long sent=-1,received=-1;
    public int Samples=>window.Count;
    public int Loss=>Samples==0?-1:(int)Math.Round(window.Count(x=>x<0)*100d/Samples);
    public int Latency=>received<0?-1:(int)Math.Round(smooth);
    double smooth;
    public void Begin(int id,long now){
        if(sent>=0)Record(-1);
        sent=now;token=id;
    }
    public void Ack(int id,long now){
        if(sent<0||id!=token||now<sent)return;
        int elapsed=(int)(now-sent);sent=-1;
        smooth=received<0?elapsed:smooth*.72+elapsed*.28;
        received=now;Record(elapsed);
    }
    void Record(int value){window.Enqueue(value);if(Samples>20)window.Dequeue();}
    public string Describe(long now){
        if(received<0||now-received>3200)return Samples>=3?"无回包":"测速中";
        var rating=Latency>=180||Samples>=5&&Loss>=10?"较差":Latency>=90||Samples>=5&&Loss>0?"一般":"良好";
        return (Samples>=5?rating+"  ":"")+Latency+" ms"+(Samples>=5?"  丢包 "+Loss+"%":"");
    }
    public void Clear(){window.Clear();sent=received=-1;}
}
}
