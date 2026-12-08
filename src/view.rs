use crate::metrics::{DiskHealth, NetworkIface, SystemData};
use crate::render::Renderer;

const BG: u32 = 0x000A0E14;
const CARD: u32 = 0x00131924;
const CARD_ALT: u32 = 0x001A2332;
const TRACK: u32 = 0x001F2A3A;
const LINE: u32 = 0x00263140;
const DIVIDER: u32 = 0x001F2937;
const TEXT: u32 = 0x00E6EDF3;
const TEXT_MUTED: u32 = 0x009AA6B6;
const DIM: u32 = 0x007D8896;
const GREEN: u32 = 0x003FB950;
const YELLOW: u32 = 0x00E3B341;
const ORANGE: u32 = 0x00F0883E;
const RED: u32 = 0x00F85149;
const BLUE: u32 = 0x0058A6FF;
const PURPLE: u32 = 0x00BC8CFF;
const CYAN: u32 = 0x0039D2C0;
const REBOOT_BG: u32 = 0x00D97720;
const REBOOT_BORDER: u32 = 0x00F29A4B;
const SHUTDOWN_BG: u32 = 0x00D63C38;
const SHUTDOWN_BORDER: u32 = 0x00F06460;

const PAGE_PADDING_X: i32 = 14;
const PAGE_WIDTH: i32 = 348;
const HEADER_Y: i32 = 16;
const GAUGES_Y: i32 = 92;
const GAUGE_HEIGHT: i32 = 204;
const NETWORK_Y: i32 = 310;
const NETWORK_HEIGHT: i32 = 174;
const NETWORK_SPEED_Y: i32 = 59;
const NETWORK_SPEED_HEIGHT: i32 = 46;
const NETWORK_DIVIDER_Y: i32 = 115;
const NETWORK_IP_Y: i32 = 124;
const NETWORK_IP_HEIGHT: i32 = 34;
const STORAGE_Y: i32 = 498;
const DISK_ROW_WITH_USAGE: i32 = 182;
const DISK_ROW_WITHOUT_USAGE: i32 = 130;

const SERVICES_Y: i32 = 92;
const BLOCK_BASE_HEIGHT: i32 = 80;
const SERVICE_ROW_HEIGHT: i32 = 64;
const DOCKER_ROW_HEIGHT: i32 = 93;
const VM_ROW_HEIGHT: i32 = 93;
const POWER_BLOCK_HEIGHT: i32 = 294;
const BLOCK_GAP: i32 = 14;

const MODAL_BUTTON_Y: i32 = 498;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Services,
    Vms,
    Power,
}

