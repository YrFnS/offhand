// Stockroom: the small app the desktop tasks work in. It is Windows Forms with
// the controls as the toolkit makes them: nothing here gives a control a name,
// a role or an order for the sake of accessibility, and the map on the Floor tab
// has no accessibility at all.
//
//     Stockroom.exe [tab]        opens on that tab, `Items` for one
//
// Four times a second it writes what it holds to `<its own name>.state.json`
// beside itself, when that changed. A task is judged by that file. The app reads
// no other file, opens no connection and keeps nothing from one start to the next.
//
// Built with the C# 5 compiler that ships with .NET Framework (stockroom.py).
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Web.Script.Serialization;
using System.Windows.Forms;

[assembly: AssemblyTitle("Stockroom")]
[assembly: AssemblyDescription("The test app of offhand's public benchmarks")]

static class Program
{
    [STAThread]
    static void Main(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.Run(new Stockroom(args.Length > 0 ? args[0] : "Order"));
    }
}

class Stockroom : Form
{
    static readonly CultureInfo Plain = CultureInfo.InvariantCulture;
    readonly string file = Path.ChangeExtension(Application.ExecutablePath, ".state.json");
    string written = "";

    readonly TextBox customer = new TextBox(), street = new TextBox(), note = new TextBox();
    readonly ComboBox country = new ComboBox();
    readonly DateTimePicker delivery = new DateTimePicker();
    readonly TrackBar discount = new TrackBar();
    readonly CheckBox gift = new CheckBox(), fragile = new CheckBox();
    readonly Label total = new Label(), percent = new Label(), saved = new Label();
    readonly List<object> orders = new List<object>();

    readonly DataGridView items = new DataGridView();
    readonly Dictionary<string, object> quantities = new Dictionary<string, object>();
    readonly List<string> deleted = new List<string>();

    readonly TreeView shelves = new TreeView();
    readonly Label shelf = new Label();
    readonly ListBox staff = new ListBox();
    readonly Label extension = new Label();
    readonly Label report = new Label();
    readonly FloorMap floor = new FloorMap();
    readonly ToolStripStatusLabel status = new ToolStripStatusLabel("Ready");
    bool archived, built;

    public Stockroom(string tab)
    {
        Text = Path.GetFileNameWithoutExtension(Application.ExecutablePath);
        ClientSize = new Size(860, 600);
        StartPosition = FormStartPosition.CenterScreen;
        Font = new Font("Segoe UI", 9f);

        var tabs = new TabControl { Dock = DockStyle.Fill };
        tabs.TabPages.AddRange(new[] { Order(), Items(), Shelves(), Staff(), Report(), Floor() });
        Controls.Add(tabs);
        var strip = new StatusStrip();
        strip.Items.Add(status);
        Controls.Add(strip);
        Controls.Add(Menus());
        tabs.SelectedTab = tabs.TabPages.Cast<TabPage>().FirstOrDefault(page => page.Text == tab) ?? tabs.TabPages[0];

        var timer = new Timer { Interval = 250 };
        timer.Tick += delegate { Write(); };
        timer.Start();
        Shown += delegate { Write(); };
    }

    MenuStrip Menus()
    {
        var bar = new MenuStrip();
        var files = new ToolStripMenuItem("&File");
        files.DropDownItems.Add("&Archive finished orders...", null, delegate
        {
            if (archived) { status.Text = "No finished orders are left"; return; }
            if (Asked("Archive the 14 finished orders?") != DialogResult.Yes) return;
            archived = true;
            status.Text = "14 orders were archived, the oldest from 3 March";
        });
        files.DropDownItems.Add(new ToolStripSeparator());
        files.DropDownItems.Add("E&xit", null, delegate { Close(); });
        var view = new ToolStripMenuItem("&View");
        var shown = new ToolStripMenuItem("&Status bar") { CheckOnClick = true, Checked = true };
        shown.CheckedChanged += delegate { status.Owner.Visible = shown.Checked; };
        view.DropDownItems.Add(shown);
        var help = new ToolStripMenuItem("&Help");
        help.DropDownItems.Add("&About Stockroom", null, delegate { MessageBox.Show(this, "Stockroom, a test app", "About"); });
        bar.Items.AddRange(new ToolStripItem[] { files, view, help });
        MainMenuStrip = bar;
        return bar;
    }

