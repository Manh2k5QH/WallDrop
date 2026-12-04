import {mkdir,copyFile} from 'node:fs/promises';
const out=new URL('./ui/',import.meta.url);await mkdir(out,{recursive:true});
for(const name of ['index.html','styles.css','app.js'])await copyFile(new URL('./frontend/'+name,import.meta.url),new URL(name,out));
