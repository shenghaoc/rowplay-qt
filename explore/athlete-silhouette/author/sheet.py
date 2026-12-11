# SPDX-License-Identifier: GPL-3.0-or-later
import sys
from PIL import Image
out=sys.argv[1]; ims=[Image.open(p).convert('RGB') for p in sys.argv[2:]]
w,h=ims[0].size; m=min(w,h)
c=[i.crop(((w-m)//2+80,(h-m)//2,(w+m)//2+80,(h+m)//2)).resize((800,800),Image.LANCZOS) for i in ims]
cols=2; rows=(len(c)+1)//2
s=Image.new('RGB',(cols*800,rows*800))
for k,i in enumerate(c): s.paste(i,((k%cols)*800,(k//cols)*800))
s.save(out)
