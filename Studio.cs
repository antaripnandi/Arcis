using System;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Interop;
using System.Windows.Media.Imaging;
using System.Runtime.InteropServices;
using System.Windows.Markup;
using System.Diagnostics;
using System.Text;
using System.Globalization;
using System.Threading;
using Shape=System.Windows.Shapes.Path;

class Studio:Window {
 const string Shell=@"shell:AppsFolder\";
 static string root=Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA"),"Wheel");
 static string layout=Path.Combine(root,"layout.tsv");
 static string catalog=Path.Combine(root,"catalog.tsv");
 static readonly UTF8Encoding utf=new UTF8Encoding(false);
 static readonly string[] kinds={"app","group","open","recent","frequent","pins","settings","empty"};
 static readonly string[] labels={"Shortcut","Custom group","Open windows","Recent","Most used","Pinned","Settings","Empty"};
 static readonly string[] glyphs={"\ue8a5","\ue8b7","\ue737","\ue81c","\ue735","\ue718","\ue713","\ue710"};
 static readonly string[] systemPages={"Wi-Fi","Sound","Bluetooth","Display","Notifications","Personalization","Storage","Apps","Power","Windows Update"};
 static readonly string[] uris={"network-wifi","sound","bluetooth","display","notifications","personalization","storagesense","appsfeatures","powersleep","windowsupdate"};
 static readonly Dictionary<string,string> apps=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
 static readonly Dictionary<string,ImageSource> images=new Dictionary<string,ImageSource>();
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string cls,string title);
 [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] static extern bool DestroyIcon(IntPtr h);
 [DllImport("shell32.dll",CharSet=CharSet.Unicode)] static extern int SHParseDisplayName(string path,IntPtr bc,out IntPtr id,uint mask,IntPtr attrs);
 [DllImport("shell32.dll",CharSet=CharSet.Unicode)] static extern IntPtr SHGetFileInfo(IntPtr pidl,uint attr,IntPtr info,uint size,uint flags);
 static ImageSource AppIcon(string path){
    ImageSource icon;
    if(images.TryGetValue(path,out icon))return icon;
    IntPtr id=IntPtr.Zero,data=IntPtr.Zero,h=IntPtr.Zero;
    try{
        if(SHParseDisplayName(path,IntPtr.Zero,out id,0,IntPtr.Zero)!=0)return null;
        data=Marshal.AllocHGlobal(696);
        if(SHGetFileInfo(id,0,data,696,0x108)==IntPtr.Zero)return null;
        h=Marshal.ReadIntPtr(data);
        if(h==IntPtr.Zero)return null;
        icon=Imaging.CreateBitmapSourceFromHIcon(h,Int32Rect.Empty,BitmapSizeOptions.FromEmptyOptions());
        icon.Freeze();images[path]=icon;return icon;
    }catch(Exception){return null;}
    finally{if(h!=IntPtr.Zero)DestroyIcon(h);if(data!=IntPtr.Zero)Marshal.FreeHGlobal(data);if(id!=IntPtr.Zero)Marshal.FreeCoTaskMem(id);}
 }
 static void Write(string file,IEnumerable<string> rows){
    Directory.CreateDirectory(root);
    string tmp=file+"."+Guid.NewGuid().ToString("N")+".tmp";
    File.WriteAllLines(tmp,rows,utf);
    if(File.Exists(file))File.Replace(tmp,file,null);else File.Move(tmp,file);
 }
 static void Links(string dir,HashSet<string> seen){
    try{
        foreach(var path in Directory.GetFiles(dir,"*.lnk")){
            string name=Path.GetFileNameWithoutExtension(path);
            if(name.IndexOf("uninstall",StringComparison.OrdinalIgnoreCase)<0 && seen.Add(name))apps[path]=name;
        }
        foreach(var child in Directory.GetDirectories(dir))
            if((File.GetAttributes(child)&FileAttributes.ReparsePoint)==0)Links(child,seen);
    }catch(IOException){}catch(UnauthorizedAccessException){}
 }
 static void Shortcuts(){
    var seen=new HashSet<string>(apps.Values,StringComparer.OrdinalIgnoreCase);
    foreach(var folder in new[]{Environment.SpecialFolder.Programs,Environment.SpecialFolder.CommonPrograms}){
        string dir=Environment.GetFolderPath(folder);
        if(dir.Length>0)Links(dir,seen);
    }
 }
 static void Discover(){
    dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application"));
    dynamic folder=shell.NameSpace("shell:AppsFolder");
    var found=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
    foreach(dynamic item in folder.Items()){
        try{
            string name=item.Name,id=item.Path;
            if(String.IsNullOrWhiteSpace(id)||String.IsNullOrWhiteSpace(name)||name.Contains("\t")||id.Contains("\t"))continue;
            if(id.StartsWith("::"))continue;
            if(name.IndexOf("uninstall",StringComparison.OrdinalIgnoreCase)<0)found[Path.IsPathRooted(id)?id:Shell+id]=name;
        }catch(COMException){}
    }
    if(found.Count>0){
        Write(catalog,found.Select(k=>k.Value+"\t"+k.Key));
        apps.Clear();
        foreach(var kv in found)apps[kv.Key]=kv.Value;
    }
 }
 static string TargetName(string p){
    string n;
    if(apps.TryGetValue(p,out n))return n;
    if(p.StartsWith("ms-settings:"))return p.Substring(12);
    return Path.GetFileNameWithoutExtension(p);
 }
 class Slot{
    public int kind=7;
    public string title="";
    public List<string> targets=new List<string>();
    public string Caption{get{return title.Length>0?title:kind==0&&targets.Count>0?TargetName(targets[0]):labels[kind];}}
    public string Line{get{return kinds[kind]+"\t"+title+"\t"+String.Join("\t",targets);}}
 }
 Slot[] slots;
 int count,index,scale,opacity,iconSize,pop,speed,key,limit;
 bool motion,dirty;
 string accent;
 bool appearance;
 StackPanel inspector=new StackPanel();
 Canvas wheel=new Canvas{Width=440,Height=440};
 TextBlock status,position,segments,summary;
 Button back,forward;
 Stack<string[]> undo=new Stack<string[]>(),redo=new Stack<string[]>();
 static Brush BrushOf(string s){return (Brush)new BrushConverter().ConvertFromString(s);}
 static TextBlock Text(string s,double size=14,string color="#F7F6FC"){
    return new TextBlock{Text=s,Foreground=BrushOf(color),FontSize=size,VerticalAlignment=VerticalAlignment.Center,TextTrimming=TextTrimming.CharacterEllipsis};
 }
 static StackPanel Row(){return new StackPanel{Orientation=Orientation.Horizontal,VerticalAlignment=VerticalAlignment.Center};}
 static Button Btn(string s,Action action,bool active=false){
    var b=new Button{Content=s,Foreground=BrushOf(active?"#191624":"#EDECF4"),Background=BrushOf(active?"#C6B0FF":"#34343F"),Margin=new Thickness(0,0,6,0),Padding=new Thickness(13,8,13,8),MinHeight=34};
    b.Click+=(o,e)=>action();return b;
 }
 static void Add(Panel p,FrameworkElement e,double gap=0){
    if(gap>0)e.Margin=new Thickness(e.Margin.Left,gap,e.Margin.Right,e.Margin.Bottom);
    p.Children.Add(e);
 }
 static Grid Columns(double left){
    var g=new Grid();
    g.ColumnDefinitions.Add(new ColumnDefinition{Width=left>0?new GridLength(left):new GridLength(1,GridUnitType.Star)});
    g.ColumnDefinitions.Add(new ColumnDefinition{Width=left>0?new GridLength(1,GridUnitType.Star):GridLength.Auto});return g;
 }
 static void Right(Grid g,FrameworkElement e){Grid.SetColumn(e,1);g.Children.Add(e);}
 static TextBlock Heading(string s,double size=22){
    var t=Text(s,size);t.FontWeight=FontWeights.SemiBold;return t;
 }
 static TextBox Field(string value){
    return new TextBox{Text=value,Background=BrushOf("#17171E"),Foreground=Brushes.White,CaretBrush=Brushes.White,BorderBrush=BrushOf("#474651"),Padding=new Thickness(10,8,10,8),MaxLength=60};
 }
 static void Hint(Panel p,string s){var t=Text(s,13,"#BCBBC9");t.TextWrapping=TextWrapping.Wrap;t.LineHeight=20;Add(p,t,10);}
 static string Clean(string s){return s.Replace('\t',' ').Replace('\r',' ').Replace('\n',' ');}
 void Defaults(){
    count=8;scale=100;opacity=84;iconSize=45;motion=true;pop=14;speed=100;key=32;limit=6;accent="B59AF2";
    slots=Enumerable.Range(0,12).Select(i=>new Slot()).ToArray();
    slots[2].kind=6;slots[5].kind=4;slots[6].kind=2;slots[7].kind=3;
    var pins=new string[8];var state=Path.Combine(root,"state.tsv");
    if(File.Exists(state))foreach(var row in File.ReadAllLines(state)){
        string[] v=row.Split('\t');int n;
        if(v.Length==2&&Int32.TryParse(v[1].Split(' ')[0],out n)&&n>=0&&n<8&&v[0].Length>0)pins[n]=v[0];
    }
    int k=0;
    foreach(int i in new[]{0,1,3,4}){
        int n=new[]{0,1,2,5}[k++];
        string target=pins[n];
        if(target!=null){slots[i].kind=0;slots[i].targets.Add(target);}
    }
 }
 string[] Lines(){
    return new[]{String.Join("\t","wheel1",count,scale,accent,opacity,iconSize,motion?1:0,pop,speed,key,limit)}
        .Concat(slots.Select(s=>s.Line)).ToArray();
 }
 void Read(string[] rows){
    string[] h=rows[0].Split('\t');
    if(h[0]!="wheel1"||rows.Length!=13||h.Length!=11)throw new InvalidDataException("Unsupported layout.");
    count=int.Parse(h[1]);scale=int.Parse(h[2]);accent=h[3];opacity=int.Parse(h[4]);iconSize=int.Parse(h[5]);
    motion=h[6]=="1";pop=int.Parse(h[7]);speed=int.Parse(h[8]);key=int.Parse(h[9]);limit=int.Parse(h[10]);
    if(count<4||count>12||accent.Length!=6||scale<65||scale>130||limit<3||limit>6||iconSize<28||iconSize>54||opacity<35||opacity>100||pop<0||pop>18||speed<50||speed>175||(key!=32&&(key<65||key>90)))throw new InvalidDataException("Invalid layout.");
    BrushOf("#"+accent);
    for(int i=0;i<12;i++){
        string[] f=rows[i+1].Split('\t');
        int kind=Array.IndexOf(kinds,f[0]);if(kind<0)throw new InvalidDataException();
        slots[i]=new Slot{kind=kind,title=f[1],targets=f.Skip(2).Where(p=>p!="").ToList()};
    }
    index=Math.Min(index,count-1);
 }
 void Change(Action a){
    undo.Push(Lines());redo.Clear();a();dirty=true;Refresh();
 }
 void Undo(bool reverse){
    var source=reverse?redo:undo;var dest=reverse?undo:redo;
    if(source.Count==0)return;dest.Push(Lines());Read(source.Pop());dirty=true;Refresh();
 }
 void Apply(){
    for(int i=0;i<count;i++){
        if((slots[i].kind==0||slots[i].kind==1)&&slots[i].targets.Count==0){
            index=i;appearance=false;Refresh();status.Text="Choose a target for position "+(i+1)+" or set it to Empty.";return;
        }
    }
    try{
        Write(layout,Lines());
        IntPtr h=FindWindow("WheelLauncher","Wheel");
        if(h!=IntPtr.Zero)PostMessage(h,0x8000+40,IntPtr.Zero,IntPtr.Zero);
        else Process.Start(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"Wheel.exe"));
        dirty=false;status.Text="Saved   ·   Ctrl + Shift + "+(key==32?"Space":((char)key).ToString());
    }catch(Exception ex){MessageBox.Show(ex.Message,"Wheel Studio");}
 }
 static Point Pt(double r,double a){a*=Math.PI/180;return new Point(220+Math.Sin(a)*r,220-Math.Cos(a)*r);}
 static void Place(Canvas c,FrameworkElement e,Point p,double w,double h){
    Canvas.SetLeft(e,p.X-w/2);Canvas.SetTop(e,p.Y-h/2);
    e.Width=w;e.Height=h;c.Children.Add(e);
 }
 void Preview(){
    wheel.Children.Clear();segments.Text=count+" slots";
    double step=360.0/count;
    var select=slots[index];
    for(int j=0;j<count;j++){
        int i=j;var s=slots[i];double a=i*step;
        double radius=i==index?191:187;
        double small=78;
        var color=BrushOf(i==index?"#"+accent:s.kind==7?"#27272F":"#3B3B48");
        var fig=new PathFigure{StartPoint=Pt(radius,a-step/2),IsClosed=true};
        fig.Segments.Add(new ArcSegment(Pt(radius,a+step/2),new Size(radius,radius),0,false,SweepDirection.Clockwise,true));
        fig.Segments.Add(new LineSegment(Pt(small,a+step/2),true));
        fig.Segments.Add(new ArcSegment(Pt(small,a-step/2),new Size(small,small),0,false,SweepDirection.Counterclockwise,true));
        var path=new Shape{Data=new PathGeometry(new[]{fig}),Stroke=BrushOf("#191920"),StrokeThickness=5,StrokeLineJoin=PenLineJoin.Round,Fill=color,Cursor=Cursors.Hand,ToolTip=(i+1)+"   "+s.Caption,Focusable=true};
        path.Opacity=i==index?1:opacity/100.0;
        System.Windows.Automation.AutomationProperties.SetName(path,s.Caption);
        path.MouseEnter+=(o,e)=>path.Opacity=1;
        path.MouseLeave+=(o,e)=>path.Opacity=i==index?1:opacity/100.0;
        path.MouseLeftButtonDown+=(o,e)=>{index=i;appearance=false;Refresh();};
        path.KeyDown+=(o,e)=>{if(e.Key==Key.Enter){index=i;appearance=false;Refresh();}};
        wheel.Children.Add(path);
        ImageSource ico=s.kind==0&&s.targets.Count>0?AppIcon(s.targets[0]):null;
        Point p=Pt(132,a);
        if(ico!=null){
            var pic=new Image{Source=ico,IsHitTestVisible=false};
            Place(wheel,pic,p,iconSize*.91,iconSize*.91);
        }else{
            var g=Text(glyphs[s.kind],29,i==index?"#191920":"#ECEBF7");
            g.FontFamily=new FontFamily("Segoe MDL2 Assets");g.TextAlignment=TextAlignment.Center;g.IsHitTestVisible=false;
            Place(wheel,g,p,52,32);
        }
        if(s.kind>0&&s.kind<7){
            var dots=Text("• • •",9,i==index?"#191920":"#D3CFE7");dots.TextAlignment=TextAlignment.Center;dots.IsHitTestVisible=false;dots.RenderTransformOrigin=new Point(.5,.5);dots.RenderTransform=new RotateTransform(a);
            Place(wheel,dots,Pt(167,a),40,14);
        }
    }
    var title=Heading(select.Caption,15);title.TextTrimming=TextTrimming.CharacterEllipsis;title.ToolTip=select.Caption;title.TextAlignment=TextAlignment.Center;
    Place(wheel,title,new Point(220,214),130,23);
    var tag=Text("Position "+(index+1),12,"#A5A4B5");tag.TextAlignment=TextAlignment.Center;
    Place(wheel,tag,new Point(220,237),115,20);
    wheel.RenderTransformOrigin=new Point(.5,.5);
    double zoom=.74+scale*.0026;
    wheel.RenderTransform=new ScaleTransform(zoom,zoom);
    summary.Text=dirty?"Unsaved changes":"";
    back.IsEnabled=undo.Count>0;forward.IsEnabled=redo.Count>0;
 }
 void Move(int delta){
    Change(()=>{int j=(index+count+delta)%count;Slot s=slots[index];slots[index]=slots[j];slots[j]=s;index=j;});
 }
 void Assign(string path){
    var s=slots[index];
    if(s.kind==1&&s.targets.Contains(path))return;
    if(s.kind==1&&s.targets.Count>=60){status.Text="Group limit reached (60 items).";return;}
    Change(()=>{if(s.kind!=1){s.kind=0;s.targets.Clear();}s.targets.Add(path);});
 }
 void ChooseFile(){
    var dlg=new Microsoft.Win32.OpenFileDialog{Title="Choose a program, shortcut or document",DereferenceLinks=false,Filter="Programs and shortcuts|*.exe;*.lnk|All files|*.*"};
    if(dlg.ShowDialog(this)==true)Assign(dlg.FileName);
 }
 void ChooseFolder(){
    using(var dlg=new System.Windows.Forms.FolderBrowserDialog()){
        if(dlg.ShowDialog()==System.Windows.Forms.DialogResult.OK)Assign(dlg.SelectedPath);
    }
 }
 void Target(Panel p,string path,int i){
    var row=Columns(0);var s=slots[index];
    var n=Text(TargetName(path),14);n.ToolTip=path;Add(row,n);
    var actions=Row();
    if(s.kind==1){
        if(i>0)Add(actions,Btn("↑",()=>Change(()=>s.targets.Reverse(i-1,2))));
        if(i+1<s.targets.Count)Add(actions,Btn("↓",()=>Change(()=>s.targets.Reverse(i,2))));
    }
    Add(actions,Btn("Remove",()=>Change(()=>s.targets.RemoveAt(i))));
    Right(row,actions);Add(p,row,6);
 }
 void Picker(){
    var s=slots[index];
    var row=Row();Add(row,Btn("Browse files",ChooseFile));Add(row,Btn("Folder",ChooseFolder));
    Add(row,Btn("Refresh apps",()=>{try{Discover();Shortcuts();for(int i=0;i<uris.Length;i++)apps["ms-settings:"+uris[i]]=systemPages[i]+" settings";Refresh();}catch(Exception e){status.Text=e.Message;}}));
    Add(inspector,row,12);
    if(s.targets.Count>0){
        var targets=new StackPanel();
        for(int i=0;i<s.targets.Count;i++)Target(targets,s.targets[i],i);
        Add(inspector,new ScrollViewer{Content=targets,MaxHeight=128,VerticalScrollBarVisibility=ScrollBarVisibility.Auto},5);
    }
    Add(inspector,Heading(s.kind==1?"Search to add a shortcut":"Search apps and settings",15),18);
    var search=Field("");search.ToolTip="Search apps and Windows settings";
    var box=new ListBox{Background=BrushOf("#22222C"),Foreground=Brushes.White,BorderThickness=new Thickness(0),Height=184};
    ScrollViewer.SetHorizontalScrollBarVisibility(box,ScrollBarVisibility.Disabled);
    Action fill=()=>{
        box.Items.Clear();
        foreach(var kv in apps.Where(x=>x.Value.IndexOf(search.Text,StringComparison.CurrentCultureIgnoreCase)>=0).OrderBy(x=>x.Value)){
            var item=new ListBoxItem{Content=kv.Value,Tag=kv.Key,ToolTip=kv.Key,Padding=new Thickness(10,6,8,6)};
            box.Items.Add(item);
        }
    };
    search.TextChanged+=(o,e)=>fill();
    search.KeyDown+=(o,e)=>{if(e.Key==Key.Enter&&box.Items.Count>0)Assign((string)((ListBoxItem)box.Items[0]).Tag);};
    box.SelectionChanged+=(o,e)=>{var item=box.SelectedItem as ListBoxItem;if(item!=null)Assign((string)item.Tag);};
    fill();
    Add(inspector,search,8);Add(inspector,box,5);
    Hint(inspector,"Search "+apps.Count+" apps and Windows settings. Select a result to assign it.");
 }
 void Range(string caption,int value,int min,int max,string unit,Action<int> set){
    var row=Columns(0);var n=Text(value+unit,14,"#CAB4FF");Add(row,Text(caption));Right(row,n);Add(inspector,row,16);
    var slider=new Slider{Minimum=min,Maximum=max,Value=value,IsSnapToTickEnabled=true,TickFrequency=1,SmallChange=1,LargeChange=1};
    System.Windows.Automation.AutomationProperties.SetName(slider,caption);
    bool recorded=false;
    slider.ValueChanged+=(o,e)=>{if(!recorded){undo.Push(Lines());recorded=true;}redo.Clear();dirty=true;int v=(int)slider.Value;set(v);n.Text=v+unit;Preview();};
    slider.PreviewMouseDown+=(o,e)=>recorded=false;
    Add(inspector,slider,4);
 }
 void Options(){
    Add(inspector,Heading("Appearance & controls"));
    Add(inspector,Text("Selection color",14,"#BCBBC9"),18);
    var colors=Row();
    foreach(var hex in new[]{"B59AF2","8FBFFF","78E0BF","C0FC20","FFBF7A","FF98AC","F3F2F5"}){
        var b=Btn(accent==hex?"✓":" ",()=>Change(()=>accent=hex),true);b.Width=36;b.Padding=new Thickness(0);b.Background=BrushOf("#"+hex);b.ToolTip="#"+hex;Add(colors,b);
    }
    Add(colors,Btn("Custom",()=>{using(var d=new System.Windows.Forms.ColorDialog()){d.FullOpen=true;if(d.ShowDialog()==System.Windows.Forms.DialogResult.OK)Change(()=>accent=(d.Color.ToArgb()&0xffffff).ToString("X6"));}}));
    Add(inspector,colors,8);
    Range("Wheel size",scale,65,130,"%",v=>scale=v);
    Range("Segment opacity",opacity,35,100,"%",v=>opacity=v);
    Range("Main icons",iconSize,28,54," px",v=>iconSize=v);
    Range("Shortcuts per fan",limit,3,6,"",v=>limit=v);
    Range("Hover growth",pop,0,18," px",v=>pop=v);
    Range("Animation speed",speed,50,175,"%",v=>speed=v);
    var line=Row();Add(line,Btn(motion?"Motion on":"Motion off",()=>Change(()=>motion=!motion),motion));
    Add(line,Text("   Ctrl + Shift +   "));
    var keys=new ComboBox{Width=82,Height=32,VerticalContentAlignment=VerticalAlignment.Center};
    keys.Items.Add("Space");for(char c='A';c<='Z';c++)keys.Items.Add(c.ToString());
    keys.SelectedIndex=key==32?0:key-64;
    keys.SelectionChanged+=(o,e)=>Change(()=>key=keys.SelectedIndex==0?32:64+keys.SelectedIndex);
    Add(line,keys);Add(inspector,line,20);Hint(inspector,"Windows reduced motion takes priority. Apply to test hover and the shortcut.");
 }
 void Refresh(){
    inspector.Children.Clear();status.Text="";Preview();
    position.Text="Position "+(index+1)+" of "+count;
    var bar=Row();
    Add(bar,Btn("Layout",()=>{appearance=false;Refresh();},!appearance));
    Add(bar,Btn("Appearance",()=>{appearance=true;Refresh();},appearance));
    Add(inspector,bar);
    Add(inspector,new Border{Height=20});
    if(appearance){Options();return;}
    var s=slots[index];
    var h=Columns(0);Add(h,Heading("Position "+(index+1)));
    var order=Row();Add(order,Btn("← Move",()=>Move(-1)));Add(order,Btn("Move →",()=>Move(1)));Right(h,order);Add(inspector,h);
    var choices=new UniformGrid{Columns=3};
    for(int j=0;j<kinds.Length;j++){
        int i=j;
        var b=Btn(labels[j],()=>{
            if(i!=s.kind)Change(()=>{
                if(i!=1&&i!=0)s.targets.Clear();
                if(i==0&&s.targets.Count>1)s.targets.RemoveRange(1,s.targets.Count-1);
                s.kind=i;s.title="";
            });
        },s.kind==j);
        b.Padding=new Thickness(3,7,3,7);b.FontSize=13;Add(choices,b,6);
    }
    Add(inspector,choices,8);
    Add(inspector,Text("Display name",13,"#BCBBC9"),15);
    var name=Field(s.title);
    bool first=true;
    name.TextChanged+=(o,e)=>{if(first){undo.Push(Lines());first=false;}redo.Clear();s.title=Clean(name.Text);dirty=true;Preview();};
    Add(inspector,name,5);
    if(s.kind==0||s.kind==1||s.kind==7)Picker();
    else Hint(inspector,new[]{"","","Shows running windows, including minimized ones. Hover to expand and scroll for more.","Shows your latest launches from Wheel, newest first.","Ranks launches from Wheel, giving more weight to recent use.","Expands your existing eight pins. Right-click a result in Wheel to change a pin.","Opens a fan of Windows settings. Choose Custom group to pick individual settings and change their order.","Keeps this direction free. Selecting it opens the editor."}[s.kind]);
 }
 void Build(){
    Title="Wheel Studio";Width=1040;Height=Math.Min(800,SystemParameters.WorkArea.Height);MinWidth=920;MinHeight=Math.Min(635,SystemParameters.WorkArea.Height);
    WindowStartupLocation=WindowStartupLocation.CenterScreen;
    Background=BrushOf("#191920");FontFamily=new FontFamily("Segoe UI Variable Text, Segoe UI");FontSize=14;
    Resources.Add(typeof(Button),XamlReader.Parse(@"<Style xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' TargetType='Button'>
    <Setter Property='Cursor' Value='Hand'/><Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'>
    <Border Name='face' Background='{TemplateBinding Background}' Padding='{TemplateBinding Padding}' CornerRadius='7' BorderThickness='1' BorderBrush='Transparent'>
    <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border>
    <ControlTemplate.Triggers><Trigger Property='IsMouseOver' Value='True'><Setter TargetName='face' Property='BorderBrush' Value='#C9B5FF'/></Trigger>
    <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='face' Property='BorderBrush' Value='White'/></Trigger>
    <Trigger Property='IsPressed' Value='True'><Setter TargetName='face' Property='Opacity' Value='0.64'/></Trigger>
    <Trigger Property='IsEnabled' Value='False'><Setter TargetName='face' Property='Opacity' Value='0.36'/></Trigger></ControlTemplate.Triggers>
    </ControlTemplate></Setter.Value></Setter></Style>"));
    var dock=new DockPanel();Content=dock;
    var top=Columns(0);top.Margin=new Thickness(28,17,22,17);DockPanel.SetDock(top,Dock.Top);
    var name=Row();Add(name,Heading("Wheel Studio",21));summary=Text("",13,"#C6B0FF");summary.Margin=new Thickness(16,0,0,0);Add(name,summary);Add(top,name);
    var actions=Row();
    back=Btn("Undo",()=>Undo(false));forward=Btn("Redo",()=>Undo(true));
    Add(actions,back);Add(actions,forward);
    Add(actions,Btn("Reset",()=>{if(MessageBox.Show(this,"Reset the layout and appearance? Apply to save.","Wheel Studio",MessageBoxButton.OKCancel)==MessageBoxResult.OK)Change(()=>{Defaults();index=0;});}));
    Add(actions,Btn("Apply changes",Apply,true));Right(top,actions);Add(dock,top);
    var foot=Columns(0);foot.Margin=new Thickness(28,12,24,12);DockPanel.SetDock(foot,Dock.Bottom);
    status=Text("",13,"#CFBFFF");Add(foot,status);
    Right(foot,Text("Ctrl + S   Apply     /     Ctrl + Z   Undo",12,"#AAA8B8"));Add(dock,foot);
    var body=Columns(482);Add(dock,body);
    var preview=new StackPanel{VerticalAlignment=VerticalAlignment.Center,HorizontalAlignment=HorizontalAlignment.Center};
    var size=Row();size.HorizontalAlignment=HorizontalAlignment.Center;
    var less=Btn("−",()=>{if(count>4)Change(()=>{count--;index=Math.Min(index,count-1);});});
    segments=Heading("",16);segments.Margin=new Thickness(12,0,18,0);
    var more=Btn("+",()=>{if(count<12)Change(()=>{index=count++;appearance=false;});});
    Add(size,less);Add(size,segments);Add(size,more);Add(preview,size);
    var view=new Viewbox{Child=wheel,Width=440,Height=440};Add(preview,view);
    position=Text("",13,"#C6B0FF");position.HorizontalAlignment=HorizontalAlignment.Center;Add(preview,position);
    var info=Text("Select a segment to edit it",14,"#C4C3D0");info.HorizontalAlignment=HorizontalAlignment.Center;Add(preview,info,6);
    Add(body,preview);
    inspector.Margin=new Thickness(24,22,20,22);
    var scroll=new ScrollViewer{Content=inspector,VerticalScrollBarVisibility=ScrollBarVisibility.Auto};
    var panel=new Border{CornerRadius=new CornerRadius(16),Background=BrushOf("#23232D"),Margin=new Thickness(0,0,22,0),Child=scroll};
    Right(body,panel);
    PreviewKeyDown+=(o,e)=>{
        if(Keyboard.Modifiers!=ModifierKeys.Control)return;
        if(e.Key==Key.S){Apply();e.Handled=true;}
        else if(!(e.OriginalSource is TextBox)&&(e.Key==Key.Z||e.Key==Key.Y)){Undo(e.Key==Key.Y);e.Handled=true;}
    };
    Closing+=(o,e)=>{if(dirty&&MessageBox.Show(this,"Discard unapplied changes?","Wheel Studio",MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)!=MessageBoxResult.Yes)e.Cancel=true;};
    Refresh();
 }
 [STAThread] static void Main(string[] args){
    try{
        if(args.Contains("--catalog")){try{Discover();}catch(Exception){}return;}
        var other=FindWindow(null,"Wheel Studio");if(other!=IntPtr.Zero){SetForegroundWindow(other);return;}
        var app=new Application();
        var studio=new Studio();
        try{Discover();}catch(Exception){if(File.Exists(catalog))foreach(var row in File.ReadAllLines(catalog)){var t=row.Split('\t');if(t.Length==2)apps[t[1]]=t[0];}}
        Shortcuts();
        for(int i=0;i<uris.Length;i++)apps["ms-settings:"+uris[i]]=systemPages[i]+" settings";
        studio.Defaults();
        if(File.Exists(layout))try{studio.Read(File.ReadAllLines(layout));}catch(Exception){
            studio.Defaults();MessageBox.Show("This layout could not be read. Your original file is unchanged until you apply a new layout.","Wheel Studio");
        }
        int n;if(args.Length>0&&Int32.TryParse(args[0],out n))studio.index=Math.Max(0,Math.Min(studio.count-1,n));
        studio.Build();
        app.Run(studio);
    }catch(Exception ex){MessageBox.Show(ex.Message,"Wheel Studio");}
 }
}