impl Page {
    pub fn shifted(self, delta: i32) -> Self {
        const PAGES: [Page; 4] = [Page::Overview, Page::Services, Page::Vms, Page::Power];
        if delta == 0 {
            self
        } else {
            PAGES[(self.index() as i32 + delta).rem_euclid(PAGES.len() as i32) as usize]
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Overview => 0,
            Self::Services => 1,
            Self::Vms => 2,
            Self::Power => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    Reboot,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    None,
    Confirm(PowerAction),
    Executing(PowerAction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitTarget {
    Reboot,
    Shutdown,
    Cancel,
    Confirm(PowerAction),
}

pub fn draw(renderer: &Renderer, data: &SystemData, page: Page, scroll_y: i32, overlay: Overlay) {
    renderer.set_origin_x(0);
    renderer.rect(0, 0, renderer.width(), renderer.height(), BG);
    draw_page(renderer, data, page, scroll_y);
    draw_page_dots(renderer, page);
    if overlay != Overlay::None {
        draw_overlay(renderer, overlay);
    }
    renderer.present();
}

/// Refresh only values that can change in the fast 500 ms sample. Static
/// layout remains in the renderer's retained buffer, so the panel never shows
/// a blank full-screen intermediate frame while gauges, network values, or
/// storage bars are updated.
pub fn draw_dynamic(renderer: &Renderer, data: &SystemData, page: Page, scroll_y: i32) {
    renderer.set_origin_x(0);
    let offset = -scroll_y.clamp(0, max_scroll(data, page, renderer.height()));
    if visible(renderer, HEADER_Y + offset, 62) {
        clear_region(renderer, 0, HEADER_Y + offset, renderer.width() as i32, 62);
        draw_header(renderer, data, page, offset);
    }
    if page == Page::Overview {
        if visible(renderer, GAUGES_Y + offset, GAUGE_HEIGHT) {
            draw_gauge(
                renderer,
                PAGE_PADDING_X,
                GAUGES_Y + offset,
                data.cpu.percent,
                "CPU",
                &format!(
                    "{}℃ · {:.1}G",
                    data.cpu.temperature_c.unwrap_or(0.0).round(),
                    data.cpu.freq_mhz.unwrap_or(0.0) / 1000.0
                ),
                BLUE,
            );
            draw_gauge(
                renderer,
                194,
                GAUGES_Y + offset,
                data.memory.percent,
                "内存",
                &format!("{:.1}G / {:.1}G", data.memory.used_gb, data.memory.total_gb),
                PURPLE,
            );
        }
        if visible(renderer, NETWORK_Y + offset, NETWORK_HEIGHT) {
            draw_network(renderer, data, NETWORK_Y + offset);
        }
        let storage_y = STORAGE_Y + offset;
        if visible(renderer, storage_y, storage_height(data)) {
            draw_storage(renderer, data, storage_y);
        }
    }
    renderer.present();
}

fn clear_region(renderer: &Renderer, x: i32, y: i32, width: i32, height: i32) {
    let top = y.max(0);
    let bottom = (y + height).min(renderer.height() as i32);
    if bottom > top {
        renderer.rect(x, top, width.max(0) as u32, (bottom - top) as u32, BG);
    }
}

pub fn draw_swipe(
    renderer: &Renderer,
    data: &SystemData,
    page: Page,
    scroll: [i32; 4],
    drag_x: i32,
) {
    let width = renderer.width() as i32;
    let drag_x = drag_x.clamp(-width, width);
    if drag_x == 0 {
        draw(renderer, data, page, scroll[page.index()], Overlay::None);
        return;
    }
    let direction = if drag_x < 0 { 1 } else { -1 };
    let next = page.shifted(direction);
    let next_x = if drag_x < 0 {
        width + drag_x
    } else {
        -width + drag_x
    };

    renderer.set_origin_x(0);
    renderer.rect(0, 0, renderer.width(), renderer.height(), BG);
    renderer.set_origin_x(drag_x);
    draw_page(renderer, data, page, scroll[page.index()]);
    renderer.set_origin_x(next_x);
    draw_page(renderer, data, next, scroll[next.index()]);
    renderer.set_origin_x(0);
    draw_page_dots(renderer, page);
    renderer.present();
}

pub fn max_scroll(data: &SystemData, page: Page, viewport_height: u32) -> i32 {
    (content_height(data, page) - viewport_height as i32).max(0)
}

pub fn hit_test(
    _data: &SystemData,
    page: Page,
    scroll_y: i32,
    overlay: Overlay,
    x: i32,
    y: i32,
) -> Option<HitTarget> {
    if let Overlay::Confirm(action) = overlay {
        if inside(x, y, 46, MODAL_BUTTON_Y, 136, 84) {
            return Some(HitTarget::Cancel);
        }
        if inside(x, y, 195, MODAL_BUTTON_Y, 135, 84) {
            return Some(HitTarget::Confirm(action));
        }
        return None;
    }
    if overlay != Overlay::None || page != Page::Power {
        return None;
    }
    let power_y = SERVICES_Y - scroll_y;
    if inside(x, y, 30, power_y + 59, 316, 96) {
        Some(HitTarget::Reboot)
    } else if inside(x, y, 30, power_y + 167, 316, 96) {
        Some(HitTarget::Shutdown)
    } else {
        None
    }
}

fn draw_page(renderer: &Renderer, data: &SystemData, page: Page, scroll_y: i32) {
    let scroll_y = scroll_y.clamp(0, max_scroll(data, page, renderer.height()));
    let offset = -scroll_y;
    match page {
        Page::Overview => draw_overview(renderer, data, offset),
        Page::Services => draw_services_page(renderer, data, offset),
        Page::Vms => draw_vms_page(renderer, data, offset),
        Page::Power => draw_power_page(renderer, data, offset),
    }
}

fn draw_header(renderer: &Renderer, data: &SystemData, page: Page, offset: i32) {
    let (icon, title) = match page {
        Page::Overview => (UiIcon::Overview, "概况"),
        Page::Services => (UiIcon::Settings, "服务"),
        Page::Vms => (UiIcon::Monitor, "虚拟机"),
        Page::Power => (UiIcon::Warning, "电源操作"),
    };
    let band_y = HEADER_Y + offset;
    let band_h = 56;
    draw_icon(
        renderer,
        icon,
        PAGE_PADDING_X + 2,
        band_y + (band_h - 40) / 2,
        40,
        CYAN,
    );
    renderer.text_bold_in_rect(72, band_y, band_h, title, 8, CYAN);
    if page == Page::Overview {
        let uptime = format!(
            "{}天 {}时 {}分",
            data.uptime.days, data.uptime.hours, data.uptime.minutes
        );
        renderer.text_right_in_rect(362, band_y, band_h, &uptime, 4, TEXT_MUTED);
    }
    renderer.rect(PAGE_PADDING_X, 75 + offset, PAGE_WIDTH as u32, 1, LINE);
}

fn draw_overview(renderer: &Renderer, data: &SystemData, offset: i32) {
    if visible(renderer, HEADER_Y + offset, 62) {
        draw_header(renderer, data, Page::Overview, offset);
    }
    if visible(renderer, GAUGES_Y + offset, GAUGE_HEIGHT) {
        draw_gauge(
            renderer,
            PAGE_PADDING_X,
            GAUGES_Y + offset,
            data.cpu.percent,
            "CPU",
            &format!(
                "{}℃ · {:.1}G",
                data.cpu.temperature_c.unwrap_or(0.0).round(),
                data.cpu.freq_mhz.unwrap_or(0.0) / 1000.0
            ),
            BLUE,
        );
        draw_gauge(
            renderer,
            194,
            GAUGES_Y + offset,
            data.memory.percent,
            "内存",
            &format!("{:.1}G / {:.1}G", data.memory.used_gb, data.memory.total_gb),
            PURPLE,
        );
    }
    if visible(renderer, NETWORK_Y + offset, NETWORK_HEIGHT) {
        draw_network(renderer, data, NETWORK_Y + offset);
    }
    let storage_y = STORAGE_Y + offset;
    if visible(renderer, storage_y, storage_height(data)) {
        draw_storage(renderer, data, storage_y);
    }
}

fn draw_gauge(
    renderer: &Renderer,
    x: i32,
    y: i32,
    percent: f64,
    label: &str,
    detail: &str,
    color: u32,
) {
    card(renderer, x, y, 169, GAUGE_HEIGHT as u32, LINE);
    let center = x + 84;
    renderer.ring_arc(
        center as f64,
        (y + 88) as f64,
        70.0,
        12.0,
        -90.0,
        360.0,
        TRACK,
    );
    renderer.ring_arc(
        center as f64,
        (y + 88) as f64,
        70.0,
        12.0,
        -90.0,
        percent.clamp(0.0, 100.0) * 3.6,
        color,
    );
    renderer.text_center_bold_in_rect(
        center,
        y + 53,
        38,
        &format!("{:.0}", percent.clamp(0.0, 100.0)),
        5,
        TEXT,
    );
    renderer.text_center_bold_in_rect(center, y + 95, 28, label, 1, DIM);
    renderer.text_center_in_rect(center, y + 166, 30, detail, 1, TEXT_MUTED);
}

fn draw_network(renderer: &Renderer, data: &SystemData, y: i32) {
    card(
        renderer,
        PAGE_PADDING_X,
        y,
        PAGE_WIDTH as u32,
        NETWORK_HEIGHT as u32,
        LINE,
    );
    block_header(renderer, y, UiIcon::Network, "网络", BLUE);

    let network = pick_net(&data.network);
    if let Some(network) = network {
        let iface = fit_text(renderer, &network.name, 3, 188);
        let iface_w = renderer.text_width(&iface, 3) as i32 + 20;
        renderer.rounded_rect_bordered(138, y + 17, iface_w as u32, 30, 8, CARD_ALT, DIVIDER);
        renderer.text_center_bold_in_rect(138 + iface_w / 2, y + 17, 30, &iface, 3, TEXT_MUTED);
    }
    renderer.rounded_rect_bordered(
        30,
        y + NETWORK_SPEED_Y,
        152,
        NETWORK_SPEED_HEIGHT as u32,
        12,
        CARD_ALT,
        DIVIDER,
    );
    renderer.rounded_rect_bordered(
        194,
        y + NETWORK_SPEED_Y,
        152,
        NETWORK_SPEED_HEIGHT as u32,
        12,
        CARD_ALT,
        DIVIDER,
    );
    let (rx, tx, ip) = if let Some(network) = network {
        (
            network.rx_speed,
            network.tx_speed,
            network.ipv4.first().map(String::as_str).unwrap_or("--"),
        )
    } else {
        (0.0, 0.0, "--")
    };
    // Arrow fixed at the left, unit fixed at the right; the number is
    // right-aligned towards the unit so the arrow never shifts with the
    // width of the value.
    draw_speed(
        renderer,
        30,
        y + NETWORK_SPEED_Y,
        152,
        NETWORK_SPEED_HEIGHT,
        "↓",
        rx,
        GREEN,
    );
    draw_speed(
        renderer,
        194,
        y + NETWORK_SPEED_Y,
        152,
        NETWORK_SPEED_HEIGHT,
        "↑",
        tx,
        ORANGE,
    );
    renderer.rect(30, y + NETWORK_DIVIDER_Y, 316, 1, DIVIDER);
    renderer.rounded_rect_bordered(
        30,
        y + NETWORK_IP_Y,
        38,
        NETWORK_IP_HEIGHT as u32,
        8,
        0x00122E33,
        0x00235C63,
    );
    renderer.text_center_bold_in_rect(49, y + NETWORK_IP_Y, NETWORK_IP_HEIGHT, "IP", 2, CYAN);
    renderer.text_in_rect(
        78,
        y + NETWORK_IP_Y,
        NETWORK_IP_HEIGHT,
        &fit_text(renderer, ip, 4, 260),
        4,
        TEXT,
    );
}

fn draw_speed(
    renderer: &Renderer,
    box_x: i32,
    box_y: i32,
    box_width: i32,
    box_height: i32,
    arrow: &str,
    speed: f64,
    arrow_color: u32,
) {
    const ARROW_RIGHT: i32 = 19;
    const GAP: i32 = 6;
    const VALUE_SCALE: u32 = 2;
    let (number, unit) = split_speed(speed);
    // Crisp vector arrow fixed at the left of the box, vertically centered.
    let arrow_cx = box_x as f64 + 14.0;
    let cy = box_y as f64 + box_height as f64 * 0.5;
    let top = cy - 8.0;
    let bot = cy + 8.0;
    renderer.line_aa(arrow_cx, top, arrow_cx, bot, 2.3, arrow_color);
    if arrow == "↓" {
        renderer.line_aa(arrow_cx - 4.6, bot - 4.8, arrow_cx, bot, 2.3, arrow_color);
        renderer.line_aa(arrow_cx + 4.6, bot - 4.8, arrow_cx, bot, 2.3, arrow_color);
    } else {
        renderer.line_aa(arrow_cx - 4.6, top + 4.8, arrow_cx, top, 2.3, arrow_color);
        renderer.line_aa(arrow_cx + 4.6, top + 4.8, arrow_cx, top, 2.3, arrow_color);
    }
    // Unit is fixed at the right of the box, the number right-aligned to it.
    let unit_w = renderer.text_width(&unit, VALUE_SCALE) as i32;
    let unit_x = box_x + box_width - 8 - unit_w;
    let number_w = renderer.text_width(&number, VALUE_SCALE) as i32;
    let number_x = (unit_x - GAP - number_w).max(box_x + ARROW_RIGHT + GAP);
    renderer.text_bold_in_rect(number_x, box_y, box_height, &number, VALUE_SCALE, TEXT);
    renderer.text_in_rect(unit_x, box_y, box_height, &unit, VALUE_SCALE, TEXT_MUTED);
}

fn draw_storage(renderer: &Renderer, data: &SystemData, y: i32) {
    let height = storage_height(data);
    card(
        renderer,
        PAGE_PADDING_X,
        y,
        PAGE_WIDTH as u32,
        height as u32,
        LINE,
    );
    block_header(renderer, y, UiIcon::Storage, "存储", BLUE);
    renderer.rect(30, y + 58, 316, 1, DIVIDER);
    let mut row_y = y + 59;
    if data.disks.is_empty() {
        renderer.text_center_in_rect(188, y + 58, height - 58, "无数据", 4, DIM);
        return;
    }
    for (index, disk) in data.disks.iter().enumerate() {
        let row_height = disk_row_height(disk);
        if visible(renderer, row_y, row_height) {
            draw_disk(renderer, disk, row_y, index > 0);
        }
        row_y += row_height;
    }
}

fn draw_disk(renderer: &Renderer, disk: &DiskHealth, y: i32, separator: bool) {
    if separator {
        renderer.rect(30, y, 316, 1, DIVIDER);
    }
    let title = if disk.model.trim().is_empty() {
        disk.name.as_str()
    } else {
        disk.model.as_str()
    };
    renderer.text_bold_in_rect(30, y + 8, 32, &fit_text(renderer, title, 3, 316), 3, TEXT);

    let (type_label, type_bg, type_border, type_fg) = if disk.disk_type == "emmc" {
        ("eMMC", 0x00142538, 0x00234466, BLUE)
    } else if disk.role == "ssd" || disk.disk_type == "nvme" || disk.disk_type == "ssd" {
        ("SSD", 0x00132C1E, 0x00225438, GREEN)
    } else if disk.role == "hdd" {
        ("HDD", 0x00302114, 0x005A3B20, ORANGE)
    } else {
        ("DISK", 0x00132C1E, 0x00225438, GREEN)
    };
    let mut badge_x = 30;
    badge_x += badge(
        renderer,
        badge_x,
        y + 46,
        &format!("{} {}", type_label, disk.size),
        type_bg,
        type_border,
        type_fg,
    );
    if let Some(health) = &disk.health {
        let (label, bg, border, fg) = match health.to_ascii_uppercase().as_str() {
            "PASSED" => ("正常", 0x00122B1B, 0x00225432, GREEN),
            "WARNING" => ("注意", 0x00302A13, 0x005C4F20, YELLOW),
            _ => ("告警", 0x00321517, 0x0062272A, RED),
        };
        badge_x += badge(renderer, badge_x, y + 46, label, bg, border, fg);
    }
    if disk.role == "system" {
        badge(
            renderer,
            badge_x,
            y + 46,
            "系统",
            0x00122A2E,
            0x00205259,
            CYAN,
        );
    }

    let mut meta = Vec::new();
    if let Some(hours) = disk.power_on_hours {
        meta.push(format!("{:.0}h", hours));
    }
    if let Some(temperature) = disk.temperature {
        meta.push(format!("{:.0}℃", temperature));
    }
    if let Some(sectors) = disk.reallocated_sectors {
        meta.push(format!("坏道{}", sectors));
    }
    if let Some((low, high)) = disk.life_range {
        // eMMC: EXT_CSD life_time bucket, e.g. 10~20% of rated life used.
        meta.push(format!("已耗{}~{}%", low, high));
    } else if let Some(wear) = disk.percent_used {
        meta.push(format!("损耗{:.1}%", wear));
    }
    renderer.text_in_rect(
        30,
        y + 82,
        34,
        &fit_text(renderer, &meta.join(" · "), 3, 316),
        3,
        TEXT_MUTED,
    );

    if !disk.mounts.is_empty() {
        let (percent, usage) = aggregate_usage(disk);
        renderer.rounded_progress_bar(
            30,
            y + 126,
            316,
            40,
            10,
            percent,
            TRACK,
            DIVIDER,
            bar_color(percent),
        );
        renderer.text_right_bold_in_rect(332, y + 126, 40, &usage, 2, TEXT);
    }
}

fn draw_services_page(renderer: &Renderer, data: &SystemData, offset: i32) {
    if visible(renderer, HEADER_Y + offset, 62) {
        draw_header(renderer, data, Page::Services, offset);
    }
    let (services_y, docker_y) = service_layout(data);
    let services_height =
        BLOCK_BASE_HEIGHT + data.services.len().max(1) as i32 * SERVICE_ROW_HEIGHT;
    let docker_height = BLOCK_BASE_HEIGHT + data.docker.len().max(1) as i32 * DOCKER_ROW_HEIGHT;
    if visible(renderer, services_y + offset, services_height) {
        draw_service_block(renderer, data, services_y + offset);
    }
    if visible(renderer, docker_y + offset, docker_height) {
        draw_docker_block(renderer, data, docker_y + offset);
    }
}

fn draw_vms_page(renderer: &Renderer, data: &SystemData, offset: i32) {
    if visible(renderer, HEADER_Y + offset, 62) {
        draw_header(renderer, data, Page::Vms, offset);
    }
    let vms_height = BLOCK_BASE_HEIGHT + data.vms.len().max(1) as i32 * VM_ROW_HEIGHT;
    if visible(renderer, SERVICES_Y + offset, vms_height) {
        draw_vm_block(renderer, data, SERVICES_Y + offset);
    }
}

fn draw_power_page(renderer: &Renderer, data: &SystemData, offset: i32) {
    if visible(renderer, HEADER_Y + offset, 62) {
        draw_header(renderer, data, Page::Power, offset);
    }
    if visible(renderer, SERVICES_Y + offset, POWER_BLOCK_HEIGHT) {
        draw_power_block(renderer, SERVICES_Y + offset);
    }
}

fn draw_service_block(renderer: &Renderer, data: &SystemData, y: i32) {
    let height = BLOCK_BASE_HEIGHT + data.services.len().max(1) as i32 * SERVICE_ROW_HEIGHT;
    card(
        renderer,
        PAGE_PADDING_X,
        y,
        PAGE_WIDTH as u32,
        height as u32,
        LINE,
    );
    block_header(renderer, y, UiIcon::Core, "核心服务", BLUE);
    renderer.rect(30, y + 58, 316, 1, DIVIDER);
    if data.services.is_empty() {
        renderer.text_center_in_rect(188, y + 58, height - 58, "无数据", 4, DIM);
        return;
    }
    for (index, service) in data.services.iter().enumerate() {
        let row_y = y + 59 + index as i32 * SERVICE_ROW_HEIGHT;
        if !visible(renderer, row_y, SERVICE_ROW_HEIGHT) {
            continue;
        }
        if index > 0 {
            renderer.rect(30, row_y, 316, 1, DIVIDER);
        }
        renderer.text_bold_in_rect(
            30,
            row_y + 1,
            SERVICE_ROW_HEIGHT - 2,
            &fit_text(renderer, &service.name, 5, 210),
            5,
            TEXT,
        );
        status_tag(
            renderer,
            row_y + (SERVICE_ROW_HEIGHT - 38) / 2,
            if service.active { "活跃" } else { "停用" },
            service.active,
        );
    }
}

fn draw_docker_block(renderer: &Renderer, data: &SystemData, y: i32) {
    let height = BLOCK_BASE_HEIGHT + data.docker.len().max(1) as i32 * DOCKER_ROW_HEIGHT;
    card(
        renderer,
        PAGE_PADDING_X,
        y,
        PAGE_WIDTH as u32,
        height as u32,
        LINE,
    );
    block_header(renderer, y, UiIcon::Docker, "Docker", BLUE);
    renderer.rect(30, y + 58, 316, 1, DIVIDER);
    if data.docker.is_empty() {
        renderer.text_center_in_rect(188, y + 58, height - 58, "无容器", 4, DIM);
        return;
    }
    for (index, container) in data.docker.iter().enumerate() {
        let row_y = y + 59 + index as i32 * DOCKER_ROW_HEIGHT;
        if !visible(renderer, row_y, DOCKER_ROW_HEIGHT) {
            continue;
        }
        let running = container.state.eq_ignore_ascii_case("running");
        if index > 0 {
            renderer.rect(30, row_y, 316, 1, DIVIDER);
        }
        renderer.text_bold_in_rect(
            30,
            row_y,
            DOCKER_ROW_HEIGHT,
            &fit_text(renderer, &container.names, 5, 210),
            5,
            TEXT,
        );
        status_tag(
            renderer,
            row_y + (DOCKER_ROW_HEIGHT - 38) / 2,
            if running { "运行" } else { "停止" },
            running,
        );
    }
}

fn draw_vm_block(renderer: &Renderer, data: &SystemData, y: i32) {
    let height = BLOCK_BASE_HEIGHT + data.vms.len().max(1) as i32 * VM_ROW_HEIGHT;
    card(
        renderer,
        PAGE_PADDING_X,
        y,
        PAGE_WIDTH as u32,
        height as u32,
        LINE,
    );
    block_header(renderer, y, UiIcon::Monitor, "虚拟机", BLUE);
    renderer.rect(30, y + 58, 316, 1, DIVIDER);
    if data.vms.is_empty() {
        renderer.text_center_in_rect(188, y + 58, height - 58, "无虚拟机", 4, DIM);
        return;
    }
    for (index, vm) in data.vms.iter().enumerate() {
        let row_y = y + 59 + index as i32 * VM_ROW_HEIGHT;
        if !visible(renderer, row_y, VM_ROW_HEIGHT) {
            continue;
        }
        let running = vm.state.eq_ignore_ascii_case("running");
        if index > 0 {
            renderer.rect(30, row_y, 316, 1, DIVIDER);
        }
        renderer.text_bold_in_rect(
            30,
            row_y + 10,
            38,
            &fit_text(renderer, &vm.name, 5, 200),
            5,
            TEXT,
        );
        renderer.text_in_rect(30, row_y + 48, 32, &format!("ID {}", vm.id), 2, TEXT_MUTED);
        let state_label = if running {
            "运行"
        } else if vm.state.eq_ignore_ascii_case("shut off") {
            "停止"
        } else {
            &vm.state
        };
        status_tag(
            renderer,
            row_y + (VM_ROW_HEIGHT - 38) / 2,
            state_label,
            running,
        );
    }
}

fn draw_power_block(renderer: &Renderer, y: i32) {
    card(
        renderer,
        PAGE_PADDING_X,
        y,
        PAGE_WIDTH as u32,
        POWER_BLOCK_HEIGHT as u32,
        0x0056292D,
    );
    block_header(renderer, y, UiIcon::Warning, "电源操作", ORANGE);

    renderer.rounded_rect_bordered(30, y + 59, 316, 96, 16, REBOOT_BG, REBOOT_BORDER);
    draw_icon(renderer, UiIcon::Restart, 128, y + 91, 32, 0x00FFFFFF);
    renderer.text_bold_in_rect(172, y + 59, 96, "重启", 7, 0x00FFFFFF);

    renderer.rounded_rect_bordered(30, y + 167, 316, 96, 16, SHUTDOWN_BG, SHUTDOWN_BORDER);
    draw_icon(renderer, UiIcon::Power, 128, y + 199, 32, 0x00FFFFFF);
    renderer.text_bold_in_rect(172, y + 167, 96, "关机", 7, 0x00FFFFFF);
}

fn block_header(renderer: &Renderer, y: i32, icon: UiIcon, label: &str, color: u32) {
    draw_icon(renderer, icon, 30, y + 17, 30, color);
    renderer.text_bold_in_rect(70, y + 17, 30, label, 5, color);
}

#[derive(Clone, Copy)]
enum UiIcon {
    Overview,
    Settings,
    Network,
    Storage,
    Core,
    Docker,
    Monitor,
    Warning,
    Restart,
    Power,
}

fn draw_icon(renderer: &Renderer, icon: UiIcon, x: i32, y: i32, size: i32, color: u32) {
    let cx = x as f64 + size as f64 * 0.5;
    let cy = y as f64 + size as f64 * 0.5;
    let s = size as f64;
    let stroke = (s * 0.09).max(2.0);
    match icon {
        UiIcon::Overview => {
            let pad = (s * 0.06).round() as i32;
            let frame_s = (size - pad * 2) as u32;
            renderer.rounded_rect_bordered(x + pad, y + pad, frame_s, frame_s, 8, CARD_ALT, color);
            let bar_w = (size / 7).max(4) as u32;
            let base_y = y + size * 78 / 100;
            let bars = [
                (x + size * 23 / 100, (size * 30 / 100).max(6), GREEN),
                (x + size * 43 / 100, (size * 50 / 100).max(8), color),
                (x + size * 63 / 100, (size * 39 / 100).max(7), BLUE),
            ];
            for (bx, bh, bc) in bars {
                renderer.rounded_rect(bx, base_y - bh, bar_w, bh as u32, 2, bc);
            }
        }
        UiIcon::Settings => {
            let r_outer = s * 0.31;
            let r_tooth_in = s * 0.27;
            let r_tooth_out = s * 0.44;
            let tooth_w = (s * 0.13).max(3.0);
            for step in 0..8 {
                let angle = (step as f64) * std::f64::consts::FRAC_PI_4;
                let (sin_a, cos_a) = angle.sin_cos();
                renderer.line_aa(
                    cx + r_tooth_in * cos_a,
                    cy + r_tooth_in * sin_a,
                    cx + r_tooth_out * cos_a,
                    cy + r_tooth_out * sin_a,
                    tooth_w,
                    color,
                );
            }
            renderer.ring_arc(cx, cy, r_outer, s * 0.13, 0.0, 360.0, color);
            renderer.circle_aa(cx, cy, s * 0.12, BG);
        }
        UiIcon::Network => {
            let r = s * 0.44;
            renderer.ring_arc(cx, cy, r, 2.2, 0.0, 360.0, color);
            renderer.line_aa(cx - r + 1.5, cy, cx + r - 1.5, cy, 1.8, color);
            renderer.line_aa(cx, cy - r + 1.5, cx, cy + r - 1.5, 1.8, color);
            let lat_y = r * 0.48;
            let lat_x = (r * r - lat_y * lat_y).sqrt() - 1.2;
            renderer.line_aa(cx - lat_x, cy - lat_y, cx + lat_x, cy - lat_y, 1.6, color);
            renderer.line_aa(cx - lat_x, cy + lat_y, cx + lat_x, cy + lat_y, 1.6, color);
            let rx = r * 0.44;
            let ry = r - 1.0;
            let segs = 14;
            for i in 0..segs {
                let t0 = (i as f64 / segs as f64) * std::f64::consts::TAU;
                let t1 = ((i + 1) as f64 / segs as f64) * std::f64::consts::TAU;
                renderer.line_aa(
                    cx + rx * t0.cos(),
                    cy + ry * t0.sin(),
                    cx + rx * t1.cos(),
                    cy + ry * t1.sin(),
                    1.6,
                    color,
                );
            }
        }
        UiIcon::Storage => {
            let bay_w = (size - 4) as u32;
            let bay_h = ((size - 8) / 2).max(10) as u32;
            let top_y = y + 3;
            let bot_y = top_y + bay_h as i32 + 2;
            for (by, led) in [(top_y, GREEN), (bot_y, CYAN)] {
                renderer.rounded_rect_bordered(x + 2, by, bay_w, bay_h, 4, CARD_ALT, color);
                let mid_y = by as f64 + bay_h as f64 * 0.5;
                renderer.line_aa(
                    x as f64 + 6.5,
                    mid_y,
                    x as f64 + s * 0.54,
                    mid_y,
                    1.8,
                    color,
                );
                renderer.circle_aa(x as f64 + s - 7.5, mid_y, 2.1, led);
            }
        }
        UiIcon::Core => {
            let pad = 6;
            let body = (size - pad * 2) as u32;
            for offset in [-5.0, 0.0, 5.0] {
                renderer.line_aa(
                    cx + offset,
                    y as f64 + 1.5,
                    cx + offset,
                    y as f64 + 5.5,
                    2.0,
                    color,
                );
                renderer.line_aa(
                    cx + offset,
                    y as f64 + s - 5.5,
                    cx + offset,
                    y as f64 + s - 1.5,
                    2.0,
                    color,
                );
                renderer.line_aa(
                    x as f64 + 1.5,
                    cy + offset,
                    x as f64 + 5.5,
                    cy + offset,
                    2.0,
                    color,
                );
                renderer.line_aa(
                    x as f64 + s - 5.5,
                    cy + offset,
                    x as f64 + s - 1.5,
                    cy + offset,
                    2.0,
                    color,
                );
            }
            renderer.rounded_rect_bordered(x + pad, y + pad, body, body, 4, CARD_ALT, color);
            renderer.rounded_rect(
                x + 11,
                y + 11,
                (size - 22) as u32,
                (size - 22) as u32,
                2,
                color,
            );
        }
        UiIcon::Docker => {
            let hull_y = y + size / 2 + 2;
            let hull_w = (size - 8) as u32;
            let hull_h = (size / 3).max(9) as u32;
            renderer.rounded_rect(x + 3, hull_y, hull_w, hull_h, 5, color);
            renderer.rect(x + 3, hull_y, hull_w.saturating_sub(2), 4, color);
            renderer.line_aa(
                x as f64 + s - 6.0,
                hull_y as f64 + 3.0,
                x as f64 + s - 2.0,
                hull_y as f64 - 4.0,
                2.5,
                color,
            );
            for (row, start_col, cols) in [(0, 1, 2), (1, 0, 3)] {
                for col in 0..cols {
                    renderer.rounded_rect(
                        x + 5 + (start_col + col) * 6,
                        hull_y - 11 + row * 5,
                        4,
                        4,
                        1,
                        color,
                    );
                }
            }
        }
        UiIcon::Monitor => {
            let screen_h = (size * 70 / 100) as u32;
            renderer.rounded_rect_bordered(
                x + 1,
                y + 2,
                (size - 2) as u32,
                screen_h,
                4,
                0x00111D2B,
                color,
            );
            let inner_y = y as f64 + 2.0 + screen_h as f64 * 0.48;
            renderer.line_aa(
                x as f64 + s * 0.24,
                inner_y - s * 0.08,
                x as f64 + s * 0.36,
                inner_y,
                stroke * 0.75,
                color,
            );
            renderer.line_aa(
                x as f64 + s * 0.24,
                inner_y + s * 0.08,
                x as f64 + s * 0.36,
                inner_y,
                stroke * 0.75,
                color,
            );
            renderer.line_aa(
                x as f64 + s * 0.44,
                inner_y + s * 0.08,
                x as f64 + s * 0.68,
                inner_y + s * 0.08,
                stroke * 0.75,
                color,
            );
            renderer.line_aa(
                cx,
                y as f64 + 2.0 + screen_h as f64,
                cx,
                y as f64 + s - 4.0,
                stroke,
                color,
            );
            renderer.line_aa(
                cx - s * 0.26,
                y as f64 + s - 3.5,
                cx + s * 0.26,
                y as f64 + s - 3.5,
                stroke,
                color,
            );
        }
        UiIcon::Warning => {
            let top_y = y as f64 + s * 0.13;
            let bot_y = y as f64 + s * 0.87;
            let left_x = x as f64 + s * 0.07;
            let right_x = x as f64 + s * 0.93;
            renderer.line_aa(cx, top_y, left_x, bot_y, stroke, color);
            renderer.line_aa(left_x, bot_y, right_x, bot_y, stroke, color);
            renderer.line_aa(right_x, bot_y, cx, top_y, stroke, color);
            renderer.line_aa(
                cx,
                y as f64 + s * 0.41,
                cx,
                y as f64 + s * 0.62,
                stroke,
                color,
            );
            renderer.circle_aa(cx, y as f64 + s * 0.75, (s * 0.055).max(1.6), color);
        }
        UiIcon::Restart => {
            let r = s * 0.42;
            let t = 3.0;
            renderer.ring_arc(cx, cy, r, t, -15.0, 293.0, color);
            let r_mid = r - t * 0.5;
            let tip_rad = 284.0_f64.to_radians();
            let tip_x = cx + r_mid * tip_rad.cos();
            let tip_y = cy + r_mid * tip_rad.sin();
            let back_x = tip_rad.sin();
            let back_y = -tip_rad.cos();
            let barb = s * 0.25;
            for delta in [-38.0_f64, 38.0_f64] {
                let (sd, cd) = delta.to_radians().sin_cos();
                let bx = back_x * cd - back_y * sd;
                let by = back_x * sd + back_y * cd;
                renderer.line_aa(
                    tip_x,
                    tip_y,
                    tip_x + bx * barb,
                    tip_y + by * barb,
                    2.6,
                    color,
                );
            }
        }
        UiIcon::Power => {
            let r = s * 0.42;
            renderer.ring_arc(cx, cy + 1.0, r, 3.0, -52.0, 284.0, color);
            renderer.line_aa(cx, y as f64 + 2.5, cx, cy - 0.5, 3.0, color);
        }
    }
}

fn draw_page_dots(renderer: &Renderer, page: Page) {
    renderer.rounded_rect_bordered(136, 928, 104, 24, 12, 0x000E141E, LINE);
    let mut x = 152;
    for index in 0..4 {
        let active = index == page.index();
        let width = if active { 24 } else { 8 };
        renderer.rounded_rect(x, 936, width, 8, 4, if active { CYAN } else { 0x00475569 });
        x += width as i32 + 8;
    }
}

fn draw_overlay(renderer: &Renderer, overlay: Overlay) {
    let action = match overlay {
        Overlay::Confirm(action) | Overlay::Executing(action) => action,
        Overlay::None => return,
    };
    let (card_border, accent_pill, btn_bg, btn_border) = match action {
        PowerAction::Reboot => (0x005C3B1E, 0x00A86220, REBOOT_BG, REBOOT_BORDER),
        PowerAction::Shutdown => (0x005C282C, 0x0094363A, SHUTDOWN_BG, SHUTDOWN_BORDER),
    };
    renderer.set_origin_x(0);
    renderer.blend_rect(0, 0, renderer.width(), renderer.height(), 0x00000000, 204);
    renderer.rounded_rect_bordered(20, 348, 336, 266, 20, CARD, card_border);
    renderer.rounded_rect(164, 360, 48, 4, 2, accent_pill);
    match overlay {
        Overlay::Confirm(PowerAction::Reboot) => {
            renderer.text_center_bold_in_rect(188, 380, 42, "确定重启 NAS?", 6, TEXT);
            renderer.text_center_in_rect(188, 432, 36, "服务将暂时中断。", 4, TEXT_MUTED);
        }
        Overlay::Confirm(PowerAction::Shutdown) => {
            renderer.text_center_bold_in_rect(188, 380, 42, "确定关闭 NAS?", 6, TEXT);
            renderer.text_center_in_rect(188, 432, 36, "需手动开机恢复。", 4, TEXT_MUTED);
        }
        Overlay::Executing(PowerAction::Reboot) => {
            renderer.text_center_bold_in_rect(188, 348, 266, "重启中...", 6, TEXT);
        }
        Overlay::Executing(PowerAction::Shutdown) => {
            renderer.text_center_bold_in_rect(188, 348, 266, "关机中...", 6, TEXT);
        }
        Overlay::None => return,
    }
    if matches!(overlay, Overlay::Confirm(_)) {
        renderer.rounded_rect_bordered(46, MODAL_BUTTON_Y, 136, 84, 16, CARD_ALT, 0x00334155);
        renderer.text_center_bold_in_rect(114, MODAL_BUTTON_Y, 84, "取消", 6, TEXT);
        renderer.rounded_rect_bordered(195, MODAL_BUTTON_Y, 135, 84, 16, btn_bg, btn_border);
        renderer.text_center_bold_in_rect(262, MODAL_BUTTON_Y, 84, "确认", 6, 0x00FFFFFF);
    }
}

fn card(renderer: &Renderer, x: i32, y: i32, width: u32, height: u32, border: u32) {
    renderer.rounded_rect_bordered(x, y, width, height, 16, CARD, border);
}

fn badge(
    renderer: &Renderer,
    x: i32,
    y: i32,
    text: &str,
    background: u32,
    border: u32,
    foreground: u32,
) -> i32 {
    let width = renderer.text_width(text, 1) as i32 + 20;
    renderer.rounded_rect_bordered(x, y, width as u32, 30, 8, background, border);
    renderer.text_center_bold_in_rect(x + width / 2, y, 30, text, 1, foreground);
    width + 5
}

fn status_tag(renderer: &Renderer, y: i32, text: &str, active: bool) {
    let text_w = renderer.text_width(text, 3) as i32;
    let width = text_w + 38;
    let x = 346 - width;
    let (bg, border, fg) = if active {
        (0x00122B1B, 0x00235933, GREEN)
    } else {
        (0x002F1416, 0x005E262A, RED)
    };
    renderer.rounded_rect_bordered(x, y, width as u32, 38, 12, bg, border);
    renderer.circle_aa(x as f64 + 14.5, y as f64 + 19.0, 3.2, fg);
    renderer.text_center_bold_in_rect(x + 26 + text_w / 2, y, 38, text, 3, fg);
}

fn storage_height(data: &SystemData) -> i32 {
    80 + data.disks.iter().map(disk_row_height).sum::<i32>()
}

fn disk_row_height(disk: &DiskHealth) -> i32 {
    if disk.mounts.is_empty() {
        DISK_ROW_WITHOUT_USAGE
    } else {
        DISK_ROW_WITH_USAGE
    }
}

fn service_layout(data: &SystemData) -> (i32, i32) {
    let services_height =
        BLOCK_BASE_HEIGHT + data.services.len().max(1) as i32 * SERVICE_ROW_HEIGHT;
    (SERVICES_Y, SERVICES_Y + services_height + BLOCK_GAP)
}

fn vms_block_height(data: &SystemData) -> i32 {
    BLOCK_BASE_HEIGHT + data.vms.len().max(1) as i32 * VM_ROW_HEIGHT
}

fn content_height(data: &SystemData, page: Page) -> i32 {
    match page {
        Page::Overview => STORAGE_Y + storage_height(data) + 70,
        Page::Services => {
            service_layout(data).1
                + BLOCK_BASE_HEIGHT
                + data.docker.len().max(1) as i32 * DOCKER_ROW_HEIGHT
                + 70
        }
        Page::Vms => SERVICES_Y + vms_block_height(data) + 70,
        Page::Power => SERVICES_Y + POWER_BLOCK_HEIGHT + 70,
    }
}

fn aggregate_usage(disk: &DiskHealth) -> (f64, String) {
    let total: f64 = disk.mounts.iter().map(|mount| mount.total_gb).sum();
    let used: f64 = disk.mounts.iter().map(|mount| mount.used_gb).sum();
    let percent = if total > 0.0 {
        used / total * 100.0
    } else {
        0.0
    };
    (
        percent,
        format!(
            "{} / {}  {:.1}%",
            format_capacity(used),
            format_capacity((total - used).max(0.0)),
            percent
        ),
    )
}

fn format_capacity(value: f64) -> String {
    if value >= 1000.0 {
        format!("{:.1}T", value / 1000.0)
    } else {
        format!("{:.1}G", value)
    }
}

fn pick_net(networks: &[NetworkIface]) -> Option<&NetworkIface> {
    networks
        .iter()
        .filter(|item| {
            item.is_up
                && !item.ipv4.is_empty()
                && !item.name.starts_with("lo")
                && !item.name.starts_with("vnet")
                && !item.name.contains("ovs")
        })
        .max_by_key(|item| item.rx_bytes + item.tx_bytes)
}

fn split_speed(value: f64) -> (String, String) {
    if value >= 1_000_000_000.0 {
        (
            format!("{:.1}", value / 1_000_000_000.0),
            "GB/s".to_string(),
        )
    } else if value >= 1_000_000.0 {
        (format!("{:.1}", value / 1_000_000.0), "MB/s".to_string())
    } else if value >= 1_000.0 {
        (
            format!("{:.0}", (value / 1_000.0).round()),
            "KB/s".to_string(),
        )
    } else if value >= 1.0 {
        (format!("{:.0}", value.round()), "B/s".to_string())
    } else {
        ("0".to_string(), "B/s".to_string())
    }
}

fn bar_color(percent: f64) -> u32 {
    if percent >= 90.0 {
        0x00A62C2B
    } else if percent >= 75.0 {
        0x009E5B13
    } else {
        0x001E5694
    }
}

fn fit_text(renderer: &Renderer, value: &str, scale: u32, maximum_width: u32) -> String {
    if renderer.text_width(value, scale) <= maximum_width {
        return value.to_string();
    }
    let suffix = "...";
    let suffix_width = renderer.text_width(suffix, scale);
    let mut result = String::new();
    for ch in value.chars() {
        let mut candidate = result.clone();
        candidate.push(ch);
        if renderer.text_width(&candidate, scale) + suffix_width > maximum_width {
            break;
        }
        result.push(ch);
    }
    result.push_str(suffix);
    result
}

fn inside(x: i32, y: i32, left: i32, top: i32, width: i32, height: i32) -> bool {
    x >= left && x < left + width && y >= top && y < top + height
}

fn visible(renderer: &Renderer, y: i32, height: i32) -> bool {
    y < renderer.height() as i32 && y.saturating_add(height) > 0
}

#[cfg(test)]
mod tests {
    use super::{hit_test, split_speed, HitTarget, Overlay, Page, PowerAction, SERVICES_Y};
    use crate::metrics::SystemData;

    #[test]
    fn pages_wrap_in_both_directions() {
        assert_eq!(Page::Overview.shifted(1), Page::Services);
        assert_eq!(Page::Services.shifted(1), Page::Vms);
        assert_eq!(Page::Vms.shifted(1), Page::Power);
        assert_eq!(Page::Power.shifted(1), Page::Overview);
        assert_eq!(Page::Overview.shifted(-1), Page::Power);
        assert_eq!(Page::Services.shifted(-1), Page::Overview);
        assert_eq!(Page::Power.shifted(0), Page::Power);
    }

    #[test]
    fn modal_buttons_are_the_only_confirm_targets() {
        let data = SystemData::default();
        let overlay = Overlay::Confirm(PowerAction::Reboot);
        assert_eq!(
            hit_test(&data, Page::Power, 0, overlay, 262, 540),
            Some(HitTarget::Confirm(PowerAction::Reboot))
        );
        assert_eq!(
            hit_test(&data, Page::Power, 0, overlay, 114, 540),
            Some(HitTarget::Cancel)
        );
        assert_eq!(hit_test(&data, Page::Power, 0, overlay, 188, 450), None);
    }

    #[test]
    fn power_buttons_match_master_layout() {
        let data = SystemData::default();
        let power_y = SERVICES_Y;
        assert_eq!(
            hit_test(&data, Page::Power, 0, Overlay::None, 188, power_y + 90),
            Some(HitTarget::Reboot)
        );
        assert_eq!(
            hit_test(&data, Page::Power, 0, Overlay::None, 188, power_y + 210),
            Some(HitTarget::Shutdown)
        );
        assert_eq!(
            hit_test(&data, Page::Vms, 0, Overlay::None, 188, power_y + 90),
            None
        );
    }

    #[test]
    fn speed_units_are_explicit_and_stable() {
        assert_eq!(split_speed(0.0), ("0".into(), "B/s".into()));
        assert_eq!(split_speed(850.0), ("850".into(), "B/s".into()));
        assert_eq!(split_speed(12_500.0), ("13".into(), "KB/s".into()));
        assert_eq!(split_speed(2_500_000.0), ("2.5".into(), "MB/s".into()));
    }

    #[test]
    fn renders_all_pages_and_overlays_cleanly() {
        use super::{draw, draw_dynamic, draw_swipe};
        use crate::metrics::{
            CpuData, DiskHealth, DiskMount, DockerContainer, MemoryData, NetworkIface,
            ServiceStatus, UptimeData, VirtualMachine,
        };
        use crate::render::Renderer;

        let mut fb = vec![0u8; 376 * 960 * 4];
        let renderer = Renderer::new(fb.as_mut_ptr(), 376, 960, 376 * 4);
        let data = SystemData {
            cpu: CpuData {
                percent: 27.0,
                freq_mhz: Some(2400.0),
                temperature_c: Some(52.0),
            },
            memory: MemoryData {
                total_gb: 16.0,
                used_gb: 8.6,
                percent: 53.8,
            },
            disks: vec![
                DiskHealth {
                    name: "mmcblk0".into(),
                    size: "233G".into(),
                    model: "Y0S256".into(),
                    health: Some("PASSED".into()),
                    temperature: None,
                    power_on_hours: None,
                    percent_used: None,
                    life_range: Some((10, 20)),
                    reallocated_sectors: None,
                    disk_type: "emmc".into(),
                    role: "system".into(),
                    mounts: vec![DiskMount {
                        mount: "/".into(),
                        total_gb: 228.3,
                        used_gb: 23.7,
                    }],
                },
                DiskHealth {
                    name: "nvme0n1".into(),
                    size: "1.9T".into(),
                    model: "ZHITAI TiPlus7100 2TB".into(),
                    health: Some("WARNING".into()),
                    temperature: Some(46.0),
                    power_on_hours: Some(24054.0),
                    percent_used: Some(1.0),
                    life_range: None,
                    reallocated_sectors: None,
                    disk_type: "nvme".into(),
                    role: "ssd".into(),
                    mounts: vec![DiskMount {
                        mount: "/mnt/nvme".into(),
                        total_gb: 1900.0,
                        used_gb: 1560.0,
                    }],
                },
                DiskHealth {
                    name: "sda".into(),
                    size: "14.6T".into(),
                    model: "WDC WD160EDGZ".into(),
                    health: Some("FAILED".into()),
                    temperature: Some(39.0),
                    power_on_hours: Some(12800.0),
                    percent_used: None,
                    life_range: None,
                    reallocated_sectors: Some(2),
                    disk_type: "hdd".into(),
                    role: "hdd".into(),
                    mounts: vec![DiskMount {
                        mount: "/mnt/pool".into(),
                        total_gb: 14600.0,
                        used_gb: 13580.0,
                    }],
                },
            ],
            network: vec![NetworkIface {
                name: "enp2s0".into(),
                is_up: true,
                rx_bytes: 1_000_000,
                tx_bytes: 500_000,
                rx_speed: 285_600_000.0,
                tx_speed: 12_800_000.0,
                ipv4: vec!["192.168.0.10".into()],
            }],
            docker: vec![
                DockerContainer {
                    names: "immich-server".into(),
                    state: "running".into(),
                },
                DockerContainer {
                    names: "qbittorrent".into(),
                    state: "exited".into(),
                },
            ],
            vms: vec![
                VirtualMachine {
                    id: "1".into(),
                    name: "openwrt-gateway".into(),
                    state: "running".into(),
                },
                VirtualMachine {
                    id: "-".into(),
                    name: "win11-ltsc".into(),
                    state: "shut off".into(),
                },
            ],
            services: vec![
                ServiceStatus {
                    name: "docker".into(),
                    active: true,
                },
                ServiceStatus {
                    name: "smbd".into(),
                    active: false,
                },
            ],
            uptime: UptimeData {
                days: 12,
                hours: 6,
                minutes: 42,
            },
            ..SystemData::default()
        };

        for page in [Page::Overview, Page::Services, Page::Vms, Page::Power] {
            draw(&renderer, &data, page, 0, Overlay::None);
            draw_dynamic(&renderer, &data, page, 24);
            draw_swipe(&renderer, &data, page, [0, 20, 0, 0], -96);
        }
        for overlay in [
            Overlay::Confirm(PowerAction::Reboot),
            Overlay::Confirm(PowerAction::Shutdown),
            Overlay::Executing(PowerAction::Reboot),
            Overlay::Executing(PowerAction::Shutdown),
        ] {
            draw(&renderer, &data, Page::Power, 0, overlay);
        }

        if let Ok(dir) = std::env::var("R1_PANEL_SAMPLE_OUT") {
            let dir = std::path::PathBuf::from(dir);
            draw(&renderer, &data, Page::Overview, 0, Overlay::None);
            renderer
                .save_bmp(dir.join("mock-overview-top.bmp"))
                .unwrap();
            draw(&renderer, &data, Page::Overview, 234, Overlay::None);
            renderer
                .save_bmp(dir.join("mock-overview-disks.bmp"))
                .unwrap();
            draw(&renderer, &data, Page::Services, 0, Overlay::None);
            renderer.save_bmp(dir.join("mock-services.bmp")).unwrap();
            draw(&renderer, &data, Page::Vms, 0, Overlay::None);
            renderer.save_bmp(dir.join("mock-vms.bmp")).unwrap();
            draw(&renderer, &data, Page::Power, 0, Overlay::None);
            renderer.save_bmp(dir.join("mock-power.bmp")).unwrap();
            draw(
                &renderer,
                &data,
                Page::Power,
                0,
                Overlay::Confirm(PowerAction::Reboot),
            );
            renderer
                .save_bmp(dir.join("mock-modal-reboot.bmp"))
                .unwrap();
            draw(
                &renderer,
                &data,
                Page::Power,
                0,
                Overlay::Confirm(PowerAction::Shutdown),
            );
            renderer
                .save_bmp(dir.join("mock-modal-shutdown.bmp"))
                .unwrap();
            draw(
                &renderer,
                &data,
                Page::Power,
                0,
                Overlay::Executing(PowerAction::Reboot),
            );
            renderer.save_bmp(dir.join("mock-executing.bmp")).unwrap();
        }
    }
}