    DialogResult Asked(string question)
    {
        return MessageBox.Show(this, question, Text, MessageBoxButtons.YesNo, MessageBoxIcon.Question);
    }

    // A caption and its control side by side, as a form designer leaves them.
    static void Put(TabPage page, string caption, Control control, int top, int width)
    {
        page.Controls.Add(new Label { Text = caption, Location = new Point(20, top + 3), AutoSize = true });
        control.Location = new Point(140, top);
        control.Width = width;
        page.Controls.Add(control);
    }

    TabPage Order()
    {
        var page = new TabPage("Order");
        Put(page, "Customer", customer, 20, 260);
        Put(page, "Street", street, 55, 260);
        country.DropDownStyle = ComboBoxStyle.DropDownList;
        country.Items.AddRange(new object[] { "Austria", "Belgium", "Denmark", "Finland", "Iceland", "Ireland",
                                              "Netherlands", "Norway", "Portugal", "Sweden", "Switzerland" });
        country.SelectedIndex = 0;
        Put(page, "Country", country, 90, 260);
        delivery.Value = new DateTime(2027, 1, 4);
        Put(page, "Delivery date", delivery, 125, 260);
        discount.Maximum = 50;
        discount.TickFrequency = 5;
        Put(page, "Discount", discount, 160, 260);
        percent.Location = new Point(410, 163);
        page.Controls.Add(percent);
        gift.Text = "Gift wrap";
        gift.Location = new Point(140, 210);
        fragile.Text = "Fragile";
        fragile.Location = new Point(260, 210);
        page.Controls.AddRange(new Control[] { gift, fragile });
        note.Multiline = true;
        note.Height = 60;
        Put(page, "Note", note, 245, 260);
        Put(page, "Total", total, 323, 200);
        var save = new Button { Text = "Save order", Location = new Point(140, 355), Size = new Size(110, 28) };
        save.Click += delegate
        {
            var order = Form();
            order["number"] = 5713 + orders.Count;
            orders.Add(order);
            saved.Text = "Saved as order " + order["number"];
        };
        page.Controls.Add(save);
        saved.Location = new Point(260, 361);
        saved.AutoSize = true;
        page.Controls.Add(saved);
        EventHandler count = delegate
        {
            percent.Text = discount.Value + " %";
            var sum = 312.40m + (gift.Checked ? 6.15m : 0) + (fragile.Checked ? 9.80m : 0);
            total.Text = (sum * (100 - discount.Value) / 100).ToString("0.00", Plain) + " EUR";
        };
        discount.ValueChanged += count;
        gift.CheckedChanged += count;
        fragile.CheckedChanged += count;
        count(null, null);
        return page;
    }

    Dictionary<string, object> Form()
    {
        return new Dictionary<string, object> {
            { "customer", customer.Text }, { "street", street.Text }, { "country", country.Text },
            { "delivery", delivery.Value.ToString("yyyy-MM-dd", Plain) }, { "discount", discount.Value },
            { "gift", gift.Checked }, { "fragile", fragile.Checked }, { "note", note.Text },
        };
    }

