/* 支持拖动预览并按最近端点提交的iOS式开关；鼠标、键盘点击保持。 */
import {useRef,useState,type PointerEvent} from 'react';
export function TouchSwitch({value,disabled,label,onChange}:{value:boolean;disabled?:boolean;label:string;onChange:(value:boolean)=>void}){
 const [preview,setPreview]=useState<number|null>(null);
 const drag=useRef<{id:number;x:number;left:number;travel:number}|null>(null),suppress=useRef(false);
 const finish=(e:PointerEvent<HTMLButtonElement>,cancel=false)=>{
  const d=drag.current;if(!d || d.id!==e.pointerId)return;
  drag.current=null;suppress.current=true;
  const moved=Math.abs(e.clientX-d.x)>3;
  const next=moved?Math.max(0,Math.min(1,(e.clientX-d.left)/d.travel))>=.5:!value;
  setPreview(null);if(!cancel && next!==value)onChange(next);
 };
 return <button type="button" role="switch" className="ios-startup-switch" aria-label={label} aria-checked={value} disabled={disabled}
 onPointerDown={e=>{suppress.current=false;if(e.pointerType!=='touch' || disabled)return;drag.current={id:e.pointerId,x:e.clientX,left:e.currentTarget.getBoundingClientRect().left+15.5,travel:20};e.currentTarget.setPointerCapture(e.pointerId);setPreview(value?1:0);e.preventDefault()}}
 onPointerMove={e=>{const d=drag.current;if(d?.id===e.pointerId){setPreview(Math.max(0,Math.min(1,(e.clientX-d.left)/d.travel)));e.preventDefault()}}}
 onPointerUp={e=>finish(e)} onPointerCancel={e=>finish(e,true)}
 onClick={e=>{if(suppress.current && e.detail>0){suppress.current=false;return}onChange(!value)}}>
 <span style={preview===null?undefined:{transform:`translateX(${preview*20}px)`,transition:'none'}}/>
 </button>;
}
