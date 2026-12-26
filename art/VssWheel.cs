using System;
using System.IO;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
public class VssArt{
 static Graphics g; static Pen ink;
 static PointF[] pts(params float[] a){
 var p=new PointF[a.Length/2];for(int i=0;i<p.Length;i++)p[i]=new PointF(a[2*i],a[2*i+1]);return p;
 }
 static void line(params float[] a){g.DrawLines(ink,pts(a));}
 static void dot(int x,int y,int r){g.FillEllipse(ink.Brush,x-r,y-r,2*r,2*r);}
 static void arrow(int x,int y){line(x-10,y+6,x,y-2,x+10,y+6);}
 static void mark(int i){
 switch(i){
 case 0: arrow(0,-15);arrow(0,-3);dot(0,14,4);break;
 case 1:arrow(-17,-13);arrow(17,-13);line(-17,-13,-17,1,-5,13);line(17,-13,17,1,5,13);break;
 case 2:line(-24,-9,-24,15,-9,15);line(24,-9,24,15,9,15);dot(0,-10,6);line(-10,7,-7,2,7,2,10,7);break;
 case 3:line(-16,-6,-16,-14,-8,-14);line(8,-14,16,-14,16,-6);line(-16,6,-16,14,-8,14);line(8,14,16,14,16,6);line(-4,-6,-4,6);line(4,-6,4,6);break;
 case 4:dot(0,1,5);line(-22,-9,-13,0,-22,9);line(22,-9,13,0,22,9);line(-7,-20,0,-13,7,-20);line(-7,20,0,13,7,20);break;
 case 5:g.DrawEllipse(ink,-17,-17,34,34);g.FillPolygon(ink.Brush,pts(10,-11,4,4,-10,11,-4,-4));break;
 case 6:line(-20,10,-20,-1,-14,-14,14,-14,20,-1,20,10,-20,10);line(-19,-2,19,-2);dot(-13,4,2);dot(13,4,2);line(-15,10,-15,15);line(15,10,15,15);break;
 case 8: case 9:
 line(-21,-10,20,-10,20,-2,-4,-2,-10,13,-20,13,-15,-2,-21,-2,-21,-10);
 line(-4,4,3,4,5,-2);
 if(i==9)line(-18,-18,18,18);break;
 case 7:line(-5,-17,5,-17,5,-5,17,-5,17,5,5,5,5,17,-5,17,-5,5,-17,5,-17,-5,-5,-5,-5,-17);break;
 }
 }
 public static void Main(string[] arg){
 var titles=new[]{"FOLLOW","SPREAD FOLLOW","SPREAD COVER","HOLD\nPOSITION","REGROUP","AUTO","ESCORT","REVIVE ALLY","ARMED","HIDE\nWEAPONS"};
 var angles=new[]{0,45,90,150,180,210,270,315,120,240};
 using(var font=new Font("Segoe UI",14,FontStyle.Bold,GraphicsUnit.Pixel))
 using(var small=new Font("Segoe UI",12,FontStyle.Bold,GraphicsUnit.Pixel))
 using(var fmt=new StringFormat(){Alignment=StringAlignment.Center,LineAlignment=StringAlignment.Center})
 for(int active=-1;active<10;active++){
 using(var bmp=new Bitmap(990,990))
 using(g=Graphics.FromImage(bmp)){
 g.SmoothingMode=SmoothingMode.AntiAlias;g.TextRenderingHint=System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
 g.ScaleTransform(1.5f,1.5f);g.TranslateTransform(330,330);
 using(var center=new SolidBrush(Color.FromArgb(231,12,17,25)))g.FillEllipse(center,-145,-145,290,290);
 using(var rim=new Pen(Color.FromArgb(180,220,167,82),1.5f))g.DrawEllipse(rim,-141,-141,282,282);
 for(int i=0;i<10;i++){
 float a=angles[i]-90;
 float l=180,rgt=180;
 foreach(int angle in angles){int delta=(angle-angles[i]+360)%360;if(delta!=0){l=Math.Min(l,(360-delta)*.5f);rgt=Math.Min(rgt,delta*.5f);}}double rad=a*Math.PI/180;
 bool on=i==active;
 using(var shape=new GraphicsPath())
 using(var b=new SolidBrush(on?Color.FromArgb(249,252,187,71):Color.FromArgb(221,19,25,34)))
 using(var edge=new Pen(on?Color.White:Color.FromArgb(155,205,211,221),on?4:1.25f)){
 int r=on?319:309;
 shape.AddArc(-r,-r,r*2,r*2,a-l+.5f,l+rgt-1);
 shape.AddArc(-151,-151,302,302,a+rgt-1,2-l-rgt);shape.CloseFigure();g.FillPath(b,shape);
 g.DrawArc(edge,-r,-r,r*2,r*2,a-l+.7f,l+rgt-1.4f);
 var state=g.Save();
 g.TranslateTransform((float)Math.Cos(rad)*233,(float)Math.Sin(rad)*233);
 using(ink=new Pen(on?Color.FromArgb(17,22,29):Color.WhiteSmoke,3.4f)){
 ink.LineJoin=LineJoin.Round;ink.StartCap=ink.EndCap=LineCap.Round;
 g.TranslateTransform(0,(i>=3 && i<=5 || i>=8)?-20:-11);mark(i);
 g.DrawString(titles[i],font,ink.Brush,0,40,fmt);
 }
 g.Restore(state);
 using(var num=new SolidBrush(on?Color.Black:Color.FromArgb(255,204,110)))g.DrawString(((i+1)%10).ToString(),small,num,(float)Math.Cos(rad)*291,(float)Math.Sin(rad)*291,fmt);
 }
 }
 bmp.Save(Path.Combine(arg[0],"wheel"+(active+1)+".png"),ImageFormat.Png);
 if(active==9 && arg.Length>1){
 using(var h1=new Font("Segoe UI",16,FontStyle.Bold,GraphicsUnit.Pixel))
 using(var h2=new Font("Segoe UI",26,FontStyle.Bold,GraphicsUnit.Pixel))
 using(var h3=new Font("Segoe UI",18,FontStyle.Regular,GraphicsUnit.Pixel)){
 g.DrawString("VSS Command Wheel",h1,Brushes.Goldenrod,0,-51,fmt);
 g.DrawString("All guards",h2,Brushes.White,0,-12,fmt);
 g.DrawString("Hide Weapons",h3,Brushes.Wheat,0,23,fmt);
 g.DrawString("X   Change guard",font,Brushes.LightGray,0,56,fmt);
 }
 bmp.Save(arg[1],ImageFormat.Png);
 }
 }
 }
 }
}
