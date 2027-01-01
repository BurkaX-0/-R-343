names={'apce':('Electric','APC thin electric (E)'),'apcsf':('SlowFly','APC Slow Flyer (SF)'),'apcsp':('ApcSport','APC Sport'),'apccf':('ApcCarbon','APC Carbon'),'apcff':None,'apc29ff':('ApcFree','APC Free Flight'),
'ance':('Aeronaut','Aeronaut Carbon Electric'),'grcp':('GraupnerCam','Graupner CAM'),'grcsp':('GraupnerSlim','Graupner CAM Slim'),'grsn':('GraupnerNylon','Graupner Super Nylon'),'gwsdd':('GwsDd','GWS Direct Drive'),'gwssf':('GwsSf','GWS Slow Flyer'),
'kavfk':('Kavon','Kavon'),'kyosho':('Kyosho','Kyosho'),'ma':('MasterAirscrew','Master Airscrew'),'mae':('MaElectric','Master Airscrew Electric'),'magf':('MaGf','Master Airscrew G/F'),'mas':('MaScimitar','Master Airscrew Scimitar'),'zin':('Zingali','Zingali')}
B=[];cur=None
for l in open(__import__('sys').argv[1]):
    k,_,r=l.strip().partition(' ')
    if k=='B': b,pd=r.split(); cur=dict(b=b,pd=pd,F=[]); B.append(cur)
    elif k in'CTM': cur[k]=r.split()
    else: cur['F'].append(r.split(' # ')[0].split())
B=[b for b in B if b['b']!='apcff']
order=['apce','apcsf','apcsp']; B.sort(key=lambda b:(order.index(b['b']) if b['b'] in order else 9,names[b['b']][0]))
fl=lambda v: repr(float(v))
pair=lambda v:'['+', '.join(f'({fl(a)}, {fl(b)})' for a,b in zip(v[::2],v[1::2]))+']'
o='''//! Pala aileleri: her ölçülmüş pervaneye uydurulmuş etkin kesit sabitleri.
//! examples/prop_fit.rs üretir (UIUC Propeller Database, Vol. 1–2); elle değiştirme.
//! Ham ölçüm içermez. Kesit sırası: cl0, cla, cl_max, cd0, cd2, cl_cd0, −re_exp, plate, re_cl.

pub(super) const RADII: [f64; 18] = [0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7, 0.75, 0.8, 0.85, 0.9, 0.95, 1.0];

pub(super) struct Blade {
    /// Ortalama hatve/çap; biçim bunun çevresinde doğrusal değişir
    pub pd0: f64,
    /// c/R: (değer, hatve/çap eğimi)
    pub chord: [(f64, f64); 18],
    /// β − atan(hatve/2πr) [°]: (değer, eğim)
    pub twist: [(f64, f64); 18],
    pub mean: [f64; 9],
    /// (çap [inç], hatve [inç], kesit)
    pub fits: &'static [(f64, f64, [f64; 9])],
}

/// Pala ailesi: kiriş ve kurma açısı biçimi + kalibre edilmiş kesitler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
'''
for b in B: o+=f"    {names[b['b']][0]},\n"
o+='''}

impl Family {
'''
o+=f"    pub const ALL: [Family; {len(B)}] = ["+', '.join('Family::'+names[b['b']][0] for b in B)+'];\n\n'
o+="    /// Proje dosyasındaki ad\n    pub fn key(self) -> &'static str {\n        match self {\n"
K={'apce':'electric','apcsf':'slowfly'}
for b in B: o+=f"            Family::{names[b['b']][0]} => \"{K.get(b['b'],b['b'])}\",\n"
o+="        }\n    }\n\n    pub(super) fn blade(self) -> &'static Blade {\n        &BLADES[self as usize]\n    }\n}\n\n"
o+=f"static BLADES: [Blade; {len(B)}] = [\n"
for b in B:
    o+=f"    // {names[b['b']][1]}\n    Blade {{\n        pd0: {fl(b['pd'])},\n        chord: {pair(b['C'])},\n        twist: {pair(b['T'])},\n        mean: [{', '.join(map(fl,b['M']))}],\n        fits: &[\n"
    for f in sorted(b['F'],key=lambda f:(float(f[0]),float(f[1]))): o+=f"            ({fl(f[0])}, {fl(f[1])}, [{', '.join(map(fl,f[2:]))}]),\n"
    o+="        ],\n    },\n"
o+="];\n"
print(o, end='')
