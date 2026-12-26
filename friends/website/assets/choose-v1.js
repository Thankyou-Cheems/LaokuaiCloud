(() => {
  const main=document.querySelector('a.download'), second=document.querySelector('a.updates')
  const tip=document.querySelector('#choice')
  if(!main||!second||!tip||location.protocol!=='https:')return
  const a=new URL(main.href), b=new URL(second.href)
  const file=a.pathname.split('/').pop()
  if(a.origin!=='https://github.com'||!/^Laokuai-Friends-\d+-win-x64\.zip$/.test(file)||
     b.href!=='https://updates.ruikang.wang/laokuai/'+file)return
  let frozen=false
  for(const link of [main,second])for(const e of ['pointerdown','click','focus'])link.addEventListener(e,()=>{frozen=true})
  const controller=new AbortController()
  const timer=setTimeout(()=>controller.abort(),4500)
  const opt={credentials:'omit',cache:'no-store',referrerPolicy:'no-referrer',signal:controller.signal}
  tip.textContent='正在比较两个下载入口，可直接下载'
  const states=fetch('https://status.ruikang.wang/api/points',opt).then(r=>r.json()).then(v=>
    v.v===1&&Math.abs(Date.now()-v.ts*1000)<780000?v.checks:{}).catch(()=>({}))
  const test=async (url,key)=>{
    const r=await fetch(url,{...opt,method:'HEAD',mode:'no-cors',redirect:'follow'})
    if(r.type!=='opaque'&&!r.ok)throw Error()
    if((await Promise.race([states,new Promise(ok=>setTimeout(()=>ok({}),550))]))[key]===false)throw Error()
    return key
  }
  Promise.any([test(a.href,'github'),test(b.href,'cdn')]).then(key=>{
    if(frozen){tip.textContent='已保留原下载顺序';return}
    if(key==='cdn'){main.href=b.href;second.href=a.href}
    tip.textContent='已优先选择 '+(key==='cdn'?'Cloudflare':'GitHub')+'，下载慢时可用备用入口'
  },()=>{tip.textContent='未能确认线路，可手动选择主下载或备用下载'}).finally(()=>{
    clearTimeout(timer);controller.abort()
  })
})()
