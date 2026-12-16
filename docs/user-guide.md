# Drakey user guide / Hướng dẫn sử dụng Drakey

This guide describes the tools that exist in this pre-alpha checkout. Drakey is currently an engine and developer preview: **there is no native input method to install**, and the CLI does not type into other applications. The shell and browser playground are for trying the engine only.

## English

### 1. Build the command-line tools

Install the stable Rust toolchain with [rustup](https://rustup.rs), then run commands from the repository root:

```sh
cargo run -p drakey-cli -- --help
cargo run -p drakey-cli -- --version
```

To use the built binary repeatedly, build it once with `cargo build --release -p drakey-cli`; the executable is under `target/release/` (`drakey.exe` on Windows).

### 2. Type Vietnamese

`type` converts a string of keystrokes and prints the result. Telex is the default method:

```sh
cargo run -p drakey-cli -- type vieejt nam  # việt nam
cargo run -p drakey-cli -- type --method vni d9u7o7ng2  # đường
cargo run -p drakey-cli -- type --method viqr "tie^'ng"  # tiếng
```

Available methods are `telex`, `simple-telex`, `vni`, and `viqr`. Use `--tone-style old` or `--tone-style new` to choose tone placement (`hòa` or `hoà`). Use `--nfd` for decomposed Unicode output instead of the default precomposed NFC form.

For interactive experimentation, start the shell:

```sh
cargo run -p drakey-cli -- shell
```

Enter one line of keystrokes at a time. Each line starts a fresh word; type `:quit` to leave. The shell prints output to its own terminal and does not inject text into another application.

### 3. Try the browser playground

Run `cargo run -p drakey-cli -- serve`, then open <http://127.0.0.1:7878/> on the same machine. The server binds to loopback by default. The playground sends text to that local process for conversion; the server does not log the text. Stop the process when finished. Do not expose it on a network interface unless you understand the host-allowlist and local-server security implications.

### 4. Use a configuration or profile

A configuration can choose the method, tone style, inline policy, Unicode form, token limit, method file, and named profiles. Start from the checked-in example and validate it before use:

```sh
cargo run -p drakey-cli -- config check data/config/drakey.toml
cargo run -p drakey-cli -- config show data/config/drakey.toml
cargo run -p drakey-cli -- type --config data/config/drakey.toml vieejt
cargo run -p drakey-cli -- type --config data/config/drakey.toml --profile vni vie6t5
```

Command-line options override configuration and profile settings. A profile's `method` may name a built-in method or a custom method ID, for example `method = "ascii-check"`; the ID must resolve to exactly one file in `method_dir` or the `methods/` directory beside the configuration. Duplicate IDs are refused instead of picking a file by sort order. Use `method_file = "methods/custom.toml"` when selecting a specific file is clearer. To select a standalone method file, use `--method-file PATH`; paths named by a configuration are resolved relative to that configuration file. `drakey methods --config PATH` checks and lists discovered method files. See `data/config/drakey.toml` and `data/methods/` for examples.

### 5. Validate words and process input

Check one word:

```sh
cargo run -p drakey-cli -- validate nghiêng
```

Validate one word per input line (empty lines are skipped):

```sh
printf 'việt\nnam\n' | cargo run -p drakey-cli -- validate --stdin
printf 'việt\n' | cargo run -p drakey-cli -- validate --stdin --json
```

To type text read from standard input, use `type --stdin`; it treats each line as a separate input line:

```sh
printf 'vieejt nam\naa\n' | cargo run -p drakey-cli -- type --stdin
```

The CLI deliberately limits input sizes: configuration, method, policy, and macro files are limited to 1 MiB; transcript files and `type --stdin` to 64 MiB; batch validation to 1 MiB. A discovered methods directory is limited to 256 TOML files and 4,096 entries.

### 6. Settings CLI and diagnostics

The settings editor is a dependency-free CLI in its own Cargo workspace. From the repository root:

```sh
cd apps/settings
cargo run -- --file ../../data/config/drakey.toml show
cargo run -- --file ../../data/config/drakey.toml set method vni
cargo run -- --file ../../data/config/drakey.toml preview 'vie6t nam'
cargo run -- --file ../../data/config/drakey.toml check
```

It edits method, tone placement, inline-edit policy, and Unicode form. Saving validates the resulting configuration, preserves unrelated lines/comments, writes atomically, and refuses a detected concurrent change. Preview input is limited to 64 KiB of work. The previous GUI, clipboard and bundled-font dependency tree was removed rather than using unapproved license exceptions. This is not a native input-method installer.

For a text-free report about a configuration, run:

```sh
cargo run -p drakey-cli -- diagnose --config PATH
cargo run -p drakey-cli -- diagnose --json --config PATH
```

The JSON form is a stable, machine-readable schema for issue templates and scripts. Both forms omit typed text and full paths; JSON reports only the config basename, status, warning count, and method-source check counts. Review any report before sharing; errors printed by other CLI commands can include the path you supplied.

Human-recorded engine transcripts may use `{"key":{"code":"backspace"}}` or `{"key":{"code":"escape"}}` as well as character keys, then run with `drakey replay`. This checks the engine's editing policies, not native application behavior.

### 7. Current limitations and help

Drakey has no Windows TSF, macOS InputMethodKit, IBus, or Fcitx adapter, installer, updater, or signed release yet. The core's method policies are still provisional and are not a claim of exact parity with another input method. Do not use this pre-alpha preview as your only input method or for critical text entry.

Use `drakey --help` for the command list. For a bug report, include the command, expected behavior, actual behavior, and operating system. **Do not include private typed text or configuration contents**; use `diagnose --config` when its output is relevant.

---

## Tiếng Việt

### 1. Biên dịch công cụ dòng lệnh

Cài bộ công cụ Rust stable bằng [rustup](https://rustup.rs), rồi chạy lệnh từ thư mục gốc của kho mã:

```sh
cargo run -p drakey-cli -- --help
cargo run -p drakey-cli -- --version
```

Nếu muốn dùng chương trình đã biên dịch nhiều lần, hãy chạy `cargo build --release -p drakey-cli` một lần. Tệp thực thi nằm trong `target/release/` (`drakey.exe` trên Windows).

### 2. Gõ tiếng Việt

Lệnh `type` chuyển chuỗi phím gõ thành văn bản và in kết quả. Telex là phương thức mặc định:

```sh
cargo run -p drakey-cli -- type vieejt nam  # việt nam
cargo run -p drakey-cli -- type --method vni d9u7o7ng2  # đường
cargo run -p drakey-cli -- type --method viqr "tie^'ng"  # tiếng
```

Các phương thức hiện có: `telex`, `simple-telex`, `vni` và `viqr`. Dùng `--tone-style old` hoặc `--tone-style new` để chọn vị trí dấu thanh (`hòa` hoặc `hoà`). Dùng `--nfd` để xuất Unicode dạng tổ hợp tách rời; mặc định là NFC, dạng ký tự dựng sẵn.

Để thử tương tác trong terminal:

```sh
cargo run -p drakey-cli -- shell
```

Mỗi dòng nhập là một lượt gõ mới. Gõ `:quit` để thoát. Shell chỉ in kết quả ra terminal, không chèn văn bản vào ứng dụng khác.

### 3. Thử giao diện playground trên trình duyệt

Chạy `cargo run -p drakey-cli -- serve`, sau đó mở <http://127.0.0.1:7878/> trên cùng máy tính. Mặc định máy chủ chỉ lắng nghe địa chỉ loopback. Playground gửi văn bản đến tiến trình cục bộ để chuyển đổi; máy chủ không ghi lại văn bản. Hãy dừng tiến trình khi dùng xong. Không mở máy chủ ra giao diện mạng nếu bạn chưa hiểu rõ danh sách Host được phép và các rủi ro bảo mật của máy chủ cục bộ.

### 4. Dùng cấu hình hoặc hồ sơ

Tệp cấu hình có thể chọn phương thức, kiểu đặt dấu, chính sách sửa nội dòng, dạng Unicode, giới hạn token, tệp phương thức và các hồ sơ có tên. Hãy kiểm tra cấu hình mẫu trước khi dùng:

```sh
cargo run -p drakey-cli -- config check data/config/drakey.toml
cargo run -p drakey-cli -- config show data/config/drakey.toml
cargo run -p drakey-cli -- type --config data/config/drakey.toml vieejt
cargo run -p drakey-cli -- type --config data/config/drakey.toml --profile vni vie6t5
```

Tùy chọn trên dòng lệnh được ưu tiên hơn cấu hình và hồ sơ. Trường `method` trong hồ sơ có thể là phương thức dựng sẵn hoặc ID phương thức tùy chỉnh, ví dụ `method = "ascii-check"`; ID phải khớp chính xác một tệp trong `method_dir` hoặc thư mục `methods/` cạnh tệp cấu hình. Nếu nhiều tệp trùng ID, lệnh từ chối thay vì tự chọn theo thứ tự tên. Có thể dùng `method_file = "methods/custom.toml"` để chỉ rõ một tệp. Dùng `--method-file PATH` để chọn tệp phương thức riêng; đường dẫn trong cấu hình được tính tương đối với thư mục chứa tệp cấu hình. `drakey methods --config PATH` liệt kê và kiểm tra các tệp phương thức được tìm thấy. Xem `data/config/drakey.toml` và `data/methods/` để tham khảo.

### 5. Kiểm tra từ và xử lý dữ liệu đầu vào

Kiểm tra một từ:

```sh
cargo run -p drakey-cli -- validate nghiêng
```

Kiểm tra mỗi dòng một từ (bỏ qua dòng trống):

```sh
printf 'việt\nnam\n' | cargo run -p drakey-cli -- validate --stdin
printf 'việt\n' | cargo run -p drakey-cli -- validate --stdin --json
```

Để chuyển đổi văn bản từ standard input, dùng `type --stdin`; mỗi dòng được xử lý riêng:

```sh
printf 'vieejt nam\naa\n' | cargo run -p drakey-cli -- type --stdin
```

CLI giới hạn kích thước đầu vào để tránh cấp phát bộ nhớ quá lớn: cấu hình, phương thức, chính sách và macro tối đa 1 MiB; tệp transcript và `type --stdin` tối đa 64 MiB; kiểm tra hàng loạt tối đa 1 MiB. Thư mục phương thức tối đa 256 tệp TOML và 4.096 mục.

### 6. Cửa sổ cài đặt và chẩn đoán

Ứng dụng cài đặt dùng workspace Cargo riêng, cần Rust stable và các thư viện hệ thống cho giao diện đồ họa. Từ thư mục gốc của kho mã:

```sh
cd apps/settings
cargo run --release
```

Ứng dụng chỉnh phương thức, vị trí dấu thanh, chính sách sửa nội dòng và dạng Unicode. Khi lưu, cấu hình mới được kiểm tra; các dòng và ghi chú khác được giữ nguyên. Bản xem trước tạm dừng khi dữ liệu vượt 64 KiB để giới hạn công việc mỗi khung hình, nhưng vẫn giữ nguyên văn bản đã dán. Đây không phải trình cài đặt bộ gõ cho hệ điều hành.

Để tạo báo cáo không chứa văn bản đã gõ về một cấu hình, dùng dạng văn bản hoặc JSON máy đọc được:

```sh
cargo run -p drakey-cli -- diagnose --config PATH
cargo run -p drakey-cli -- diagnose --json --config PATH
```

Cả hai dạng đều không đưa văn bản đã gõ hay đường dẫn đầy đủ vào báo cáo; JSON chỉ ghi tên tệp cấu hình, trạng thái, số cảnh báo và kết quả kiểm tra nguồn phương thức. Có thể ghi transcript kiểm thử thao tác Backspace/Escape bằng `drakey replay`; việc này kiểm tra chính sách của engine, không thay thế kiểm thử trong ứng dụng thật.

Báo cáo chẩn đoán không hiển thị đầy đủ đường dẫn cấu hình và không chứa văn bản đã gõ. Hãy xem lại báo cáo trước khi chia sẻ; thông báo lỗi từ lệnh CLI khác có thể bao gồm đường dẫn bạn nhập.

### 7. Giới hạn hiện tại và trợ giúp

Drakey hiện chưa có bộ tích hợp Windows TSF, macOS InputMethodKit, IBus hoặc Fcitx; chưa có trình cài đặt, cập nhật hay bản phát hành có ký số. Một số chính sách của engine vẫn đang tạm thời và không phải tuyên bố tương đương chính xác với bộ gõ khác. Không dùng bản xem trước pre-alpha này làm phương thức nhập liệu duy nhất hoặc để gõ nội dung quan trọng.

Chạy `drakey --help` để xem danh sách lệnh. Khi báo lỗi, hãy nêu lệnh đã chạy, kết quả mong đợi, kết quả thực tế và hệ điều hành. **Không gửi văn bản riêng tư đã gõ hoặc nội dung tệp cấu hình**; nếu phù hợp, hãy dùng `diagnose --config`.
