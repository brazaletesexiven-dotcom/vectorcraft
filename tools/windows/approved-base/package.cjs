const fs=require('node:fs/promises');
const path=require('node:path');
const crypto=require('node:crypto');
const {createReadStream}=require('node:fs');
const src=path.resolve(__dirname,'../../..');
const cache=process.env.CARGO_TARGET_DIR||'C:/proyectos/vectorcraft-local-build';
const receiptPath=path.join(cache,'approved-build-receipt.json');
const cargoProfile=process.env.VC_BUILD_PROFILE||'release';
if(!['release','quick'].includes(cargoProfile))throw Error('Unsupported package profile.');
const target=path.join(cache,'x86_64-pc-windows-msvc',cargoProfile);
const dest=process.argv[2];
if(!dest||!path.isAbsolute(dest))throw Error('Provide a new absolute portable folder path.');
async function hash(file){const h=crypto.createHash('sha256');for await(const b of createReadStream(file))h.update(b);return h.digest('hex');}
async function fontId(file){
 let carry='', ids=new Set();
 for await(const b of createReadStream(file,{highWaterMark:1048576})){
  const s=carry+b.toString('latin1');
  for(const m of s.matchAll(/vectorcraft-font-folder-id:([0-9a-f]{16}):vectorcraft-packaged/g))ids.add(m[1]);
  carry=s.slice(-120);
 }
 if(ids.size!==1)throw Error('Expected exactly one packaged font identity in '+path.basename(file));
 return [...ids][0];
}
async function pe(file,subsystem){
 const f=await fs.open(file,'r');try{
 const b=Buffer.alloc(4096);await f.read(b,0,b.length,0);
 const p=b.readUInt32LE(60);
 if(b.toString('ascii',0,2)!=='MZ'||p+94>b.length||b.readUInt32LE(p)!==0x4550||b.readUInt16LE(p+4)!==0x8664||b.readUInt16LE(p+92)!==subsystem)throw Error('Unexpected x64 PE executable: '+file);
 }finally{await f.close();}
}
(async()=>{
 const receipt=JSON.parse(await fs.readFile(receiptPath,'utf8'));
 if((receipt.cargoProfile||'release')!==cargoProfile)throw Error('Package profile differs from the build receipt.');
 if(!/^[0-9a-f]{40}$/.test(receipt.source))throw Error('Invalid build receipt');
 if(!process.argv.includes('--verify-only')&&await fs.stat(dest).then(()=>true).catch(()=>false))throw Error('Output already exists: '+dest);
 const gui=path.join(target,'vectorcraft.exe'), cli=path.join(target,'vectorcraft-cli.exe');
 for(const [name,file] of [['vectorcraft.exe',gui],['vectorcraft-cli.exe',cli]])if(await hash(file)!==receipt.executables[name])throw Error('Binary differs from its build receipt: '+name);
 await pe(gui,2);await pe(cli,3);
 const id=await fontId(gui);
 if(await fontId(cli)!==id)throw Error('GUI/CLI fonts differ');
 let fontSource;
 const buildRoot=path.join(target,'build');
 const candidates=[];
 for(const e of await fs.readdir(buildRoot,{withFileTypes:true})){
  if(!e.isDirectory()||!e.name.startsWith('vectorcraft-text'))continue;
  const dir=path.join(buildRoot,e.name);
  candidates.push(path.join(dir,'out','font-folder'));
  for(const child of await fs.readdir(dir,{withFileTypes:true}))if(child.isDirectory()&&/^[0-9a-f]{16,}$/.test(child.name))candidates.push(path.join(dir,child.name,'out','font-folder'));
 }
 for(const candidate of candidates){
  let found;try{found=await fs.readFile(path.join(candidate,'id.txt'),'utf8');}catch(error){if(error.code!=='ENOENT')throw error;continue;}
  if(found.trim()===id){fontSource=candidate;break;}
 }
 if(!fontSource)throw Error('No generated font folder matches both binaries');
 if(process.argv.includes('--verify-only')){console.log(JSON.stringify({verified:true,source:receipt.source,fontSource,fontId:id}));return;}
 await fs.mkdir(dest);
 await fs.copyFile(gui,path.join(dest,'vectorcraft.exe'));
 await fs.copyFile(cli,path.join(dest,'vectorcraft-cli.exe'));
 await fs.cp(fontSource,path.join(dest,'fonts'),{recursive:true});
 await fs.writeFile(path.join(dest,'portable.txt'),'');
 const licenses=path.join(dest,'licenses');await fs.mkdir(licenses);
 const fontRoot=path.join(process.env.CRAFT_FONTS_DIR||'C:/proyectos/craft-fonts-v027','fonts');
 for(const entry of await fs.readdir(fontRoot,{withFileTypes:true})){if(!entry.isDirectory())continue;const ofl=path.join(fontRoot,entry.name,'OFL.txt');if(await fs.stat(ofl).then(s=>s.isFile()).catch(()=>false))await fs.copyFile(ofl,path.join(licenses,'OFL-'+entry.name+'.txt'));}
 for(const name of ['OFL-SourceSans3.txt','OFL-SourceSerif4.txt','OFL-Inter.txt','OFL-JetBrainsMono.txt'])await fs.copyFile(path.join(src,'assets','fonts',name),path.join(licenses,name));
 for(const n of ['LICENSE-MIT','LICENSE-APACHE','NOTICE','ASSETS.md'])await fs.copyFile(path.join(src,n),path.join(dest,n));
 await fs.writeFile(path.join(dest,'README.txt'),'VectorCraft 0.27.0 - experimental paper compatibility\r\n\r\nOpen vectorcraft.exe from this complete folder.\r\nCandidate based on the approved custom-paper baseline. See BUILD-INFO.txt and CHANGES.txt. This candidate needs operator validation before promotion.\r\nThe existing installation and printer driver were not replaced.\r\n');
 const lines=['Version: 0.27.0','Application source: '+receipt.source,'Shared print revision: '+receipt.shared,'Fonts revision: '+receipt.fonts,'Built at: '+receipt.builtAt,'Packaged at: '+new Date().toISOString(),'Build: local Windows x64 MSVC; '+receipt.profile,'Signing: unsigned','Tests: '+receipt.tests,'Physical printing: requires operator approval for this exact candidate','Font folder id: '+id,'Changes: see CHANGES.txt'];
 await fs.writeFile(path.join(dest,'CHANGES.txt'),require('node:child_process').execFileSync('git',['-C',src,'log','--format=%h %s','62ae2d9be1198511dc97a8a56fdcbc8c7c053d23..'+receipt.source],{encoding:'utf8',windowsHide:true})||'Approved custom-paper baseline; no later source commits.');
 await fs.writeFile(path.join(dest,'BUILD-INFO.txt'),lines.join('\r\n')+'\r\n');
 const sums=[];for(const name of ['vectorcraft.exe','vectorcraft-cli.exe'])sums.push((await hash(path.join(dest,name)))+'  '+name);
 await fs.writeFile(path.join(dest,'SHA256SUMS.txt'),sums.join('\r\n')+'\r\n');
 console.log(JSON.stringify({output:dest,fontId:id,sha256:sums}));
})().catch(e=>{console.error(e.message);process.exit(1)});
