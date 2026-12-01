import os,sys
from PIL import Image
d='game/gfx/sprites'; fs=sorted(os.listdir(d)); ims=[Image.open(os.path.join(d,f)) for f in fs]
W=max(i.size[0] for i in ims); H=sum(i.size[1]+2 for i in ims)
out=Image.new('RGBA',(W,H),(10,12,34,255)); y=0
for im in ims: out.alpha_composite(im,(0,y)); y+=im.size[1]+2
out=out.resize((W*3,H*3),Image.NEAREST); out.save(sys.argv[1])
