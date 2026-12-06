"""Generate an illustrative before/after GIF, not a native playback capture."""
from PIL import Image,ImageDraw,ImageFont,ImageFilter
import math,pathlib
out=pathlib.Path(__file__).parent
font=ImageFont.truetype('DejaVuSans-Bold.ttf',18)
small=ImageFont.truetype('DejaVuSans.ttf',12)
frames=[]
for i in range(36):
    im=Image.new('RGB',(760,390),(12,15,26)); d=ImageDraw.Draw(im)
    d.text((24,17),'WITHOUT GLOW',font=font,fill='white'); d.text((398,17),'WITH GLOW',font=font,fill='white')
    d.text((24,361),'Illustrative comparison • synthetic scenery, not a player recording',font=small,fill=(160,168,190))
    t=i*2*math.pi/36; sky1=(int(55+30*math.sin(t)),int(95+25*math.cos(t)),145); sky2=(230,int(140+35*math.sin(t)),115)
    pic=Image.new('RGB',(340,150)); pd=ImageDraw.Draw(pic)
    for y in range(150):
        k=y/149; c=tuple(int(a*(1-k)+b*k) for a,b in zip(sky1,sky2)); pd.line((0,y,339,y),fill=c)
    pd.ellipse((235,24,284,73),fill=(255,222,157)); pd.polygon([(0,108),(65,45),(132,104),(186,32),(270,111),(310,65),(340,108),(340,150),(0,150)],fill=(35,60,84)); pd.polygon([(0,132),(85,100),(160,137),(242,85),(340,125),(340,150),(0,150)],fill=(21,38,56))
    for x,glow in [(24,False),(398,True)]:
        panel=Image.new('RGB',(340,294),(0,0,0))
        if glow:
            pix=panel.load(); sm=pic.filter(ImageFilter.GaussianBlur(12))
            for y in range(294):
                if 72<=y<222: continue
                source=0 if y<72 else 149; distance=71-y if y<72 else y-222; f=.60*(1-.8*distance/72)
                for xx in range(340): pix[xx,y]=tuple(int(v*f) for v in sm.getpixel((xx,source)))
        panel.paste(pic,(0,72)); im.paste(panel,(x,48)); d.rounded_rectangle((x-1,47,x+340,342),radius=4,outline=(62,70,91),width=2)
    frames.append(im)
frames[0].save(out/'preview.gif',save_all=True,append_images=frames[1:],duration=90,loop=0,optimize=True)