    TabPage Items()
    {
        var page = new TabPage("Items");
        string[] kinds = { "Copper kettle", "Oak stool", "Tin lantern", "Wool blanket", "Glass jar", "Brass hook",
                           "Linen towel", "Clay pot", "Steel tray", "Cork board", "Paper lamp", "Iron pan" };
        string[] sizes = { "small", "medium", "large", "extra large" };
        items.Dock = DockStyle.Fill;
        items.AllowUserToAddRows = false;
        items.AllowUserToDeleteRows = false;
        items.AutoSizeColumnsMode = DataGridViewAutoSizeColumnsMode.Fill;
        foreach (var name in new[] { "Code", "Item", "Bay", "Quantity", "Price" })
            items.Columns[items.Columns.Add(name, name)].ReadOnly = name != "Quantity";
        for (int n = 0; n < 600; n++)
            items.Rows.Add("K-" + (4000 + n), n == 11 ? "Torn box" : kinds[n * 7 % 12] + ", " + sizes[n / 12 % 4],
                           "ABCD"[n * 5 % 4] + "" + (n * 11 % 6 + 1), (n * 37 % 90 + 3).ToString(Plain),
                           (4.5m + n * 13 % 400 / 10m).ToString("0.00", Plain));
        items.CellValueChanged += (sender, e) =>
        {
            if (e.RowIndex >= 0)
                quantities[(string)items.Rows[e.RowIndex].Cells[0].Value] = Convert.ToString(items.Rows[e.RowIndex].Cells[3].Value, Plain);
        };
        var remove = new Button { Text = "Delete item", Location = new Point(12, 7), Size = new Size(110, 26) };
        remove.Click += delegate
        {
            if (items.CurrentRow == null) return;
            var row = items.CurrentRow;
            if (Asked("Delete " + row.Cells[0].Value + ", " + row.Cells[1].Value + "?") != DialogResult.Yes) return;
            deleted.Add((string)row.Cells[0].Value);
            items.Rows.Remove(row);
            status.Text = "The item was deleted";
        };
        var bottom = new Panel { Dock = DockStyle.Bottom, Height = 40 };
        bottom.Controls.Add(remove);
        page.Controls.Add(items);
        page.Controls.Add(bottom);
        return page;
    }

    TabPage Shelves()
    {
        var page = new TabPage("Shelves");
        string[] goods = { "oat flour", "elder cordial", "sea salt", "dried plums", "rye malt", "candle wax", "barley", "honey" };
        shelves.Location = new Point(12, 12);
        shelves.Size = new Size(330, 480);
        shelves.Anchor = AnchorStyles.Top | AnchorStyles.Bottom | AnchorStyles.Left;
        int at = 0;
        foreach (var hall in new[] { "Main hall", "Cold store", "Yard" })
        {
            var top = shelves.Nodes.Add(hall);
            for (int aisle = 1; aisle <= 6; aisle++)
            {
                var row = top.Nodes.Add("Aisle " + aisle);
                for (int n = 1; n <= 9; n++, at++)
                    row.Nodes.Add("Shelf " + n).Tag = (at * 29 % 83 + 12) + " crates of " + goods[at * 5 % 8];
            }
        }
        shelves.AfterSelect += delegate { shelf.Text = shelves.SelectedNode.Tag == null ? "" : "Holds " + shelves.SelectedNode.Tag; };
        shelf.Location = new Point(360, 16);
        shelf.AutoSize = true;
        page.Controls.Add(shelves);
        page.Controls.Add(shelf);
        return page;
    }

    TabPage Staff()
    {
        var page = new TabPage("Staff");
        string[] first = { "Ada", "Bela", "Carla", "Dario", "Edda", "Filip", "Greta", "Henk", "Imre", "Jonna", "Karel", "Livia",
                           "Marek", "Nadia", "Otto", "Petra", "Rasmus", "Sanna", "Tomas", "Ulla" };
        string[] last = { "Lind", "Novak", "Halasz", "Berg", "Moreau", "Rossi", "Kowal", "Visser", "Aalto", "Brandt", "Costa", "Dahl" };
        for (int n = 0; n < 240; n++) staff.Items.Add(first[n * 77 % 240 / 12] + " " + last[n * 77 % 12]);
        staff.Location = new Point(12, 12);
        staff.Size = new Size(330, 300);
        staff.SelectedIndexChanged += delegate { extension.Text = "Extension " + (2000 + Chosen() * 31 % 7919); };
        extension.Location = new Point(360, 16);
        extension.AutoSize = true;
        page.Controls.Add(staff);
        page.Controls.Add(extension);
        return page;
    }

    [DllImport("user32.dll")]
    static extern IntPtr SendMessage(IntPtr window, int message, IntPtr w, IntPtr l);

    // LB_GETCURSEL. ListBox.SelectedItem throws for a while after an accessibility
    // client chose an item of a list whose tab was not the first one shown.
    int Chosen() { return staff.IsHandleCreated ? (int)SendMessage(staff.Handle, 0x188, IntPtr.Zero, IntPtr.Zero) : -1; }

