#![forbid(unsafe_code)]

//! Stacer-inspired system monitor built with FOX Components and sysinfo.
//! Run with `cargo run --features=game --example foxsysinfo` from `foxtk/`.

use foxtk::prelude::*;
use std::{cell::RefCell, collections::VecDeque, rc::Rc, thread, time::Duration};
use sysinfo::{Components, Disks, Networks, Pid, System};

const REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const HISTORY_LENGTH: usize = 60;

#[derive(Clone, Default)]
struct Snapshot {
    host: String,
    os: String,
    kernel: String,
    cpu_brand: String,
    cpu_count: usize,
    physical_cores: Option<usize>,
    cpu_frequency_mhz: u64,
    cpu_load: f32,
    memory_total: u64,
    memory_used: u64,
    swap_total: u64,
    swap_used: u64,
    uptime: u64,
    load_average: [f64; 3],
    processes: Vec<ProcessRow>,
    disks: Vec<DiskRow>,
    sensors: Vec<SensorRow>,
    network_interfaces: Vec<NetworkRow>,
    disk_read_rate: u64,
    disk_write_rate: u64,
    network_receive_rate: u64,
    network_transmit_rate: u64,
}

#[derive(Clone, Default)]
struct ProcessRow {
    pid: u32,
    name: String,
    cpu: f32,
    memory: u64,
    virtual_memory: u64,
    state: String,
    user: String,
    command: String,
}

#[derive(Clone, Default)]
struct DiskRow {
    mount: String,
    device: String,
    file_system: String,
    used: u64,
    total: u64,
    read_rate: u64,
    write_rate: u64,
}

#[derive(Clone, Default)]
struct SensorRow {
    name: String,
    temperature: Option<f32>,
    maximum: Option<f32>,
}

#[derive(Clone, Default)]
struct NetworkRow {
    name: String,
    received: u64,
    transmitted: u64,
    packets_received: u64,
    packets_transmitted: u64,
}