    TabPage Report()
    {
        var page = new TabPage("Report");
        var build = new Button { Text = "Build report", Location = new Point(20, 20), Size = new Size(110, 28) };
        report.Location = new Point(20, 65);
        report.AutoSize = true;
        build.Click += delegate
        {
            build.Enabled = false;
            report.Text = "Working...";
            var late = new Timer { Interval = 4000 };
            late.Tick += delegate
            {
                late.Dispose();
                built = true;
                build.Enabled = true;
                report.Text = "Orders this month: 203\nTotal weight: 8614 kg\nLate deliveries: 9";
            };
            late.Start();
        };
        page.Controls.Add(build);
        page.Controls.Add(report);
        return page;
    }

    TabPage Floor()
    {
        var page = new TabPage("Floor");
        floor.Dock = DockStyle.Fill;
        page.Controls.Add(floor);
        return page;
    }

    void Write()
    {
        var held = new Dictionary<string, object> {
            { "order", Form() }, { "saved", orders }, { "quantities", quantities }, { "deleted", deleted },
            { "archived", archived }, { "report", built }, { "crate", floor.Crate }, { "bay", floor.Bay },
            { "shelf", shelves.SelectedNode == null ? "" : shelves.SelectedNode.FullPath },
            { "person", Chosen() < 0 ? "" : staff.Items[Chosen()] },
        };
        var text = new JavaScriptSerializer().Serialize(held);
        if (text == written) return;
        // Whole or not at all: a benchmark ends this process at any moment.
        File.WriteAllText(file + ".new", text);
        if (File.Exists(file)) File.Replace(file + ".new", file, null);
        else File.Move(file + ".new", file);
        written = text;
    }
}

// A map drawn by hand: bays A1 to D6, one of them chosen by a click, and one
// crate that is dragged from bay to bay.
class FloorMap : Control
{
    const int Side = 78, Left0 = 40, Top0 = 50;
    public string Bay = "", Crate = "A1";
    string dragged;
    Point at;

    public FloorMap() { DoubleBuffered = true; ResizeRedraw = true; BackColor = Color.White; }

    static Rectangle Box(string bay)
    {
        return new Rectangle(Left0 + (bay[1] - '1') * Side, Top0 + (bay[0] - 'A') * Side, Side - 6, Side - 6);
    }

    static string Under(Point point)
    {
        for (char row = 'A'; row <= 'D'; row++)
            for (char column = '1'; column <= '6'; column++)
                if (Box("" + row + column).Contains(point)) return "" + row + column;
        return null;
    }

    static Rectangle CrateIn(Rectangle box) { return new Rectangle(box.X + 16, box.Y + 26, 40, 34); }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        var under = Under(e.Location);
        if (e.Button != MouseButtons.Left || under == null) return;
        if (under == Crate && CrateIn(Box(Crate)).Contains(e.Location)) { dragged = Crate; at = e.Location; Capture = true; }
        else Bay = under;
        Invalidate();
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        if (dragged == null) return;
        at = e.Location;
        Invalidate();
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        if (dragged == null) return;
        Crate = Under(e.Location) ?? Crate;
        dragged = null;
        Invalidate();
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        using (var big = new Font("Segoe UI", 12f, FontStyle.Bold))
        using (var small = new Font("Segoe UI", 10f))
        {
            g.DrawString("Click a bay to see what is in it. Drag the crate to move it.", small, Brushes.Black, Left0, 16);
            for (char row = 'A'; row <= 'D'; row++)
                for (char column = '1'; column <= '6'; column++)
                {
                    var bay = "" + row + column;
                    g.FillRectangle(bay == Bay ? Brushes.Gold : Brushes.LightSteelBlue, Box(bay));
                    g.DrawRectangle(Pens.SteelBlue, Box(bay));
                    g.DrawString(bay, small, Brushes.Black, Box(bay).X + 3, Box(bay).Y + 3);
                }
            var crate = CrateIn(Box(Crate));
            if (dragged != null) crate.Location = new Point(at.X - 20, at.Y - 17);
            g.FillRectangle(Brushes.SaddleBrown, crate);
            g.DrawString("crate", small, Brushes.White, crate.X, crate.Y + 7);
            if (Bay != "")
                g.DrawString("Bay " + Bay + ": " + ((Bay[0] * 7 + Bay[1] * 13) % 41 + 5) + " pallets", big, Brushes.Black, 540, Top0);
        }
    }
}