impl Snapshot {
    fn collect(
        system: &mut System,
        disks: &mut Disks,
        networks: &mut Networks,
        components: &mut Components,
    ) -> Self {
        system.refresh_all();
        disks.refresh(true);
        networks.refresh(true);
        components.refresh(true);

        let cpus = system.cpus();
        let cpu_frequency_mhz = if cpus.is_empty() {
            0
        } else {
            cpus.iter().map(|cpu| cpu.frequency()).sum::<u64>() / cpus.len() as u64
        };
        let memory_total = system.total_memory();
        let memory_used = system.used_memory();
        let (disk_read_rate, disk_write_rate) =
            disks
                .list()
                .iter()
                .fold((0_u64, 0_u64), |(read, written), disk| {
                    let usage = disk.usage();
                    (
                        read.saturating_add(usage.read_bytes),
                        written.saturating_add(usage.written_bytes),
                    )
                });
        let network_receive_rate = networks.values().map(|network| network.received()).sum();
        let network_transmit_rate = networks.values().map(|network| network.transmitted()).sum();

        let processes = system
            .processes()
            .iter()
            .map(|(pid, process)| ProcessRow {
                pid: pid.as_u32(),
                name: process.name().to_string_lossy().into_owned(),
                cpu: process.cpu_usage(),
                memory: process.memory(),
                virtual_memory: process.virtual_memory(),
                state: format!("{:?}", process.status()),
                user: process
                    .user_id()
                    .map(|user_id| format!("{user_id:?}"))
                    .unwrap_or_else(|| "—".to_owned()),
                command: process
                    .cmd()
                    .iter()
                    .map(|part| part.to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join(" "),
            })
            .collect();
        let disks = disks
            .list()
            .iter()
            .map(|disk| DiskRow {
                mount: disk.mount_point().to_string_lossy().into_owned(),
                device: disk.name().to_string_lossy().into_owned(),
                file_system: disk.file_system().to_string_lossy().into_owned(),
                used: disk.total_space().saturating_sub(disk.available_space()),
                total: disk.total_space(),
                read_rate: disk.usage().read_bytes,
                write_rate: disk.usage().written_bytes,
            })
            .collect();
        let sensors = components
            .list()
            .iter()
            .map(|component| SensorRow {
                name: component.label().to_owned(),
                temperature: component.temperature(),
                maximum: component.max(),
            })
            .collect();
        let network_interfaces = networks
            .iter()
            .map(|(name, network)| NetworkRow {
                name: name.clone(),
                received: network.total_received(),
                transmitted: network.total_transmitted(),
                packets_received: network.total_packets_received(),
                packets_transmitted: network.total_packets_transmitted(),
            })
            .collect();
        let load = System::load_average();

        Self {
            host: System::host_name().unwrap_or_else(|| "Unknown host".to_owned()),
            os: System::long_os_version()
                .or_else(System::name)
                .unwrap_or_else(|| "Unknown OS".to_owned()),
            kernel: System::kernel_version().unwrap_or_else(|| "Unknown".to_owned()),
            cpu_brand: cpus
                .first()
                .map(|cpu| cpu.brand().trim().to_owned())
                .filter(|brand| !brand.is_empty())
                .unwrap_or_else(|| "Unknown processor".to_owned()),
            cpu_count: cpus.len(),
            physical_cores: system.physical_core_count(),
            cpu_frequency_mhz,
            cpu_load: system.global_cpu_usage().clamp(0.0, 100.0),
            memory_total,
            memory_used,
            swap_total: system.total_swap(),
            swap_used: system.used_swap(),
            uptime: System::uptime(),
            load_average: [load.one, load.five, load.fifteen],
            processes,
            disks,
            sensors,
            network_interfaces,
            disk_read_rate,
            disk_write_rate,
            network_receive_rate,
            network_transmit_rate,
        }
    }

    fn memory_percent(&self) -> u32 {
        percent(self.memory_used, self.memory_total)
    }
}

fn percent(used: u64, total: u64) -> u32 {
    if total == 0 {
        0
    } else {
        ((used as f64 / total as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u32
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn format_rate(bytes: u64) -> String {
    format!("{}/s", format_bytes(bytes))
}

fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds / 3_600) % 24;
    let minutes = (seconds / 60) % 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else {
        format!("{hours}h {minutes}m")
    }
}

fn sparkline(samples: &VecDeque<f32>) -> String {
    const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if samples.is_empty() {
        return "Waiting for samples…".to_owned();
    }
    let peak = samples.iter().copied().fold(0.0_f32, f32::max).max(1.0);
    samples
        .iter()
        .map(|sample| {
            let index = ((sample / peak) * (BLOCKS.len() - 1) as f32).round() as usize;
            BLOCKS[index.min(BLOCKS.len() - 1)]
        })
        .collect()
}

#[derive(Clone)]
enum Event {
    Snapshot(Box<Snapshot>),
    Page(i32),
    Filter(String),
    Sort(i32),
    Terminate(u32),
    Notice(String),
}

#[derive(Clone, Copy, Default)]
enum ProcessSort {
    #[default]
    Cpu,
    Memory,
    Name,
    Pid,
}

impl ProcessSort {
    fn from_index(index: i32) -> Self {
        match index {
            1 => Self::Memory,
            2 => Self::Name,
            3 => Self::Pid,
            _ => Self::Cpu,
        }
    }
}

#[derive(Default)]
struct Model {
    data: Snapshot,
    page: i32,
    filter: String,
    sort: ProcessSort,
    cpu_history: VecDeque<f32>,
    memory_history: VecDeque<f32>,
    disk_read_history: VecDeque<f32>,
    disk_write_history: VecDeque<f32>,
    network_receive_history: VecDeque<f32>,
    network_transmit_history: VecDeque<f32>,
    notice: String,
}

impl Model {
    fn visible_processes(&self) -> Vec<&ProcessRow> {
        let query = self.filter.to_lowercase();
        let mut rows = self
            .data
            .processes
            .iter()
            .filter(|process| {
                query.is_empty()
                    || process.pid.to_string().contains(&query)
                    || process.name.to_lowercase().contains(&query)
                    || process.user.to_lowercase().contains(&query)
                    || process.command.to_lowercase().contains(&query)
            })
            .collect::<Vec<_>>();
        match self.sort {
            ProcessSort::Cpu => rows.sort_by(|left, right| right.cpu.total_cmp(&left.cpu)),
            ProcessSort::Memory => rows.sort_by_key(|process| std::cmp::Reverse(process.memory)),
            ProcessSort::Name => rows.sort_by_key(|process| process.name.to_lowercase()),
            ProcessSort::Pid => rows.sort_by_key(|process| process.pid),
        }
        rows
    }

    fn add_sample(&mut self, snapshot: Snapshot) {
        push_sample(&mut self.cpu_history, snapshot.cpu_load);
        push_sample(&mut self.memory_history, snapshot.memory_percent() as f32);
        push_sample(&mut self.disk_read_history, snapshot.disk_read_rate as f32);
        push_sample(
            &mut self.disk_write_history,
            snapshot.disk_write_rate as f32,
        );
        push_sample(
            &mut self.network_receive_history,
            snapshot.network_receive_rate as f32,
        );
        push_sample(
            &mut self.network_transmit_history,
            snapshot.network_transmit_rate as f32,
        );
        self.data = snapshot;
        self.notice = format!(
            "Live · {} processes · refreshed every second",
            self.data.processes.len()
        );
    }
}

fn push_sample(history: &mut VecDeque<f32>, sample: f32) {
    history.push_back(sample);
    if history.len() > HISTORY_LENGTH {
        history.pop_front();
    }
}

struct FoxSysInfo {
    switcher: foxtk::Switcher,
    cpu_bar: foxtk::ProgressBar,
    memory_bar: foxtk::ProgressBar,
    overview: foxtk::Label,
    disk_table: foxtk::Table,
    process_table: Rc<RefCell<foxtk::Table>>,
    process_count: foxtk::Label,
    system_info: foxtk::Label,
    resource_graphs: foxtk::Label,
    network_table: foxtk::Table,
    sensor_table: foxtk::Table,
    status: foxtk::StatusBar,
}

impl Component for FoxSysInfo {
    type Event = Event;
    type State = Model;

    fn handle(event: Event, model: &mut Model, sender: Sender<Event>) -> ComponentOutcome {
        match event {
            Event::Snapshot(snapshot) => model.add_sample(*snapshot),
            Event::Page(page) => model.page = page,
            Event::Filter(filter) => model.filter = filter,
            Event::Sort(index) => model.sort = ProcessSort::from_index(index),
            Event::Notice(notice) => model.notice = notice,
            Event::Terminate(pid) => {
                thread::spawn(move || {
                    let mut system = System::new_all();
                    system.refresh_all();
                    let result = system
                        .process(Pid::from_u32(pid))
                        .map(|process| process.kill())
                        .unwrap_or(false);
                    let message = if result {
                        format!("Termination signal sent to process {pid}")
                    } else {
                        format!(
                            "Could not terminate process {pid}; it may have exited or access was denied"
                        )
                    };
                    let _ = sender.send(Event::Notice(message));
                });
            }
        }
        ComponentOutcome::Changed
    }

    fn update(&self, model: &Model) {
        let data = &model.data;
        self.switcher.set_current(model.page);
        self.cpu_bar
            .set_progress(data.cpu_load.round().clamp(0.0, 100.0) as u32);
        self.memory_bar.set_progress(data.memory_percent());
        self.overview.set_text(&format!(
            "{}\n{}\n\nCPU  {:.0}%   {} logical · {} physical cores\nMemory  {}%   {} / {}\nSwap  {} / {}\nUptime  {}\nLoad average  {:.2}  {:.2}  {:.2}",
            data.host,
            data.os,
            data.cpu_load,
            data.cpu_count,
            data.physical_cores
                .map(|count| count.to_string())
                .unwrap_or_else(|| "—".to_owned()),
            data.memory_percent(),
            format_bytes(data.memory_used),
            format_bytes(data.memory_total),
            format_bytes(data.swap_used),
            format_bytes(data.swap_total),
            format_uptime(data.uptime),
            data.load_average[0],
            data.load_average[1],
            data.load_average[2]
        ));

        self.disk_table
            .set_table_size(data.disks.len().max(1) as i32, 7);
        for (row, disk) in data.disks.iter().enumerate() {
            let values = [
                disk.mount.clone(),
                disk.device.clone(),
                disk.file_system.clone(),
                format!("{} / {}", format_bytes(disk.used), format_bytes(disk.total)),
                format!("{}%", percent(disk.used, disk.total)),
                format_rate(disk.read_rate),
                format_rate(disk.write_rate),
            ];
            for (column, value) in values.iter().enumerate() {
                self.disk_table
                    .set_item_text(row as i32, column as i32, value);
            }
        }
        if data.disks.is_empty() {
            self.disk_table
                .set_item_text(0, 0, "No mounted volumes found");
        }

        let rows = model.visible_processes();
        self.process_count.set_text(&format!(
            "{} processes shown of {}",
            rows.len(),
            data.processes.len()
        ));
        self.process_table
            .borrow()
            .set_table_size(rows.len().max(1) as i32, 7);
        for (row, process) in rows.iter().enumerate() {
            let values = [
                process.pid.to_string(),
                process.name.clone(),
                format!("{:.1}%", process.cpu),
                format_bytes(process.memory),
                format_bytes(process.virtual_memory),
                process.state.clone(),
                process.user.clone(),
            ];
            for (column, value) in values.iter().enumerate() {
                self.process_table
                    .borrow()
                    .set_item_text(row as i32, column as i32, value);
            }
        }
        if rows.is_empty() {
            self.process_table
                .borrow()
                .set_item_text(0, 1, "No processes match this search");
        }

        self.system_info.set_text(&format!(
            "HOST\t{}\nOPERATING SYSTEM\t{}\nKERNEL\t{}\nPROCESSOR\t{}\nLOGICAL CPUs\t{}\nPHYSICAL CORES\t{}\nCPU FREQUENCY\t{} MHz\nUPTIME\t{}\nLOAD AVERAGE\t{:.2}  {:.2}  {:.2}\nMEMORY\t{} / {}\nSWAP\t{} / {}\nPROCESSES\t{}",
            data.host,
            data.os,
            data.kernel,
            data.cpu_brand,
            data.cpu_count,
            data.physical_cores
                .map(|count| count.to_string())
                .unwrap_or_else(|| "Unknown".to_owned()),
            data.cpu_frequency_mhz,
            format_uptime(data.uptime),
            data.load_average[0],
            data.load_average[1],
            data.load_average[2],
            format_bytes(data.memory_used),
            format_bytes(data.memory_total),
            format_bytes(data.swap_used),
            format_bytes(data.swap_total),
            data.processes.len()
        ));

        self.resource_graphs.set_text(&format!(
            "CPU utilization       {}  {:.0}%\nMemory utilization    {}  {}%\nDisk read             {}  {}\nDisk write            {}  {}\nNetwork received      {}  {}\nNetwork transmitted   {}  {}\n\nCurrent disk I/O: read {} · write {}\nCurrent network: received {} · transmitted {}\nSystem load averages: {:.2} · {:.2} · {:.2}",
            sparkline(&model.cpu_history),
            data.cpu_load,
            sparkline(&model.memory_history),
            data.memory_percent(),
            sparkline(&model.disk_read_history),
            format_rate(data.disk_read_rate),
            sparkline(&model.disk_write_history),
            format_rate(data.disk_write_rate),
            sparkline(&model.network_receive_history),
            format_rate(data.network_receive_rate),
            sparkline(&model.network_transmit_history),
            format_rate(data.network_transmit_rate),
            format_rate(data.disk_read_rate),
            format_rate(data.disk_write_rate),
            format_rate(data.network_receive_rate),
            format_rate(data.network_transmit_rate),
            data.load_average[0],
            data.load_average[1],
            data.load_average[2]
        ));

        self.network_table
            .set_table_size(data.network_interfaces.len().max(1) as i32, 5);
        for (row, network) in data.network_interfaces.iter().enumerate() {
            let values = [
                network.name.clone(),
                format_bytes(network.received),
                format_bytes(network.transmitted),
                network.packets_received.to_string(),
                network.packets_transmitted.to_string(),
            ];
            for (column, value) in values.iter().enumerate() {
                self.network_table
                    .set_item_text(row as i32, column as i32, value);
            }
        }
        if data.network_interfaces.is_empty() {
            self.network_table
                .set_item_text(0, 0, "No interfaces found");
        }

        self.sensor_table
            .set_table_size(data.sensors.len().max(1) as i32, 3);
        for (row, sensor) in data.sensors.iter().enumerate() {
            let values = [
                sensor.name.clone(),
                sensor
                    .temperature
                    .map(|value| format!("{value:.1} °C"))
                    .unwrap_or_else(|| "Unavailable".to_owned()),
                sensor
                    .maximum
                    .map(|value| format!("{value:.1} °C"))
                    .unwrap_or_else(|| "—".to_owned()),
            ];
            for (column, value) in values.iter().enumerate() {
                self.sensor_table
                    .set_item_text(row as i32, column as i32, value);
            }
        }
        if data.sensors.is_empty() {
            self.sensor_table.set_item_text(0, 0, "No sensors reported");
        }

        self.status.set_text(&model.notice);
    }

    fn new(parent: &impl CompositeExt, sender: Sender<Event>) -> Self {
        let root = foxtk::VerticalFrame::new(parent)
            .with_layout(Layout::Fill)
            .with_pad(0)
            .with_spacing(0)
            .with_frame(FrameStyle::None);
        let header = foxtk::HorizontalFrame::new(&root)
            .with_layout(Layout::FillX)
            .with_pad(8)
            .with_frame(FrameStyle::None);
        foxtk::Label::new(&header, "FoxSysInfo").with_font("Arial", 17);
        foxtk::Label::new(&header, "System monitor · live telemetry");

        let body = foxtk::HorizontalFrame::new(&root)
            .with_layout(Layout::Fill)
            .with_pad(0)
            .with_spacing(0)
            .with_frame(FrameStyle::None);
        let navigation = foxtk::VerticalFrame::new(&body)
            .with_layout(Layout::FillY)
            .with_width(160)
            .with_pad(6)
            .with_spacing(3);
        let switcher = foxtk::Switcher::new(&body)
            .with_layout(Layout::Fill)
            .with_frame(FrameStyle::None);
        for (index, title) in ["Dashboard", "Processes", "Resources", "System Info"]
            .iter()
            .enumerate()
        {
            foxtk::Button::new(&navigation, title).with_callback({
                let sender = sender.clone();
                move |_| {
                    let _ = sender.send(Event::Page(index as i32));
                    false
                }
            });
        }

        let dashboard = foxtk::VerticalFrame::new(&switcher)
            .with_layout(Layout::Fill)
            .with_pad(10)
            .with_spacing(6);
        foxtk::Label::new(&dashboard, "DASHBOARD · SYSTEM OVERVIEW");
        let meters = foxtk::HorizontalFrame::new(&dashboard)
            .with_layout(Layout::FillX)
            .with_pad(0)
            .with_spacing(8)
            .with_frame(FrameStyle::None);
        let cpu_card = foxtk::VerticalFrame::new(&meters)
            .with_layout(Layout::FillX)
            .with_pad(6)
            .with_spacing(3);
        foxtk::Label::new(&cpu_card, "CPU");
        let cpu_bar = foxtk::ProgressBar::new(&cpu_card)
            .with_layout(Layout::FillX)
            .with_total(100);
        cpu_bar.show_number();
        let memory_card = foxtk::VerticalFrame::new(&meters)
            .with_layout(Layout::FillX)
            .with_pad(6)
            .with_spacing(3);
        foxtk::Label::new(&memory_card, "MEMORY");
        let memory_bar = foxtk::ProgressBar::new(&memory_card)
            .with_layout(Layout::FillX)
            .with_total(100);
        memory_bar.show_number();
        let overview = foxtk::Label::new(&dashboard, "Collecting system information…");

        foxtk::Label::new(&dashboard, "DISKS · CAPACITY");
        let disk_table = foxtk::Table::new(&dashboard).with_layout(Layout::Fill);
        configure_table(
            &disk_table,
            &[
                "Mount point",
                "Device",
                "File system",
                "Used / Total",
                "Use",
                "Read/s",
                "Write/s",
            ],
            &[160, 150, 110, 180, 60, 100, 100],
        );

        let processes_page = foxtk::VerticalFrame::new(&switcher)
            .with_layout(Layout::Fill)
            .with_pad(8)
            .with_spacing(4);
        let process_header = foxtk::HorizontalFrame::new(&processes_page)
            .with_layout(Layout::FillX)
            .with_pad(0)
            .with_spacing(5)
            .with_frame(FrameStyle::None);
        foxtk::Label::new(&process_header, "PROCESS MANAGER");
        let process_filter = foxtk::TextField::new(&process_header)
            .with_num_columns(24)
            .with_callback({
                let sender = sender.clone();
                move |field| {
                    let _ = sender.send(Event::Filter(field.text()));
                    false
                }
            });
        process_filter.set_text("");
        let process_sort = foxtk::ComboBox::new(&process_header, 12)
            .with_items(&["CPU", "Memory", "Name", "PID"])
            .with_num_visible(4)
            .with_callback({
                let sender = sender.clone();
                move |choice| {
                    let _ = sender.send(Event::Sort(choice.current_item()));
                    false
                }
            });
        process_sort.set_current_item(0);
        let process_table = Rc::new(RefCell::new(
            foxtk::Table::new(&processes_page).with_layout(Layout::Fill),
        ));
        configure_table(
            &process_table.borrow(),
            &[
                "PID", "Process", "CPU", "Memory", "Virtual", "State", "User",
            ],
            &[80, 260, 80, 110, 110, 110, 140],
        );
        let process_footer = foxtk::HorizontalFrame::new(&processes_page)
            .with_layout(Layout::FillX)
            .with_pad(0)
            .with_spacing(5)
            .with_frame(FrameStyle::None);
        let process_count = foxtk::Label::new(&process_footer, "Loading processes…");
        foxtk::Button::new(&process_footer, "End process").with_callback({
            let sender = sender.clone();
            let table = Rc::clone(&process_table);
            move |button| {
                let table = table.borrow();
                let row = table.current_row();
                let pid = (row >= 0)
                    .then(|| table.item_text(row, 0).parse::<u32>().ok())
                    .flatten();
                if let Some(pid) = pid {
                    let name = table.item_text(row, 1);
                    let message = format!(
                        "Send a termination signal to {name} (PID {pid})? Unsaved work in the process may be lost."
                    );
                    if button.message(MessageBox::YesNo, &message, Message::Question) == 1 {
                        let _ = sender.send(Event::Terminate(pid));
                    }
                } else {
                    let _ = button.message(
                        MessageBox::Ok,
                        "Select a process row before choosing End process.",
                        Message::Information,
                    );
                }
                false
            }
        });

        let resources_page = foxtk::VerticalFrame::new(&switcher)
            .with_layout(Layout::Fill)
            .with_pad(10)
            .with_spacing(6);
        foxtk::Label::new(&resources_page, "RESOURCES · LAST 60 SAMPLES");
        let resource_graphs = foxtk::Label::new(&resources_page, "Collecting resource history…");
        foxtk::Label::new(&resources_page, "NETWORK INTERFACES · TOTAL TRAFFIC");
        let network_table = foxtk::Table::new(&resources_page).with_layout(Layout::Fill);
        configure_table(
            &network_table,
            &[
                "Interface",
                "Received",
                "Transmitted",
                "Packets in",
                "Packets out",
            ],
            &[190, 150, 150, 120, 120],
        );
        foxtk::Label::new(&resources_page, "SENSORS · TEMPERATURE");
        let sensor_table = foxtk::Table::new(&resources_page).with_layout(Layout::Fill);
        configure_table(
            &sensor_table,
            &["Sensor", "Current", "Maximum"],
            &[260, 140, 140],
        );

        let info_page = foxtk::VerticalFrame::new(&switcher)
            .with_layout(Layout::Fill)
            .with_pad(10)
            .with_spacing(6);
        foxtk::Label::new(&info_page, "SYSTEM INFORMATION");
        let system_info = foxtk::Label::new(&info_page, "Loading…");
        let status = foxtk::StatusBar::new(&root);

        let _ = sender.send(Event::Page(0));
        let sampler_sender = sender.clone();
        thread::spawn(move || {
            let mut system = System::new_all();
            let mut disks = Disks::new_with_refreshed_list();
            let mut networks = Networks::new_with_refreshed_list();
            let mut components = Components::new_with_refreshed_list();
            loop {
                let snapshot =
                    Snapshot::collect(&mut system, &mut disks, &mut networks, &mut components);
                if sampler_sender
                    .send(Event::Snapshot(Box::new(snapshot)))
                    .is_err()
                {
                    break;
                }
                thread::sleep(REFRESH_INTERVAL);
            }
        });

        Self {
            switcher,
            cpu_bar,
            memory_bar,
            overview,
            disk_table,
            process_table,
            process_count,
            system_info,
            resource_graphs,
            network_table,
            sensor_table,
            status,
        }
    }
}

fn configure_table(table: &foxtk::Table, columns: &[&str], widths: &[i32]) {
    table.set_table_size(1, columns.len() as i32);
    for (index, title) in columns.iter().enumerate() {
        table.set_column_text(index as i32, title);
        if let Some(width) = widths.get(index) {
            table.set_column_width(index as i32, *width);
        }
    }
}

fn main() {
    FoxSysInfo::run(
        "FoxSysInfo",
        "FOX Toolkit",
        "FoxSysInfo · System Monitor",
        1120,
        760,
    );
}
