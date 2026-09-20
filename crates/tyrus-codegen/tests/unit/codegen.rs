use super::*;
use logos::Logos;
use tyrus_core::borrow_checker::BorrowChecker;
use tyrus_core::lexer::Token;
use tyrus_core::parser::Parser;

fn compile_error(source: &str) -> String {
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-codegen-error-{}", std::process::id()));
    compile(&program, "codegen_error", output.to_str().unwrap(), false).unwrap_err()
}

/// Compiles a program and hands back its LLVM IR as text. `label` only has to
/// be unique among the tests, so two of them running at once do not write over
/// each other's file.
fn compile_to_ir(source: &str, label: &str) -> String {
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-{label}-{}", std::process::id()));
    compile(&program, label, output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(&output);
    ir
}

fn compile_module_to_ir(source: &str, label: &str) -> String {
    let root = std::env::temp_dir().join(format!("tyrus-{label}-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-{label}-{}", std::process::id()));
    compile(&program, label, output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(&output);
    let _ = std::fs::remove_dir_all(root);
    ir
}

#[test]
fn emits_length_guard_before_array_match_element_accesses() {
    let ir = compile_module_to_ir(
        r#"
            function main(): void {
                const values: i32[] = [1, 2, 3];
                match (values) {
                    [first, ...rest] => { console.log(first, rest.length); }
                    _ => { return; }
                }
            }
        "#,
        "array_match_length_guard",
    );
    let guard = ir
        .find("match.array.0.length.matches")
        .expect("array match must emit a length guard");
    let element = ir
        .find("match.array.0.element.0")
        .expect("array match must access its first element only in the guarded block");
    assert!(
        guard < element,
        "length guard must precede element access:\n{ir}"
    );
    assert!(
        ir.contains("tyrus_array_slice"),
        "rest binding must copy a slice:\n{ir}"
    );
}

#[test]
fn emits_automatic_copy_and_structural_equality_for_data_interfaces() {
    let ir = compile_to_ir(
        r#"
            interface User {
                name: string;
                age: i32;
            }
            function main(): void {
                const user: User = { name: "Ada", age: 30 };
                const copied: User = user.copy();
                console.log(user.equals(copied));
            }
        "#,
        "automatic_data_methods",
    );
    assert!(
        ir.contains("async.payload.string.clone"),
        "copy must clone owned string fields:\n{ir}"
    );
    assert!(
        ir.contains("validator.unique_eq_field"),
        "equals must compare every stored field:\n{ir}"
    );
}

#[test]
fn emits_automatic_equality_for_optional_fields() {
    let ir = compile_to_ir(
        r#"
            interface User { name: string; nickname?: string; }
            function main(): void {
                const first: User = { name: "Ada" };
                const second: User = { name: "Ada" };
                console.log(first.equals(second));
            }
        "#,
        "automatic_equality_optional",
    );
    assert!(
        ir.contains("optional.eq.both_present"),
        "equals must compare present optional payloads:\n{ir}"
    );
}

#[test]
fn emits_automatic_debug_for_data_interfaces() {
    let ir = compile_to_ir(
        r#"
            interface User {
                name: string;
                age: i32;
            }
            function main(): void {
                const user: User = { name: "Ada", age: 30 };
                console.log(user.toString());
            }
        "#,
        "automatic_debug",
    );
    assert!(
        ir.contains("automatic.debug"),
        "toString must join field names and field values:\n{ir}"
    );
    assert!(
        ir.contains("tyrus_string_escape_debug"),
        "toString must escape string fields:\n{ir}"
    );
}

#[test]
fn emits_automatic_debug_for_decimal_fields() {
    let ir = compile_to_ir(
        r#"
            interface Balance { amount: decimal; }
            function main(): void {
                const balance: Balance = { amount: 12.50d };
                console.log(balance.toString());
            }
        "#,
        "automatic_debug_decimal",
    );
    assert!(
        ir.contains("tyrus_decimal_to_string"),
        "toString must format decimal fields through the runtime:\n{ir}"
    );
}

#[test]
fn emits_automatic_equality_for_decimal_fields() {
    let ir = compile_to_ir(
        r#"
            interface Balance { amount: decimal; }
            function main(): void {
                const first: Balance = { amount: 12.50d };
                const second: Balance = { amount: 12.5d };
                console.log(first.equals(second));
            }
        "#,
        "automatic_equality_decimal",
    );
    assert!(
        ir.contains("tyrus_decimal_compare"),
        "equals must compare decimal fields by numeric value:\n{ir}"
    );
}

#[test]
fn emits_automatic_json_for_data_interfaces() {
    let ir = compile_to_ir(
        r#"
            interface User { name: string; age: i32; active: boolean; }
            function main(): void {
                const user: User = { name: "Ada", age: 30, active: true };
                console.log(user.toJson());
            }
        "#,
        "automatic_json",
    );
    assert!(
        ir.contains("tyrus_json_builder_finish"),
        "toJson must finish a JSON builder:\n{ir}"
    );
}

#[test]
fn emits_pretty_automatic_json_for_data_interfaces() {
    let ir = compile_to_ir(
        r#"
            interface User { name: string; }
            function main(): void {
                const user: User = { name: "Ada" };
                console.log(user.toJson({ pretty: true }));
            }
        "#,
        "automatic_json_pretty",
    );
    assert!(
        ir.contains("tyrus_json_builder_finish_pretty"),
        "toJson({{ pretty: true }}) must finish a pretty JSON builder:\n{ir}"
    );
}

#[test]
fn emits_automatic_json_decoding_for_data_interfaces() {
    let ir = compile_to_ir(
        r#"
            interface User { name: string; age: i32; active: boolean; }
            function main(): void {
                const result = User.fromJson("{\\\"name\\\":\\\"Ada\\\",\\\"age\\\":37,\\\"active\\\":true}");
                if (result) {
                    const user: User = result;
                    console.log(user.name);
                }
            }
        "#,
        "automatic_json_decode",
    );
    assert!(
        ir.contains("tyrus_json_document_parse"),
        "fromJson must parse a JSON document:\n{ir}"
    );
    assert!(
        ir.contains("ERR_JSON_MISSING_FIELD"),
        "fromJson must preserve a stable missing-field error code:\n{ir}"
    );
}

#[test]
fn emits_automatic_json_for_optional_fields() {
    let ir = compile_to_ir(
        r#"
            interface User { name: string; nickname?: string; }
            function main(): void {
                const user: User = { name: "Ada" };
                const text = user.toJson();
                const decoded = User.fromJson(text);
                if (decoded) {
                    const restored: User = decoded;
                    console.log(restored.name);
                }
            }
        "#,
        "automatic_json_optional",
    );
    assert!(
        ir.contains("automatic.json.optional"),
        "optional fields must be omitted when empty and restored as absent:\n{ir}"
    );
}

#[test]
fn emits_automatic_json_for_arrays_and_nested_data_interfaces() {
    let ir = compile_to_ir(
        r#"
            interface Address { city: string; }
            interface User { address: Address; scores: i32[]; }
            function main(): void {
                const user: User = { address: { city: "Ada" }, scores: [10, 20] };
                console.log(user.toJson());
            }
        "#,
        "automatic_json_arrays",
    );
    assert!(
        ir.contains("tyrus_json_array_builder_finish") && ir.contains("tyrus_json_builder_add_raw"),
        "toJson must serialize arrays and nested objects as JSON values:\n{ir}"
    );
}

#[test]
fn a_decimal_slot_carries_the_alignment_the_runtime_writes_through() {
    // Without a data layout LLVM aligns `i128` to 8, while the runtime writes a
    // 16-aligned `TyrusDecimal` through the same pointer. That is undefined
    // behaviour: the debug runtime aborts on it, and a release build writes to
    // an address the reader does not look at.
    let ir = compile_to_ir(
        r#"
            interface Priced { amount: decimal; }
            function main(): void {
                const decoded = Priced.fromJson("{\"amount\": 1.5}");
                console.log(1);
            }
        "#,
        "decimal_slot_alignment",
    );
    assert!(
        ir.contains("target datalayout"),
        "the module must carry a data layout, or LLVM invents its own:\n{ir}"
    );
    assert!(
        !ir.contains("alloca { i128, i32 }, align 8"),
        "a decimal slot must not be 8-aligned:\n{ir}"
    );
}

#[test]
fn does_not_wrap_a_decoded_result_in_a_second_result() {
    // `Type.fromJson(...)` already produces a `Result`. Without a type hint
    // saying so, the caller wrapped it in another one: the outer tag then read
    // as success whatever happened, and the payload was read as the success
    // type while it actually held the inner union. The first string field of
    // that misread payload crashed the program.
    let ir = compile_to_ir(
        r#"
            interface UserSnapshot { name: string; count: i32; }
            function main(): void {
                const restored = UserSnapshot.fromJson("{}");
                console.log(1);
            }
        "#,
        "automatic_json_no_double_wrap",
    );
    assert!(
        !ir.contains("%result.value = alloca"),
        "the decoded result was wrapped in a second Result:\n{ir}"
    );
}

#[test]
fn emits_automatic_json_decoding_for_scalar_arrays() {
    let ir = compile_to_ir(
        r#"
            interface Scores { values: i32[]; }
            function main(): void {
                const decoded = Scores.fromJson("{\\\"values\\\":[1,2,3]}");
                if (decoded) {
                    const scores: Scores = decoded;
                    console.log(scores.values.length);
                }
            }
        "#,
        "automatic_json_decode_arrays",
    );
    assert!(
        ir.contains("tyrus_json_document_get_array") && ir.contains("tyrus_json_array_get_i32"),
        "fromJson must decode scalar arrays through checked runtime handles:\n{ir}"
    );
}

#[test]
fn emits_automatic_json_decoding_for_nested_data_interfaces() {
    let ir = compile_to_ir(
        r#"
            interface Address { city: string; }
            interface User { address: Address; }
            function main(): void {
                const decoded = User.fromJson("{\\\"address\\\":{\\\"city\\\":\\\"Ada\\\"}}");
                if (decoded) { const user: User = decoded; console.log(user.address.city); }
            }
        "#,
        "automatic_json_decode_nested",
    );
    assert!(
        ir.contains("tyrus_json_document_get_raw"),
        "fromJson must recursively decode nested data interfaces:\n{ir}"
    );
}

#[test]
fn emits_automatic_json_decoding_for_arrays_of_data_interfaces() {
    let ir = compile_to_ir(
        r#"
            interface Address { city: string; }
            interface Directory { entries: Address[]; }
            function main(): void {
                const decoded = Directory.fromJson("{\"entries\":[{\"city\":\"Ada\"}]} ");
                if (decoded) { const directory: Directory = decoded; console.log(directory.entries[0].city); }
            }
        "#,
        "automatic_json_decode_nested_arrays",
    );
    assert!(
        ir.contains("tyrus_json_array_get_raw") && ir.contains("automatic.json.array.nested"),
        "fromJson must recursively decode data interfaces inside arrays:\n{ir}"
    );
}

#[test]
fn emits_automatic_debug_for_nested_structural_objects() {
    let ir = compile_to_ir(
        r#"
            interface User {
                address: { city: string; zip: i32; };
            }
            function main(): void {
                const user: User = { address: { city: "São Paulo", zip: 1000 } };
                console.log(user.toString());
            }
        "#,
        "automatic_debug_structural",
    );
    assert!(
        ir.matches("automatic.debug.field").count() >= 3,
        "toString must visit outer and nested object fields:\n{ir}"
    );
}

#[test]
fn emits_automatic_debug_for_optional_fields() {
    let ir = compile_to_ir(
        r#"
            interface User {
                name: string;
                email?: string;
            }
            function main(): void {
                const user: User = { name: "Ada" };
                console.log(user.toString());
            }
        "#,
        "automatic_debug_optional",
    );
    assert!(
        ir.contains("automatic.debug.optional.is_present"),
        "toString must branch on optional fields:\n{ir}"
    );
}

#[test]
fn emits_automatic_debug_for_array_fields() {
    let ir = compile_to_ir(
        r#"
            interface Report {
                title: string;
                scores: i32[];
            }
            function main(): void {
                const report: Report = { title: "result", scores: [7, 9, 10] };
                console.log(report.toString());
            }
        "#,
        "automatic_debug_array",
    );
    assert!(
        ir.contains("automatic.debug.array.has_element"),
        "toString must walk every array element:\n{ir}"
    );
}

#[test]
fn emits_automatic_debug_for_union_fields() {
    let ir = compile_to_ir(
        r#"
            interface Event {
                detail: string | i32;
            }
            function main(): void {
                const event: Event = { detail: "ready" };
                console.log(event.toString());
            }
        "#,
        "automatic_debug_union",
    );
    assert!(
        ir.contains("automatic.debug.union.is.0"),
        "toString must dispatch on the active union variant:\n{ir}"
    );
}

#[test]
fn emits_automatic_debug_for_tuple_fields() {
    let ir = compile_to_ir(
        r#"
            interface Point {
                coordinate: [i32, i32];
            }
            function main(): void {
                const point: Point = { coordinate: [10, 20] };
                console.log(point.toString());
            }
        "#,
        "automatic_debug_tuple",
    );
    assert!(
        ir.contains("automatic.debug.tuple.element"),
        "toString must visit every tuple element:\n{ir}"
    );
}

#[test]
fn emits_string_literal_comparison_for_array_match_patterns() {
    let ir = compile_to_ir(
        r#"
            function main(): void {
                const parts: string[] = ["go", "north"];
                match (parts) {
                    ["go", direction] => { console.log(direction); }
                    _ => { return; }
                }
            }
        "#,
        "array_match_string_literal",
    );
    assert!(
        ir.contains("match.array.literal.value"),
        "missing literal comparison:\n{ir}"
    );
    assert!(
        ir.contains("@memcmp"),
        "string pattern must compare string contents:\n{ir}"
    );
}

#[test]
fn releases_array_match_rest_when_a_guard_rejects_the_arm() {
    let ir = compile_to_ir(
        r#"
            function main(): void {
                const values: i32[] = [-1, 2, 3];
                match (values) {
                    [first, ...rest] if (first > 0) => { console.log(rest.length); }
                    _ => { return; }
                }
            }
        "#,
        "array_match_guard_cleanup",
    );
    let cleanup = ir
        .find("match.array.rest.cleanup.0:")
        .expect("a rejected guard must release the owned rest binding");
    let free = ir[cleanup..]
        .find("call void @free")
        .expect("the rest cleanup block must free the copied array buffer");
    assert!(
        free < 600,
        "expected nearby rest cleanup:\n{}",
        &ir[cleanup..]
    );
}

#[test]
fn declaration_only_program_emits_a_no_op_main() {
    let source = r#"
        function runGraphExamples(): void {
            console.log("graph examples");
        }
    "#;
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-declaration-only-{}",
        std::process::id()
    ));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();

    compile(
        &program,
        "declaration_only",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();

    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("define i32 @main()"), "{ir}");
    assert!(ir.contains("ret i32 0"), "{ir}");
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_special_float_constants_and_is_nan_as_an_unordered_comparison() {
    let ir = compile_to_ir(
        "function main(): void { const positive: f64 = Infinity; const negative: f32 = -Infinity; const invalid: f128 = NaN; console.log(isNaN(positive), isNaN(negative), isNaN(invalid), NaN === NaN, NaN !== NaN); }",
        "special_float_literals",
    );
    assert!(
        ir.contains("fcmp uno"),
        "expected isNaN lowering, got:\n{ir}"
    );
    assert!(
        ir.contains("0x7FF0000000000000"),
        "expected f64 infinity, got:\n{ir}"
    );
}

#[test]
fn emits_net_ip_address_parser_with_optional_owned_object_result() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-net-ip-address-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { IpAddress, parseIpAddress } from "tyrus:net";
            import { SocketAddress, parseSocketAddress } from "tyrus:net";
            function main(): void {
                const value: IpAddress? = parseIpAddress("127.0.0.1");
                if (value) {
                    console.log(value.address);
                }
                const socket: SocketAddress? = parseSocketAddress("127.0.0.1:8080");
                if (socket) {
                    console.log(socket.ip.address, socket.port);
                }
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-net-ip-address-{}",
        std::process::id()
    ));
    compile(&program, "net_ip_address", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_net_parse_ip_address"), "{ir}");
    assert!(ir.contains("@tyrus_net_parse_socket_address"), "{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_net_resolve_as_an_async_string_array_promise() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-net-resolve-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { NetError, resolve, reverseLookup } from "tyrus:net";
            async function load(): Promise<void> throws NetError {
                const addresses: string[] = await resolve("localhost");
                console.log(addresses.length);
                const name: string = await reverseLookup("127.0.0.1");
                console.log(name);
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-net-resolve-{}", std::process::id()));
    compile(&program, "net_resolve", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_net_resolve"), "{ir}");
    assert!(ir.contains("@tyrus_net_reverse_lookup"), "{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_net_tcp_stream_connect_read_write_and_close() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-net-tcp-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { NetError, TcpStream, tcpConnect } from "tyrus:net";
            async function exchange(): Promise<void> throws NetError {
                const stream: TcpStream = await tcpConnect("127.0.0.1:1", 10);
                const sent: u64 = await stream.write([1, 2, 3], 10);
                const received: u8[] = await stream.read(3, 10);
                console.log(sent, received.length);
                await stream.shutdown();
                console.log(stream.localAddress(), stream.peerAddress());
                stream.close();
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-codegen-net-tcp-{}", std::process::id()));
    compile(&program, "net_tcp", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_net_tcp_connect"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_stream_read"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_stream_write"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_stream_shutdown"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_stream_local_address"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_stream_peer_address"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_stream_close"), "{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_net_tcp_listener_accept_and_close() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-net-listener-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { NetError, TcpListener, TcpStream, tcpListen } from "tyrus:net";
            async function acceptOne(): Promise<void> throws NetError {
                const listener: TcpListener = await tcpListen("127.0.0.1:0", 10);
                const stream: TcpStream = await listener.accept(10);
                console.log(listener.localAddress());
                listener.close();
                stream.close();
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-net-listener-{}", std::process::id()));
    compile(
        &program,
        "net_tcp_listener",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_net_tcp_listen"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_listener_accept"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_listener_local_address"), "{ir}");
    assert!(ir.contains("@tyrus_net_tcp_listener_close"), "{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_net_udp_and_capability_gated_probe_calls() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-net-udp-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { NetError, UdpPacket, UdpSocket, udpBind, ping, traceroute, supportsIcmp } from "tyrus:net";
            async function probe(): Promise<void> throws NetError {
                const socket: UdpSocket = await udpBind("127.0.0.1:0");
                const sent: u64 = await socket.sendTo([1, 2, 3], "127.0.0.1:9", 10);
                const packet: UdpPacket = await socket.receiveFrom(32, 10);
                await socket.setBroadcast(true);
                await socket.setTtl(1);
                console.log(sent, packet.data.length, packet.address, socket.localAddress(), supportsIcmp());
                socket.close();
                await ping("127.0.0.1", 10);
                await traceroute("127.0.0.1", 10);
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-codegen-net-udp-{}", std::process::id()));
    compile(&program, "net_udp", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    for symbol in [
        "@tyrus_net_udp_bind",
        "@tyrus_net_udp_send_to",
        "@tyrus_net_udp_receive_from",
        "@tyrus_net_udp_set_broadcast",
        "@tyrus_net_udp_set_ttl",
        "@tyrus_net_udp_local_address",
        "@tyrus_net_udp_close",
        "@tyrus_net_supports_icmp",
        "@tyrus_net_ping",
        "@tyrus_net_traceroute",
    ] {
        assert!(ir.contains(symbol), "missing {symbol} in {ir}");
    }
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn materializes_structured_net_error_bindings_in_async_catches() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-net-error-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { NetError, tcpConnect } from "tyrus:net";
            async function connectOrReport(): Promise<void> throws NetError {
                try {
                    const stream = await tcpConnect("127.0.0.1:1", 1);
                    stream.close();
                } catch (error: NetError) {
                    console.log(error.code, error.message);
                }
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-net-error-{}", std::process::id()));
    compile(&program, "net_error", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_promise_error_code"), "{ir}");
    // The value names are no longer net-specific: the same materialization
    // serves every module error shaped as `code` then `message`.
    assert!(ir.contains("async.error.code"), "{ir}");
    assert!(ir.contains("async.error.message"), "{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_behavior_methods_and_shorthand_bindings() {
    let source = r#"
        interface User { age: u32; }
        interface UserMethods at User {
            isAdult(user: User): boolean { return user.age >= 18; }
        }
        const ageText = (user: User): string => user.age.toString();
        interface UserText at User { ageText; }
        const main = (): void => {
            const user: User = { age: 21 };
            console.log(user.isAdult(), user.ageText());
        };
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-plain-date-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-behavior-{}", std::process::id()));
    compile(
        &program,
        "behavior_interfaces",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("__tyrus_at___tyrus_module_0_UserMethods_isAdult_0"));
    assert!(ir.contains("@__tyrus_module_0_ageText"));
}

#[test]
fn folds_constant_decimal_addition_without_a_runtime_call() {
    let source = r#"
        const main = (): void => {
            const value: decimal = 0.1d + 0.2d;
            console.log(value);
        };
    "#;
    let output = std::env::temp_dir().join(format!("tyrus-codegen-decimal-{}", std::process::id()));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(
        &program,
        "decimal_addition",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(!ir.contains("tyrus_decimal_add"));
    assert!(ir.contains("i128 3, i32 -1"));
    assert!(ir.contains("tyrus_decimal_print"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn comptime_calls_are_materialized_and_runtime_uses_keep_the_function() {
    let source = r#"
        comptime function double(value: i32): i32 { return value * 2; }
        const main = (): void => {
            console.log(comptime(double(21)));
            console.log(double(21));
        };
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-comptime-runtime-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = root.join("comptime_runtime");
    compile(
        &program,
        "comptime_runtime",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert_eq!(ir.matches("@__tyrus_module_0_double(").count(), 2, "{ir}");
    assert!(ir.contains("i32 42"), "{ir}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn structured_comptime_result_reaches_codegen_as_an_ordinary_literal() {
    let source = r#"
        comptime function build(): i32[] { return [20, 22]; }
        const main = (): void => {
            const values: i32[] = comptime(build());
            console.log(values[0] + values[1]);
        };
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-comptime-structured-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = root.join("comptime_structured");
    compile(
        &program,
        "comptime_structured",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert_eq!(ir.matches("@__tyrus_module_0_build(").count(), 1, "{ir}");
    assert!(ir.contains("i32 20") && ir.contains("i32 22"), "{ir}");
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn folds_nested_constant_decimal_arithmetic_with_precedence_and_parentheses() {
    let source = r#"
        const main = (): void => {
            const value: decimal = (0.1d + 0.2d) * 10d - 1d;
            console.log(value);
        };
    "#;
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-decimal-fold-{}", std::process::id()));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(
        &program,
        "decimal_constant_fold",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(!ir.contains("tyrus_decimal_add"));
    assert!(!ir.contains("tyrus_decimal_mul"));
    assert!(!ir.contains("tyrus_decimal_sub"));
    assert!(ir.contains("i128 2, i32 0"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn keeps_non_constant_decimal_arithmetic_in_the_runtime() {
    let source = r#"
        const sum = (left: decimal, right: decimal): decimal => {
            return left + right;
        };
        const main = (): void => {
            console.log(sum(0.1d, 0.2d));
        };
    "#;
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-decimal-runtime-{}",
        std::process::id()
    ));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(
        &program,
        "decimal_runtime_arithmetic",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_decimal_add"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_decimal_min_and_max_constants() {
    let source = r#"
        const main = (): void => {
            const min: decimal = decimal.MIN;
            const max: decimal = decimal.MAX;
            console.log(min, max);
        };
    "#;
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-decimal-bounds-{}",
        std::process::id()
    ));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(&program, "decimal_bounds", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("9999999999999999999999999999999999"));
    assert!(ir.contains("tyrus_decimal_print"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn converts_integers_to_decimal_without_a_float_intermediate() {
    let source = r#"
        const main = (): void => {
            const signed: decimal = 12i32 as decimal;
            const unsigned: decimal = 34u64 as decimal;
            console.log(signed, unsigned);
        };
    "#;
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-decimal-cast-{}", std::process::id()));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(&program, "decimal_cast", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("store { i128, i32 } { i128 12, i32 0 }"));
    assert!(ir.contains("tyrus_decimal_print"));
    assert!(!ir.contains("sitofp"));
    assert!(!ir.contains("uitofp"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn converts_integral_decimal_to_an_integer_without_float_parsing() {
    let source = r#"
        const main = (): void => {
            const value: decimal = 12.0d;
            const integer: i32 = value as i32;
            console.log(integer);
        };
    "#;
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-decimal-to-int-{}",
        std::process::id()
    ));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(&program, "decimal_to_int", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_decimal_to_i128"));
    assert!(!ir.contains("fptosi"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn parses_decimal_text_to_an_optional_decimal_without_float_parsing() {
    let source = r#"
        const main = (): void => {
            const value: decimal? = parseDecimal("19.3");
            console.log(value ?? 0d);
        };
    "#;
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-parse-decimal-{}",
        std::process::id()
    ));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(&program, "parse_decimal", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_parse_decimal"));
    assert!(ir.contains("tyrus_decimal_print"));
    assert!(!ir.contains("tyrus_parse_f64"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn rejects_decimal_literals_outside_the_finite_range() {
    let source = r#"
        const main = (): void => {
            const value: decimal = 1e6145d;
            console.log(value);
        };
    "#;
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-decimal-overflow-{}",
        std::process::id()
    ));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let error = compile(
        &program,
        "decimal_overflow",
        output.to_str().unwrap(),
        false,
    )
    .unwrap_err();
    assert!(error.contains("decimal literal is outside the decimal range"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn normalizes_trailing_zeroes_before_validating_decimal_literal_precision() {
    let source = r#"
        const main = (): void => {
            const value: decimal = 1.0000000000000000000000000000000000000000d;
            console.log(value);
        };
    "#;
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-decimal-trailing-zeroes-{}",
        std::process::id()
    ));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(
        &program,
        "decimal_trailing_zeroes",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("i128 1"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn folds_constant_decimal_division_without_a_runtime_call() {
    let source = r#"
        const main = (): void => {
            const value: decimal = 1d / 3d;
            console.log(value);
        };
    "#;
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-decimal-div-{}", std::process::id()));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(
        &program,
        "decimal_division",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(!ir.contains("tyrus_decimal_div"));
    assert!(ir.contains("tyrus_decimal_print"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn folds_constant_decimal_power_without_a_runtime_call() {
    let source = r#"
        const main = (): void => {
            const value: decimal = 2.5d ** 2d;
            console.log(value);
        };
    "#;
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-decimal-pow-{}", std::process::id()));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(&program, "decimal_power", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(!ir.contains("tyrus_decimal_pow"));
    assert!(ir.contains("tyrus_decimal_print"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn folds_constant_decimal_comparisons_without_a_runtime_call() {
    let source = r#"
        const main = (): void => {
            console.log(1.0d === 1.00d, 0.1d < 0.2d);
        };
    "#;
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-decimal-cmp-{}", std::process::id()));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(
        &program,
        "decimal_comparison",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(!ir.contains("tyrus_decimal_compare"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

// An extension method call carried no type of its own, so printing one
// directly picked the integer renderer and a `boolean` result came out as `1`
// while `const x: boolean = a.isActive()` printed `true`. Both the inline-body
// form and the shorthand binding are covered.
#[test]
fn types_extension_method_calls_so_boolean_results_print_as_booleans() {
    let source = r#"
        interface Account { active: boolean; owner: string; }
        const ownerText = (account: Account): string => account.owner;
        interface AccountText at Account { ownerText; }
        interface AccountRules at Account {
            isActive(account: Account): boolean { return account.active; }
        }
        const main = (): void => {
            const account: Account = { active: true, owner: "Ada" };
            console.log(account.isActive());
            console.log(account.ownerText());
        };
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-ext-bool-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-ext-bool-{}", std::process::id()));
    compile(&program, "ext_bool", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The boolean renderer selects between the `true`/`false` texts; the
    // integer fallback that produced `1` never emits this select.
    assert!(
        ir.contains("select i1") && ir.contains("@bool.true"),
        "boolean extension method result is not printed through the boolean renderer"
    );
    // The string-returning shorthand binding keeps its own renderer.
    assert!(ir.contains("@ownerText") || ir.contains("ownerText"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

// A shorthand binding is one string doing two jobs: the symbol to call and the
// method name written at the call site. Outside the entry file the module
// loader renames the symbol (`__tyrus_module_<id>_ageText`), so registering it
// as the method name too made `user.ageText()` resolve against nothing and
// fail with "unknown method call". The entry-file test above cannot catch this
// because entry symbols are never renamed.
#[test]
fn emits_shorthand_bindings_declared_in_an_imported_module() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-module-binding-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("users.tyr"),
        r#"
        export interface User { age: u32; }
        const ageText = (user: User): string => user.age.toString();
        interface UserText at User { ageText; }
        export const describe = (): void => {
            const user: User = { age: 21 };
            console.log(user.ageText());
        };
        "#,
    )
    .unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
        import { describe } from "./users";
        const main = (): void => { describe(); };
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-module-binding-{}",
        std::process::id()
    ));
    compile(&program, "module_binding", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The call must dispatch to the renamed symbol, not to a bare `ageText`.
    assert!(
        ir.contains("__tyrus_module_") && ir.contains("ageText"),
        "module-declared shorthand binding did not reach codegen"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn rejects_ambiguous_behavior_dispatch_even_without_a_checker_pass() {
    let error = compile_error(
        r#"
        interface Account { age: u32; }
        interface FirstRules at Account {
            label(account: Account): string { return account.age.toString(); }
        }
        interface SecondRules at Account {
            label(account: Account): string { return "account"; }
        }
        const main = (): void => {
            const account: Account = { age: 21 };
            console.log(account.label());
        };
        "#,
    );
    assert!(error.contains("error[E0034]"), "got: {error}");
    assert!(error.contains("`FirstRules`"), "got: {error}");
    assert!(error.contains("`SecondRules`"), "got: {error}");
}

#[test]
fn emits_inherited_behavior_methods_for_every_effective_target() {
    let source = r#"
        interface Account { age: u32; }
        interface NumericRules at i32, u32 {
            isPositive(value): boolean { return value > 0; }
        }
        interface AccountRules at Account {
            isAdult(account: Account): boolean { return account.age >= 18; }
        }
        interface PremiumAccountRules extends AccountRules {
            hasPriority(account: Account): boolean { return account.isAdult(); }
        }
        const main = (): void => {
            const account: Account = { age: 21 };
            const signed: i32 = 1;
            const unsigned: u32 = 1;
            console.log(account.isAdult(), account.hasPriority());
            console.log(signed.isPositive(), unsigned.isPositive());
        };
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-inherited-behavior-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-inherited-behavior-{}",
        std::process::id()
    ));
    compile(
        &program,
        "inherited_behavior_interfaces",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("__tyrus_at___tyrus_module_0_AccountRules_isAdult_0"));
    assert!(ir.contains("__tyrus_at___tyrus_module_0_PremiumAccountRules_hasPriority_0"));
    assert!(ir.contains("__tyrus_at___tyrus_module_0_NumericRules_isPositive_0"));
    assert!(ir.contains("__tyrus_at___tyrus_module_0_NumericRules_isPositive_1"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_plain_date_temporal_calls() {
    let source = r#"
        import { Duration, PlainDate, PlainTime, TemporalError, plainDateAddDays, plainDateAddDuration, plainDateAddMonths, plainDateAddYears, plainDateDayOfWeek, plainDateDayOfYear, plainDateDaysUntil, plainDateFrom, plainDateToString, plainDateEquals, plainTimeAddDuration, plainTimeAddNanoseconds, plainTimeAddSeconds, plainTimeEquals, plainTimeFrom, plainTimeNanosecondsUntil, plainTimeSecondsUntil, plainTimeToString, durationFromFields, durationTotal } from "tyrus:temporal";
        const main = (): void => {
            try {
                const date: PlainDate = plainDateFrom("2026-07-09");
                console.log(plainDateToString(date));
                console.log(plainDateEquals(date, date));
                console.log(plainDateToString(plainDateAddDays(date, 1)));
                console.log(plainDateDayOfWeek(date));
                console.log(plainDateDayOfYear(date));
                console.log(plainDateToString(plainDateAddMonths(date, 1)));
                console.log(plainDateToString(plainDateAddYears(date, 1)));
                console.log(plainDateDaysUntil(date, plainDateAddDays(date, 1)));
                const time: PlainTime = plainTimeFrom("14:30:15.500");
                console.log(plainTimeToString(time));
                console.log(plainTimeEquals(time, time));
                const later: PlainTime = plainTimeAddSeconds(time, 60);
                console.log(plainTimeSecondsUntil(time, later));
                const shiftedTime: PlainTime = plainTimeAddNanoseconds(time, 750_000_000);
                console.log(plainTimeNanosecondsUntil(time, shiftedTime));
                const duration: Duration = durationFromFields({ years: 0, months: 0, weeks: 0, days: 0, hours: 1, minutes: 30, seconds: 0, milliseconds: 0, microseconds: 0, nanoseconds: 0 });
                console.log(durationTotal(duration, "minutes"));
                console.log(plainDateToString(plainDateAddDuration(date, duration)));
                console.log(plainTimeToString(plainTimeAddDuration(time, duration)));
            } catch (error: TemporalError) {
                console.error(error.message);
            }
        };
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-plain-date-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-codegen-plain-date-{}", std::process::id()));
    compile(
        &program,
        "plain_date_temporal",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_temporal_plain_date_from"));
    assert!(ir.contains("tyrus_temporal_plain_date_to_string"));
    assert!(ir.contains("tyrus_temporal_plain_date_equals"));
    assert!(ir.contains("tyrus_temporal_plain_date_add_days"));
    assert!(ir.contains("tyrus_temporal_plain_date_day_of_week"));
    assert!(ir.contains("tyrus_temporal_plain_date_day_of_year"));
    assert!(ir.contains("tyrus_temporal_plain_date_add_months"));
    assert!(ir.contains("tyrus_temporal_plain_date_add_years"));
    assert!(ir.contains("tyrus_temporal_plain_date_days_until"));
    assert!(ir.contains("tyrus_temporal_plain_time_from"));
    assert!(ir.contains("tyrus_temporal_plain_time_to_string"));
    assert!(ir.contains("tyrus_temporal_plain_time_equals"));
    assert!(ir.contains("tyrus_temporal_plain_time_add_seconds"));
    assert!(ir.contains("tyrus_temporal_plain_time_seconds_until"));
    assert!(ir.contains("tyrus_temporal_plain_time_add_nanoseconds"));
    assert!(ir.contains("tyrus_temporal_plain_time_nanoseconds_until"));
    assert!(ir.contains("tyrus_temporal_duration_from_fields"));
    assert!(ir.contains("tyrus_temporal_duration_total"));
    assert!(ir.contains("tyrus_temporal_plain_date_add_duration"));
    assert!(ir.contains("tyrus_temporal_plain_time_add_duration"));
    assert!(ir.contains("declare void @tyrus_temporal_plain_date_from({ ptr, i64 }, ptr)"));
    assert!(ir.contains("declare void @tyrus_temporal_plain_time_from({ ptr, i64 }, ptr)"));
    assert!(ir.contains("declare void @tyrus_temporal_duration_from_fields(ptr, ptr)"));
    assert!(ir.contains("declare i64 @tyrus_temporal_duration_total(ptr, { ptr, i64 })"));
    assert!(ir.contains("declare void @tyrus_temporal_plain_date_add_duration(ptr, ptr, ptr)"));
    assert!(ir.contains("declare void @tyrus_temporal_plain_time_add_duration(ptr, ptr, ptr)"));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn releases_every_owned_temporal_string_result() {
    let source = r#"
        import { PlainDateTime, PlainMonthDay, PlainYearMonth, TemporalError, ZonedDateTime, plainDateTimeFrom, plainDateTimeToString, plainMonthDayFrom, plainMonthDayToString, plainYearMonthFrom, plainYearMonthToString, zonedDateTimeFormat, zonedDateTimeFrom, zonedDateTimeToString } from "tyrus:temporal";
        const main = (): void => {
            try {
                const dateTime: PlainDateTime = plainDateTimeFrom("2026-08-07T14:30:00");
                const yearMonth: PlainYearMonth = plainYearMonthFrom("2026-08");
                const monthDay: PlainMonthDay = plainMonthDayFrom("08-07");
                const zoned: ZonedDateTime = zonedDateTimeFrom("2026-08-07T14:30:00-03:00[America/Sao_Paulo]");
                const dateTimeText: string = plainDateTimeToString(dateTime);
                const yearMonthText: string = plainYearMonthToString(yearMonth);
                const monthDayText: string = plainMonthDayToString(monthDay);
                const zonedText: string = zonedDateTimeToString(zoned);
                const formatted: string = zonedDateTimeFormat(zoned, "yyyy-MM-dd HH:mm");
                console.log(dateTimeText, yearMonthText, monthDayText, zonedText, formatted);
            } catch (error: TemporalError) {
                console.error(error.message);
            }
        };
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-owned-temporal-strings-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-owned-temporal-strings-output-{}",
        std::process::id()
    ));
    compile(
        &program,
        "owned_temporal_strings",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_temporal_plain_date_time_to_string"));
    assert!(ir.contains("tyrus_temporal_plain_year_month_to_string"));
    assert!(ir.contains("tyrus_temporal_plain_month_day_to_string"));
    assert!(ir.contains("tyrus_temporal_zoned_date_time_to_string"));
    assert!(ir.contains("tyrus_temporal_zoned_date_time_format"));
    assert!(ir.contains("declare void @tyrus_temporal_plain_date_time_from({ ptr, i64 }, ptr)"));
    assert!(ir.contains("declare void @tyrus_temporal_plain_year_month_from({ ptr, i64 }, ptr)"));
    assert!(ir.contains("declare void @tyrus_temporal_plain_month_day_from({ ptr, i64 }, ptr)"));
    assert!(ir.contains("declare void @tyrus_temporal_zoned_date_time_from({ ptr, i64 }, ptr)"));
    assert!(
        ir.matches("call void @tyrus_string_release_buffer(")
            .count()
            >= 5,
        "expected every owned temporal string to be released:\n{ir}"
    );
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_crypto_abi_for_bytes_aes_and_argon2_migration_checks() {
    let source = r#"
        import { argon2, cipher, digest, hmac, rand, timingSafeEqual } from "tyrus:crypto";
        import { EncodingError, utf8 } from "tyrus:encoding";
        function main(): void {
            try {
                const bytes: u8[] = [0, 1, 2, 0, 255];
                const key: u8[] = [
                    0, 1, 2, 3, 4, 5, 6, 7,
                    8, 9, 10, 11, 12, 13, 14, 15,
                    16, 17, 18, 19, 20, 21, 22, 23,
                    24, 25, 26, 27, 28, 29, 30, 31
                ];
                const encoded: u8[] = utf8.encode("abc");
                try {
                    const decoded: string = utf8.decode(encoded);
                    console.log(decoded);
                } catch (encodingError: EncodingError) {
                    console.error(encodingError.code);
                }
                const textHash: u8[] = digest.sha256("abc");
                const binaryHash: u8[] = digest.sha256(bytes);
                const hash384: u8[] = digest.sha384(bytes);
                const hash512: u8[] = digest.sha512(bytes);
                const legacyHash: u8[] = digest.md5(bytes);
                const mac: u8[] = hmac.sha256(bytes, key);
                const mac384: u8[] = hmac.sha384(bytes, key);
                const mac512: u8[] = hmac.sha512(bytes, key);
                const stream: DigestStream = digest.create("sha256");
                stream.update(bytes);
                const streamed: u8[] = stream.digest();
                stream.reset();
                stream.dispose();
                const encrypted: u8[] = cipher.aes.encrypt(bytes, key);
                const decrypted: u8[] = cipher.aes.decryptBytes(encrypted, key);
                const equal: boolean = timingSafeEqual(bytes, decrypted);
                const equalText: boolean = timingSafeEqual("same", "same");
                const randomBytes: u8[] = rand.randomBytes(16);
                const randomInteger: i64 = rand.randomInt(-10, 10);
                const randomFloat: f64 = rand.randomFloat();
                const uuid4: string = rand.uuidv4();
                const uuid7: string = rand.uuidv7();
                const ulid: string = rand.ulid();
                const migrate: boolean = argon2.needsRehash("$argon2id$v=19$m=65536,t=3,p=4$c29tZXNhbHQxMjM0NTY3OA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
            } catch (error: Error) {
                console.error(error.message);
            }
        }
        async function passwordFlow(): Promise<void> {
            const pepper: u8[] = [1, 2, 3, 4];
            const hash: string = await argon2.hash("password", {
                memoryCost: 65536,
                parallelism: 1,
                secret: pepper,
                timeCost: 3,
                type: "argon2id",
            });
            const valid: boolean = await argon2.verify(hash, "password", { secret: pepper });
            console.log(valid);
            return;
        }
    "#;
    let root = std::env::temp_dir().join(format!("tyrus-crypto-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-crypto-abi-{}", std::process::id()));
    compile(&program, "crypto_abi", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.split("\n\n").any(|block| {
            block.starts_with("crypto.error") && block.contains("call void @free(")
        }),
        "recoverable crypto failures must release values owned by the abandoned try scope:\n{ir}"
    );
    for symbol in [
        "tyrus_encoding_utf8_encode",
        "tyrus_encoding_utf8_decode",
        "tyrus_crypto_digest_sha256",
        "tyrus_crypto_digest_sha384",
        "tyrus_crypto_digest_sha512",
        "tyrus_crypto_digest_md5",
        "tyrus_crypto_hmac_sha256",
        "tyrus_crypto_hmac_sha384",
        "tyrus_crypto_hmac_sha512",
        "tyrus_crypto_digest_create",
        "tyrus_crypto_digest_stream_update",
        "tyrus_crypto_digest_stream_digest",
        "tyrus_crypto_digest_stream_reset",
        "tyrus_crypto_digest_stream_free",
        "tyrus_crypto_rand_random_bytes",
        "tyrus_crypto_rand_random_int",
        "tyrus_crypto_rand_random_float",
        "tyrus_crypto_rand_uuidv4",
        "tyrus_crypto_rand_uuidv7",
        "tyrus_crypto_rand_ulid",
        "tyrus_crypto_cipher_aes_encrypt",
        "tyrus_crypto_cipher_aes_decrypt_bytes",
        "tyrus_crypto_timing_safe_equal",
        "tyrus_crypto_argon2_needs_rehash",
        "tyrus_crypto_argon2_hash",
        "tyrus_crypto_argon2_verify",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` in generated IR");
    }
    assert!(
        !ir.contains("crypto.string.length"),
        "hashing text should read the byte length from the value:\n{ir}"
    );
    assert!(ir.contains("crypto.digest.output"));
    assert!(ir.contains("crypto.cipher.encrypt.output"));
    assert!(ir.contains("crypto.argon2.hash.options.memoryCost"));
    assert!(ir.contains("crypto.argon2.hash.options.secret"));
    assert!(ir.contains("crypto.argon2.verify.options.secret"));
    assert!(ir.contains("async.payload.drop.copy.array.data"));
    assert!(ir.contains("call void @free("));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn encoding_array_results_are_owned_by_their_bindings() {
    let source = r#"
        import { utf8, utf16 } from "tyrus:encoding";
        function main(): void {
            const bytes: u8[] = utf8.encode("owned bytes");
            const words: u16[] = utf16.encode("owned words");
            console.log(bytes.length + words.length);
        }
    "#;
    let ir = compile_to_ir(source, "owned-encoding-arrays");
    assert!(ir.contains("tyrus_encoding_utf8_encode"), "{ir}");
    assert!(ir.contains("tyrus_encoding_utf16_encode"), "{ir}");
    assert!(
        ir.matches("call void @free(").count() >= 2,
        "encoding array bindings must release their runtime buffers:\n{ir}"
    );
}

#[test]
fn encoding_hex_emits_runtime_symbols_and_owns_buffers() {
    let source = r#"
        import { hex } from "tyrus:encoding";
        function main(): void {
            const text: string = hex.encode([0xde, 0xad, 0xbe, 0xef]);
            const bytes: u8[] = hex.decode(text);
            console.log(text.length + bytes.length);
        }
    "#;
    let ir = compile_to_ir(source, "hex-encoding");
    assert!(ir.contains("tyrus_encoding_hex_encode"), "{ir}");
    assert!(ir.contains("tyrus_encoding_hex_decode"), "{ir}");
    assert!(
        ir.matches("call void @free(").count() >= 2,
        "hex encode string and decode bytes must release their runtime buffers:\n{ir}"
    );
}

#[test]
fn encoding_base_codecs_emit_runtime_symbols_and_own_buffers() {
    let source = r#"
        import { base64, base64Url, base32 } from "tyrus:encoding";
        function main(): void {
            const b: u8[] = [0xde, 0xad, 0xbe, 0xef];
            const a: string = base64.encode(b);
            const c: u8[] = base64Url.decode(a);
            const d: string = base32.encode(c);
            console.log(a.length + c.length + d.length);
        }
    "#;
    let ir = compile_to_ir(source, "base-encoding");
    assert!(ir.contains("tyrus_encoding_base64_encode"), "{ir}");
    assert!(ir.contains("tyrus_encoding_base64url_decode"), "{ir}");
    assert!(ir.contains("tyrus_encoding_base32_encode"), "{ir}");
    assert!(
        ir.matches("call void @free(").count() >= 1,
        "decoded bytes must release their runtime buffer:\n{ir}"
    );
    assert!(
        ir.matches("call void @tyrus_string_release_buffer(")
            .count()
            >= 2,
        "encoded base strings must release their runtime buffers:\n{ir}"
    );
}

#[test]
fn encoding_radix_emits_runtime_symbols_and_guards_errors() {
    let source = r#"
        import { radix } from "tyrus:encoding";
        function main(): void {
            const hex: string = radix.format(255, 16);
            const parsed: i64 = radix.parseI64(hex, 16);
            const unsigned: u64 = radix.parseU64(hex, 16);
            console.log(hex.length);
            console.log(parsed);
            console.log(unsigned);
        }
    "#;
    let ir = compile_to_ir(source, "radix-encoding");
    assert!(ir.contains("tyrus_encoding_radix_format"), "{ir}");
    assert!(ir.contains("tyrus_encoding_radix_parse_i64"), "{ir}");
    assert!(ir.contains("tyrus_encoding_radix_parse_u64"), "{ir}");
    assert!(ir.contains("tyrus_encoding_clear_error"), "{ir}");
    assert!(ir.contains("tyrus_encoding_take_error"), "{ir}");
    assert!(
        ir.matches("call void @tyrus_string_release_buffer(")
            .count()
            >= 1,
        "the formatted radix string must release its runtime buffer:\n{ir}"
    );
}

#[test]
fn emits_memory_zeroize_for_owned_strings_and_u8_arrays() {
    let source = r#"
        function main(): void {
            let secret: string = "token".slice(0);
            let bytes: u8[] = [1, 2, 3];
            __tyrus_memory_zeroize(secret);
            __tyrus_memory_zeroize(bytes);
        }
    "#;
    let ir = compile_to_ir(source, "memory-zeroize");
    assert!(ir.contains("tyrus_memory_zeroize_string"), "{ir}");
    assert!(ir.contains("tyrus_memory_zeroize_u8_array"), "{ir}");
}

#[test]
fn emits_memory_drop_for_owned_strings_and_u8_arrays() {
    let source = r#"
        function main(): void {
            let secret: string = "token".slice(0);
            let bytes: u8[] = [1, 2, 3];
            __tyrus_memory_drop(secret);
            __tyrus_memory_drop(bytes);
        }
    "#;
    let ir = compile_to_ir(source, "memory-drop");
    assert!(ir.contains("tyrus_string_release_buffer"), "{ir}");
    assert!(ir.contains("call void @free"), "{ir}");
}

#[test]
fn emits_memory_drop_for_native_collections() {
    let source = r#"
        function main(): void {
            let entries: Map<string, i32> = Map<string, i32>();
            entries.set("key", 1);
            __tyrus_memory_drop(entries);
        }
    "#;
    let ir = compile_to_ir(source, "memory-drop-native-collection");
    assert!(ir.contains("tyrus_map_free"), "{ir}");
}

#[test]
fn emits_memory_swap_and_replace_for_copy_bindings() {
    let source = r#"
        function main(): void {
            let left: i32 = 4;
            let right: i32 = 9;
            let first: string = "first".slice(0);
            let second: string = "second".slice(0);
            __tyrus_memory_swap(left, right);
            __tyrus_memory_swap(first, second);
            let source: string = "source".slice(0);
            let destination: string = "destination".slice(0);
            const previous: string = __tyrus_memory_replace(destination, source);
            print(previous, destination);
            const previous: i32 = __tyrus_memory_replace(left, 12);
            print(left, right, previous);
        }
    "#;
    let ir = compile_to_ir(source, "memory-swap-replace");
    assert!(ir.contains("memory.swap.left"), "{ir}");
    assert!(ir.contains("memory.swap.right"), "{ir}");
    assert!(ir.contains("memory.replace.old"), "{ir}");
    assert!(ir.contains("memory.replace.source.owned"), "{ir}");
}

#[test]
fn rejects_memory_swap_of_the_same_binding() {
    let error = compile_error(
        r#"
            function main(): void {
                let value: i32 = 4;
                __tyrus_memory_swap(value, value);
            }
        "#,
    );
    assert!(
        error.contains("two distinct mutable local bindings"),
        "{error}"
    );
}

#[test]
fn evaluates_memory_layout_queries_at_compile_time() {
    let source = r#"
        function main(): void {
            const size: usize = __tyrus_memory_size_of<i32>();
            const alignment: usize = __tyrus_memory_align_of<i32>();
            print(size, alignment);
        }
    "#;
    let ir = compile_to_ir(source, "memory-layout-query");
    assert!(!ir.contains("tyrus_memory_size_of"), "{ir}");
    assert!(!ir.contains("tyrus_memory_align_of"), "{ir}");
    assert!(ir.contains("i64 4"), "{ir}");
}

#[test]
fn emits_utf16_encoding_abi_for_aliased_namespaces() {
    let source = r#"
        import { EncodingError, utf16 as windowsText } from "tyrus:encoding";
        function main(): void {
            const units: u16[] = windowsText.encode("A😀");
            const littleEndian: u8[] = windowsText.encodeLE("A😀");
            const bigEndian: u8[] = windowsText.encodeBE("A😀");
            try {
                console.log(windowsText.decode(units));
                console.log(windowsText.decodeLE(littleEndian));
                console.log(windowsText.decodeBE(bigEndian));
            } catch (error: EncodingError) {
                console.error(error.code);
            }
        }
    "#;
    let root = std::env::temp_dir().join(format!("tyrus-encoding-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-encoding-abi-{}", std::process::id()));
    compile(&program, "encoding_abi", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    for symbol in [
        "tyrus_encoding_utf16_encode",
        "tyrus_encoding_utf16_encode_le",
        "tyrus_encoding_utf16_encode_be",
        "tyrus_encoding_utf16_decode",
        "tyrus_encoding_utf16_decode_le",
        "tyrus_encoding_utf16_decode_be",
        "tyrus_encoding_clear_error",
        "tyrus_encoding_take_error",
    ] {
        assert!(
            ir.contains(symbol),
            "missing `{symbol}` in generated IR:\n{ir}"
        );
    }
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_file(output.with_extension("ll"));
}

#[test]
fn emits_jwt_options_jwks_and_catchable_error_abi() {
    let source = r#"
        import { jwt } from "tyrus:crypto";

        interface SessionClaims {
            sub: string;
            amount: decimal;
        }

        function tokenFlow(): void {
            try {
                const secret: string = "0123456789abcdef0123456789abcdef";
                const payload: SessionClaims = { sub: "user-42", amount: 0.1d };
                const token: string = jwt.sign(payload, secret, {
                    algorithm: "HS384",
                    audience: "tyrus-api",
                    expiresIn: "2h",
                    issuer: "https://issuer.example",
                    keyId: "active-key",
                    subject: "user-42",
                });
                const claims: SessionClaims = jwt.verify<SessionClaims>(token, secret, {
                    algorithms: ["HS384"],
                    audience: "tyrus-api",
                    clockTolerance: 5,
                    issuer: "https://issuer.example",
                    maxAge: "2h",
                    subject: "user-42",
                });
                console.log(claims);
                try {
                    jwt.verify<SessionClaims>(token, secret);
                } catch (error: Error) {
                    console.log(error.message);
                }
            } catch (error: Error) {
                console.error(error.message);
            }
        }

        function main(): void {
            tokenFlow();
        }

        async function loadKeys(): Promise<void> {
            const keys: string = await jwt.fetchJwks("https://issuer.example/.well-known/jwks.json", { forceRefresh: true });
            console.log(keys);
        }
    "#;
    let root = std::env::temp_dir().join(format!("tyrus-jwt-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-jwt-abi-{}", std::process::id()));
    compile(&program, "jwt_abi", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    for symbol in [
        "tyrus_crypto_jwt_sign",
        "tyrus_crypto_jwt_verify",
        "tyrus_crypto_jwt_fetch_jwks",
        "tyrus_crypto_clear_error",
        "tyrus_crypto_take_error",
        "tyrus_json_builder_add_decimal",
        "tyrus_json_document_get_decimal",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` in generated IR");
    }
    assert!(ir.contains("crypto.jwt.sign.options"));
    assert!(ir.contains("crypto.jwt.verify.options"));
    assert!(ir.contains("crypto.jwt.sign.options.algorithm"));
    assert!(ir.contains("crypto.options.array.element"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn releases_top_level_crypto_results_before_synthetic_main_returns() {
    let source = r#"
        import { digest } from "tyrus:crypto";
        const bytes: u8[] = [1, 2, 3];
        const hash: u8[] = digest.sha256(bytes);
    "#;
    let root =
        std::env::temp_dir().join(format!("tyrus-crypto-global-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-crypto-global-{}", std::process::id()));
    compile(&program, "crypto_global", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.payload.drop.copy.array.data"));
    assert!(ir.contains("call void @free("));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn automatically_drops_digest_streams_and_disarms_explicit_dispose() {
    let source = r#"
        import { digest } from "tyrus:crypto";
        function automatic(): void throws Error {
            const stream: DigestStream = digest.create("sha256");
            stream.update("data");
        }
        function explicit(): void throws Error {
            const stream: DigestStream = digest.create("sha256");
            stream.dispose();
        }
    "#;
    let root =
        std::env::temp_dir().join(format!("tyrus-digest-stream-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-digest-stream-drop-{}", std::process::id()));
    compile(
        &program,
        "digest_stream_drop",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.matches("@tyrus_crypto_digest_stream_free").count() >= 3);
    assert!(ir.contains("%native.cleanup = load ptr"));
    assert!(ir.contains("store ptr null, ptr %stream"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn automatically_drops_digest_streams_stored_across_async_suspension() {
    let source = r#"
        import { argon2, digest } from "tyrus:crypto";

        async function hashWithStream(password: string): Promise<u8[]> throws Error {
            const stream: DigestStream = digest.create("sha256");
            stream.update("prefix");
            await argon2.hash(password);
            stream.update("suffix");
            return stream.digest();
        }
    "#;
    let root =
        std::env::temp_dir().join(format!("tyrus-async-digest-source-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-digest-{}", std::process::id()));
    compile(&program, "async_digest", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("__tyrus_async_drop___tyrus_module_0_hashWithStream"));
    assert!(ir.contains("async.payload.drop.digest.stream"));
    assert!(ir.contains("call void @tyrus_crypto_digest_stream_free"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn infers_void_return_type_for_a_concise_arrow_body_that_logs() {
    // A concise arrow body (`() => expr`) implicitly returns `expr`'s value.
    // When `expr` is a `console.log`/`error`/`warn` call -- a common
    // "one-liner" shape -- that value is `void`, but nothing about the call
    // itself carries a value type to infer from, so `resolved_fn_ret_type`
    // used to fail with "cannot infer the return type" even though the
    // shared type checker (and the LSP) already resolved it to `void`.
    for method in ["log", "error", "warn"] {
        let source = format!(
            r#"
            const hello = () => console.{method}("hi");

            function main() {{
                hello();
            }}
        "#
        );
        let tokens = tyrus_core::lexer::lex(&source).unwrap();
        let program = Parser::new(tokens).parse_program().unwrap();
        let output = std::env::temp_dir().join(format!(
            "tyrus-arrow-console-{method}-{}",
            std::process::id()
        ));
        compile(&program, "arrow_console", output.to_str().unwrap(), false)
            .unwrap_or_else(|error| panic!("console.{method} case must compile: {error}"));
        let _ = std::fs::remove_file(output.with_extension("ll"));
        let _ = std::fs::remove_file(output);
    }
}

#[test]
fn chained_comparison_evaluates_a_shared_middle_term_exactly_once() {
    // `a < obterValor() <= b` must call `obterValor` once, not once per
    // comparison it takes part in -- the whole point of `ChainedComparison`
    // over a naive `a < obterValor() && obterValor() <= b` desugaring.
    let source = r#"
        function obterValor(): i32 {
            return 25;
        }

        function main() {
            const a: i32 = 10;
            const b: i32 = 50;
            console.log(a < obterValor() <= b);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-chained-comparison-single-eval-{}",
        std::process::id()
    ));
    compile(
        &program,
        "chained_comparison_single_eval",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let call_count = ir.matches("call i32 @obterValor(").count();
    assert_eq!(
        call_count, 1,
        "expected exactly one call to obterValor:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn chained_comparison_short_circuits_with_conditional_branches() {
    // The chain must short-circuit like `&&` (a conditional branch per
    // comparison, not every comparison unconditionally evaluated), so a
    // later term's side effect never runs once an earlier comparison fails.
    let source = r#"
        function main() {
            const a: i32 = 10;
            const b: i32 = 20;
            const c: i32 = 30;
            console.log(a < b < c);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-chained-comparison-short-circuit-{}",
        std::process::id()
    ));
    compile(
        &program,
        "chained_comparison_short_circuit",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("chaincmp.next"),
        "expected a chaincmp.next block:\n{ir}"
    );
    assert!(
        ir.contains("chaincmp.merge"),
        "expected a chaincmp.merge block:\n{ir}"
    );
    assert!(ir.contains("br i1"), "expected a conditional branch:\n{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn template_format_specifiers_call_the_precision_and_padded_runtime_helpers() {
    // `${pi:.2f}` and `${id:04d}` delegate to dedicated runtime formatters
    // (`tyrus_format_f64_precision`, `tyrus_format_i128_padded`) instead of
    // the plain, unformatted `tyrus_format_f64`/`tyrus_format_i128` path
    // every other interpolated value takes.
    let source = r#"
        function main() {
            const pi: f64 = 3.141592;
            const id: i32 = 42;
            console.log(`Valor: ${pi:.2f} | Codigo: ${id:04d}`);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-template-format-specifiers-{}",
        std::process::id()
    ));
    compile(
        &program,
        "template_format_specifiers",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call { ptr, i64 } @tyrus_format_f64_precision("),
        "expected a call to tyrus_format_f64_precision:\n{ir}"
    );
    assert!(
        ir.contains("call { ptr, i64 } @tyrus_format_i128_padded("),
        "expected a call to tyrus_format_i128_padded:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn array_element_in_dispatches_to_the_same_helper_as_includes() {
    // `x in arr` must reuse `tyrus_array_index_of` (the `.includes()` path),
    // not a bespoke array-membership implementation.
    let source = r#"
        function main() {
            const nums: i32[] = [1, 2, 3];
            console.log(2 in nums);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-in-array-{}", std::process::id()));
    compile(&program, "in_array", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call i64 @tyrus_array_index_of("),
        "expected a call to tyrus_array_index_of:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn range_in_emits_a_bounds_check_with_no_allocation() {
    // `n in a..b` is a stack-only bounds check (`Range<T>` is Copy), the IR
    // must not call any allocator for it.
    let source = r#"
        function main() {
            const status: i32 = 204;
            console.log(status in 200..299);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-in-range-{}", std::process::id()));
    compile(&program, "in_range", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("range.ge") && ir.contains("range.end_ok"),
        "expected the range bounds-check instructions:\n{ir}"
    );
    assert!(
        !ir.contains("@malloc("),
        "a Range membership check must not allocate:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn range_contains_method_reuses_the_same_bounds_check_as_in() {
    let source = r#"
        function main() {
            const r = 0..10;
            console.log(r.contains(5));
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-range-contains-{}", std::process::id()));
    compile(&program, "range_contains", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("range.ge") && ir.contains("range.end_ok"),
        "expected the shared range bounds-check instructions:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn not_in_negates_the_membership_check_like_a_plain_not() {
    let source = r#"
        function main() {
            const nums: i32[] = [1, 2, 3];
            console.log(5 not in nums);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-not-in-{}", std::process::id()));
    compile(&program, "not_in", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call i64 @tyrus_array_index_of("),
        "expected `not in` to still dispatch through the array membership check:\n{ir}"
    );
    assert!(
        ir.contains("= xor i1"),
        "expected the shared boolean-negation codegen (same as a plain `!`):\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn structural_in_over_an_object_compares_field_names_by_length_and_bytes() {
    // The original "does this object have a field named `key`" behaviour must
    // survive for `Named`/`Object` receivers, now decided by comparing the
    // lengths first and only then the bytes.
    let source = r#"
        interface Point {
            x: i32,
            y: i32,
        }
        function main() {
            const p: Point = { x: 1, y: 2 };
            console.log("x" in p);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-in-object-{}", std::process::id()));
    compile(&program, "in_object", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call i32 @memcmp("),
        "expected the structural field-name comparison:\n{ir}"
    );
    assert!(
        !ir.contains("@strcmp"),
        "`strcmp` walks to a terminator the value no longer needs:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn closed_range_match_pattern_emits_signed_bounds_check() {
    let source = r#"
        function main() {
            const score: i32 = 85;
            match (score) {
                90..100 => { console.log("A"); }
                80..90  => { console.log("B"); }
                _       => { console.log("other"); }
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-match-range-closed-{}", std::process::id()));
    compile(
        &program,
        "match_range_closed",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("icmp sge") && ir.contains("icmp slt"),
        "expected a signed `>=` and `<` bounds check for `80..90`:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn compact_match_arms_codegen_as_returns() {
    let source = r#"
        function classify(score: i32): string {
            match (score) {
                90..=100 => "A";
                _ => "F";
            }
        }
    "#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-compact-match-{}", std::process::id()));
    compile(&program, "compact_match", output.to_str().unwrap(), false).unwrap();
    assert!(output.with_extension("ll").exists());
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn compact_match_arm_in_void_entry_point_returns_process_success() {
    let source = r#"
        const main = (value: boolean): void => {
            match (value) {
                true => { print("true"); }
                false => print("false");
            }
        };
    "#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-compact-main-match-{}", std::process::id()));
    compile(
        &program,
        "compact_main_match",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    assert!(output.with_extension("ll").exists());
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn optional_none_match_pattern_tests_the_box_and_unboxes_the_binding() {
    let source = r#"
        function main() {
            const absent: i32? = None;
            const present: i32? = 42;
            match (absent) {
                None => { console.log("absent"); }
                value => { console.log(value); }
            }
            match (present) {
                None => { console.log("missing"); }
                value => { console.log(value); }
            }
        }
    "#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-match-optional-none-{}", std::process::id()));
    compile(
        &program,
        "match_optional_none",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("match.none.0"),
        "expected optional None check:\n{ir}"
    );
    assert!(
        ir.contains("icmp eq ptr"),
        "expected pointer presence comparison:\n{ir}"
    );
    assert!(
        ir.contains("match.binding.value.payload"),
        "expected payload unboxing for the binding:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn inclusive_range_match_pattern_emits_a_le_upper_bound() {
    let source = r#"
        function main() {
            const score: i32 = 95;
            match (score) {
                90..=100 => { console.log("A"); }
                _ => { console.log("other"); }
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-match-range-inclusive-{}",
        std::process::id()
    ));
    compile(
        &program,
        "match_range_inclusive",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("icmp sle"),
        "expected an inclusive `<=` upper bound for `90..=100`:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn open_ended_range_match_patterns_emit_exactly_one_bound_check() {
    let source = r#"
        function main() {
            const age: u8 = 70;
            match (age) {
                0..18 => { console.log("minor"); }
                65..  => { console.log("senior"); }
                _     => { console.log("adult"); }
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-match-range-open-{}", std::process::id()));
    compile(
        &program,
        "match_range_open",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // `age` is `u8`, so an unsigned predicate is expected.
    assert!(
        ir.contains("icmp uge") && ir.contains("icmp ult"),
        "expected unsigned bounds checks for a `u8` subject:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn for_of_over_a_range_emits_a_counting_loop_with_no_array_materialization() {
    let source = r#"
        function main() {
            let sum: i32 = 0;
            for (const i of 0..5) {
                sum += i;
            }
            console.log(sum);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-forof-range-{}", std::process::id()));
    compile(&program, "forof_range", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("forof_range.cond") && ir.contains("forof_range.body"),
        "expected the range counting-loop blocks:\n{ir}"
    );
    assert!(
        !ir.contains("forof_data") && !ir.contains("@malloc("),
        "a for...of over a Range must not materialize an array:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn slice_via_index_syntax_emits_the_same_slice_call_as_calling_slice_by_hand() {
    // `arr[a..b]` desugars entirely in the parser to `arr.slice(a, b)`, the
    // same `tyrus_array_slice` call with the same arguments `.slice()` itself
    // emits. The two compiles are not byte-identical modules: cleanup order
    // for the scope's owned locals comes from a `HashMap` (`owned_native_vars`,
    // pre-existing and unrelated to slicing), whose iteration order varies
    // between separate `Codegen` instances, harmless (each buffer is still
    // freed exactly once either way), but it rules out a whole-module
    // equality assertion.
    let via_index = r#"
        function main() {
            const nums: i32[] = [10, 20, 30, 40, 50];
            const middle: i32[] = nums[1..4];
            console.log(middle);
        }
    "#;
    let via_method = r#"
        function main() {
            const nums: i32[] = [10, 20, 30, 40, 50];
            const middle: i32[] = nums.slice(1, 4);
            console.log(middle);
        }
    "#;
    let slice_call_line = |source: &str, tag: &str| -> String {
        let tokens = tyrus_core::lexer::lex(source).unwrap();
        let program = Parser::new(tokens).parse_program().unwrap();
        let output = std::env::temp_dir().join(format!("tyrus-slice-{tag}-{}", std::process::id()));
        compile(&program, "slice_ir", output.to_str().unwrap(), false).unwrap();
        let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
        let _ = std::fs::remove_file(output.with_extension("ll"));
        let _ = std::fs::remove_file(output);
        ir.lines()
            .find(|line| line.contains("call i32 @tyrus_array_slice("))
            .unwrap_or_else(|| panic!("expected a tyrus_array_slice call:\n{ir}"))
            .to_string()
    };
    let index_call = slice_call_line(via_index, "index");
    let method_call = slice_call_line(via_method, "method");
    assert_eq!(
        index_call, method_call,
        "arr[1..4] must emit the exact same tyrus_array_slice call as arr.slice(1, 4)"
    );
}

#[test]
fn string_array_slice_concat_toreversed_with_and_values_clone_their_elements() {
    // A raw byte copy only duplicates each `string` pointer, never the string
    // it points to, the destination array still frees its own elements at
    // scope exit, corrupting memory (confirmed under valgrind: an invalid
    // free pointing at a `.rodata` segment for a literal source). Each of
    // these five methods must instead call the owned-string runtime variant,
    // which `strdup`s every element.
    let source = r#"
        function main() {
            const letters: string[] = ["a", "b", "c", "d", "e"];
            console.log(letters[1..4]);
            console.log(letters.toReversed());
            console.log(letters.values());
            console.log(letters.concat(["f", "g"]));
            console.log(letters.with(0, "z"));
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-string-array-owned-{}", std::process::id()));
    compile(
        &program,
        "string_array_owned",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    for expected in [
        "call i32 @tyrus_array_slice_owned_strings(",
        "call i32 @tyrus_array_concat_owned_strings(",
        "call i32 @tyrus_array_with_owned_strings(",
    ] {
        assert!(
            ir.contains(expected),
            "expected a call to {expected}:\n{ir}"
        );
    }
    assert!(
        !ir.contains("call i32 @tyrus_array_slice(")
            && !ir.contains("call i32 @tyrus_array_concat(")
            && !ir.contains("call i32 @tyrus_array_with("),
        "a string[] receiver must never take the raw byte-copy path:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn values_registers_its_result_as_owned_like_every_other_allocating_array_method() {
    // `values()` allocates a fresh array through the exact same codegen as
    // `slice`/`toReversed`, but was missing from `array_method_allocates`, so
    // its result was never registered for cleanup at all, a leak for any
    // element type, and (after the fix above) unreachable code for owned
    // strings specifically, since nothing ever released the cloned elements
    // either.
    let source = r#"
        function main() {
            const nums: i32[] = [1, 2, 3];
            console.log(nums.values());
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-values-owned-{}", std::process::id()));
    compile(&program, "values_owned", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call void @free("),
        "expected the result of .values() to be released:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn split_at_emits_two_slice_calls_and_a_runtime_bounds_check() {
    let source = r#"
        function main() {
            const nums: i32[] = [1, 2, 3, 4, 5];
            let index: usize = 2;
            index = index + 1;
            const parts: [i32[], i32[]] = nums.splitAt(index);
            console.log(parts[0]);
            console.log(parts[1]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-split-at-{}", std::process::id()));
    compile(&program, "split_at_ir", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let slice_calls = ir.matches("call i32 @tyrus_array_slice(").count();
    assert!(
        slice_calls >= 2,
        "expected two tyrus_array_slice calls (one per half), found {slice_calls}:\n{ir}"
    );
    assert!(
        ir.contains("splitat_too_large"),
        "expected a dedicated splitAt bounds check block:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn split_at_clones_string_elements_into_both_halves() {
    // Shares codegen with `.slice()`: a raw byte copy would only duplicate
    // each `string` pointer, corrupting memory once both halves and their
    // shared source try to free the same allocation.
    let source = r#"
        function main() {
            const words: string[] = ["a", "b", "c", "d"];
            const parts = words.splitAt(2);
            console.log(parts[0]);
            console.log(parts[1]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-split-at-strings-{}", std::process::id()));
    compile(
        &program,
        "split_at_strings_ir",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let owned_slice_calls = ir
        .matches("call i32 @tyrus_array_slice_owned_strings(")
        .count();
    assert!(
        owned_slice_calls >= 2,
        "expected both halves to clone through tyrus_array_slice_owned_strings, found {owned_slice_calls}:\n{ir}"
    );
    assert!(
        !ir.contains("call i32 @tyrus_array_slice("),
        "a string[] receiver must never take the raw byte-copy path:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn split_at_registers_its_tuple_result_as_owned() {
    let source = r#"
        function main() {
            const words: string[] = ["a", "b", "c"];
            console.log(words.splitAt(1));
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-split-at-owned-{}", std::process::id()));
    compile(
        &program,
        "split_at_owned_ir",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call void @free("),
        "expected the discarded splitAt result to be released:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn binding_a_chained_allocating_method_call_frees_the_original_before_the_clone() {
    // `VarDecl`'s "nested owned" path (taken because the inner call's own
    // result is still separately pending) deep-clones the bound value into
    // its slot, then must also free the pre-clone original, which requires
    // recognizing a `MethodCall` as a provable allocation, not just a plain
    // user function call. Before the fix, neither `splitAt` chained through
    // a `Tuple` nor a plain `.slice().slice()` chain was recognized, so the
    // original silently leaked. Three full `[string[], string[]]` releases
    // are expected (two `tyrus_array_drop_string_contents` calls each, one
    // per tuple field): the inner call's own left-over pending entry (swept
    // by the following statement, unrelated to this fix), the freed
    // pre-clone original (this fix), and the bound clone's own scope-exit
    // release.
    let source = r#"
        function main() {
            const words: string[] = ["a", "b", "c"];
            const nested = words.splitAt(1)[1].splitAt(1);
            console.log(nested[0]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-chained-split-at-{}", std::process::id()));
    compile(
        &program,
        "chained_split_at_ir",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let drops = ir
        .matches("call void @tyrus_array_drop_string_contents(")
        .count();
    assert!(
        drops >= 6,
        "expected three full tuple releases (6 field drops): the inner \
         call's left-over entry, the freed original, and the bound clone; \
         found {drops}:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_the_string_element_of_a_returned_owned_tuple() {
    // A function returning `[i32, string]` is claimed by the caller as fully
    // owned, which relies on `emit_async_clone_value_into` actually cloning
    // the string element rather than copying its raw pointer. `Type::Tuple`
    // had no arm there (only the sibling drop function did, added for
    // `Map.entries()`), so it fell to the catch-all plain `store`: a tuple
    // literal's string field, a pointer to a static constant, never
    // allocated, was copied as-is, and the caller then freed it believing
    // it owned a fresh clone. `munmap_chunk(): invalid pointer` at runtime,
    // not a leak. This asserts the fix at the IR level: a `strdup` call
    // feeding the tuple's second field.
    let source = r#"
        function pair(): [i32, string] {
            return [42, "erro"];
        }

        function main() {
            const par = pair();
            console.log(par[0]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-tuple-owned-return-clone-{}",
        std::process::id()
    ));
    compile(
        &program,
        "tuple_owned_return_clone",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("@tyrus_string_share"),
        "expected the tuple's string element to be given its own reference:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn destructuring_a_direct_calls_owned_tuple_does_not_leave_a_dangling_pending_result() {
    // `ArrayDestructure`'s tuple branch only ever copied fields out with
    // `build_extract_value`; it never claimed, transferred, or discarded the
    // ownership `pair()`'s call site registered for its own return
    // (`record_owned_native_result`). The entry stayed pending past this
    // statement until whatever *next* called `discard_owned_native_result`,
    // here, `helper()` as a bare expression statement in a second,
    // separately-compiled function, froze a stale LLVM value reference
    // from the first function's already-finished IR into a `store` emitted
    // while compiling the second: "Instruction does not dominate all uses",
    // a build failure, not a runtime crash. `compile` returning `Ok` is
    // itself the regression guard; the `strdup` assertion confirms the
    // element was additionally redistributed to its own binding correctly
    // rather than merely not crashing.
    let source = r#"
        function pair(): [i32, string] {
            return [42, "erro"];
        }

        function main() {
            const [code, message] = pair();
            console.log(code);
            helper();
        }

        function helper(): void {
            console.log("hi");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-tuple-destructure-dangling-pending-{}",
        std::process::id()
    ));
    compile(
        &program,
        "tuple_destructure_dangling_pending",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("@tyrus_string_share"),
        "expected the destructured string element to get its own reference:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn reassigning_a_mutable_string_in_a_loop_emits_a_runtime_release_check() {
    // `prepare_owned_native_assignment` decides whether to release a
    // binding's previous value exactly once, at the single point in the AST
    // where an `Assign` statement compiles, correct for two separate
    // statements in straight-line code, but a loop compiles the same
    // `Assign` once and executes it many times, so a static decision can
    // never see what a *prior runtime iteration* of that store produced.
    // Every reassignment leaked but the last. Closed by giving a
    // `let`-declared `string` its own runtime ownership bit
    // (`mutable_string_ownership`), read and rewritten on every
    // reassignment: this asserts the fix at the IR level, a conditional
    // branch guarding the release, not a decision baked in once at compile
    // time.
    let source = r#"
        function main() {
            let s: string = "";
            for (let i: i32 = 0; i < 200; i += 1) {
                s = "x".toUpperCase();
            }
            console.log(s);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-mutable-string-reassignment-{}",
        std::process::id()
    ));
    compile(
        &program,
        "mutable_string_reassignment",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("release.mutable.string"),
        "expected a runtime release-if-owned branch inside the loop body:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn string_concatenation_registers_its_own_fresh_buffer_as_owned() {
    // `a + b` built a fresh `calloc`'d buffer via `emit_string_concat` but
    // never registered it as owned anywhere, `emit_binop`'s `BinOp::Add`
    // arm returned it unclaimed, so it leaked whether bound to a name,
    // discarded as a temporary, or reassigned in a loop. Closed by claiming
    // it at `emit_binop`'s own call site, the same way an allocating string
    // method already claims itself immediately after its own low-level
    // call, this asserts the fix at the IR level: a `strdup` is not
    // involved here, but the same `record_owned_native_result`-driven
    // release-at-scope-exit path a plain owned string binding already
    // takes must fire, which the string-concat leak test's valgrind result
    // is the real proof of; this test guards the narrower, faster-to-run
    // claim that concatenation *reaches* that registration at all.
    let source = r#"
        function main() {
            const s: string = "a" + "b";
            console.log(s);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-string-concat-owned-{}", std::process::id()));
    compile(
        &program,
        "string_concat_owned",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call void @tyrus_string_release_buffer("),
        "expected the concatenated buffer to be released at scope exit:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn object_literal_registers_a_boxed_optional_field_as_owned() {
    // A `T?` field coerced from a bare literal in an object literal passes
    // through `emit_optional_box`, which never registers its own release,
    // `emit_object_literal_fields` had no equivalent of `VarDecl`'s
    // registration at its own call site, so the box leaked: one
    // pointer-sized allocation per field, per construction. Closed by
    // registering it (`ReleasePlan::Value`) right where `VarDecl` does,
    // gated identically. This asserts the fix reaches codegen: without it,
    // nothing ever registers the object's own `Fields` release plan at all
    // (there is no *other* owned field here to trigger it), so no
    // `native.cleanup.field` extraction is ever emitted.
    let source = r#"
        interface Widget {
            name: string;
            label?: string;
        }

        function main() {
            const w: Widget = { name: "Neo", label: "value" };
            console.log(w.name);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-object-literal-boxed-optional-{}",
        std::process::id()
    ));
    compile(
        &program,
        "object_literal_boxed_optional",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("native.cleanup.field"),
        "expected the object's Fields release plan to extract and release the boxed field:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn an_object_field_read_from_a_binding_is_cloned_rather_than_aliased() {
    // Storing a binding into an object field copies it, and the copy used to
    // be shallow: it carried the very pointers the binding had allocated and
    // still released at its own scope exit. Whoever freed the object walked
    // its type and freed them a second time, a double free rather than a leak,
    // reached by any `const a: T = { ... }` with an optional field stored into
    // another literal.
    //
    // The language settles that this is a copy, not a move: the borrow checker
    // refuses `const b: T = a;` and asks for `&a`, yet accepts `a` inside a
    // literal and leaves the binding usable afterwards. A copy of an owned
    // value has to be a deep one, so the field takes the same clone `return`
    // takes when it hands an owned value to a caller.
    let source = r#"
        interface Options {
            path?: string;
            secure?: boolean;
        }

        interface Cookie {
            name: string;
            options?: Options;
        }

        function main() {
            const options: Options = { path: "/", secure: true };
            const cookies: Cookie[] = [{ name: "theme", options: options }];
            console.log(cookies.length);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-object-field-borrowed-place-{}",
        std::process::id()
    ));
    compile(
        &program,
        "object_field_borrowed_place",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("object.field.owned"),
        "expected the field read from a binding to be cloned:\n{ir}"
    );
    assert!(
        ir.contains("tyrus_string_share"),
        "expected the clone to reach the string nested in the optional field:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn synchronous_owned_field_assignment_promotes_the_root_binding() {
    // The literal starts with a static string and therefore has no allocation
    // to release. Assigning another string clones it into owned storage. The
    // root object must be promoted at that point so scope exit releases the new
    // field in addition to the old field released by the assignment itself.
    let source = r#"
        interface Record {
            label: string;
        }

        function main() {
            let row: Record = { label: "edge" };
            row.label = "written";
            console.log(row.label);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-synchronous-owned-field-assignment-{}",
        std::process::id()
    ));
    compile(
        &program,
        "synchronous_owned_field_assignment",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert_eq!(
        ir.matches("call void @tyrus_string_release_buffer(")
            .count(),
        2,
        "expected releases for the replaced field and its owned replacement at scope exit:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn array_map_releases_an_owned_callback_result_after_cloning_it() {
    let source = r#"
        function main() {
            const values: string[] = ["alpha", "beta"];
            const mapped: string[] = values.map((value) => value.toUpperCase());
            console.log(mapped[0]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-array-map-owned-callback-result-{}",
        std::process::id()
    ));
    compile(
        &program,
        "array_map_owned_callback_result",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let callback = ir
        .find("callback_call")
        .expect("expected the map callback call");
    let push = ir[callback..]
        .find("tyrus_array_push_owned_string")
        .map(|offset| callback + offset)
        .expect("expected the mapped string to be cloned into the output array");
    let release = ir[push..]
        .find("tyrus_string_release_buffer")
        .map(|offset| push + offset)
        .expect("expected the callback's owned result to be released after the clone");
    assert!(release > push);
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn object_update_registers_a_boxed_optional_field_as_owned() {
    // The `emit_object_update` (`{ ...base, field: value }`) sibling of the
    // object-literal fix above: an update never built its own `Fields`
    // release plan at all (the base's own, un-overridden fields are
    // aliased through it, not owned by this result, so walking all of them
    // would double-free whatever the base itself already owns), so its own
    // boxed field never had anywhere to register. A first attempt
    // registered the box but left it for the caller's general "nested
    // pending result" fallback to also pick up, which corrupted memory by
    // freeing the same box twice, since this exact literal shape never
    // triggered that fallback before and nothing forgot the registration
    // once the fallback (also fixed, for the allocating-override shape
    // below) started reaching it. Closed by making the registration
    // self-contained: taken back immediately via `take_owned_native_result`
    // into this update's own scoped `Fields` plan, exactly like the object
    // literal already does.
    let source = r#"
        interface Widget {
            name: string;
            label?: string;
        }

        function main() {
            const base: Widget = { name: "Ada" };
            const updated: Widget = { ...base, label: "value" };
            console.log(updated.name);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-object-update-boxed-optional-{}",
        std::process::id()
    ));
    compile(
        &program,
        "object_update_boxed_optional",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("native.cleanup.field"),
        "expected the update's own Fields release plan to extract and release the boxed field:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn object_update_with_an_already_allocating_optional_override_leaves_the_general_fallback_to_claim_it(
) {
    // `{ ...base, label: "value".toUpperCase() }`: the override's own value
    // is already a pending owned result (the raw string `.toUpperCase()`
    // registered) *before* it gets boxed into `label`'s `string?` storage.
    //
    // `ReleasePlan::Box` (introduced closing the `optionals/examples.tyr`
    // dominance crash, an object literal with an owned optional field,
    // boxed for a `return` inside one arm of an `if` whose other arm bare-
    // returns, left an orphaned pending entry nothing downstream could ever
    // match by identity again) changed *how* this case gets claimed: the
    // generic `(_, Optional(inner))` boxing arm now takes the raw string's
    // own pending entry and re-registers it against the box itself before
    // this update's own field processing ever sees it, so `boxed_here`'s
    // gate (`pending_owned_native_results.is_empty()`) now finds the box's
    // *own* new entry already there and correctly folds it into this
    // update's `Fields` plan directly, the same way every other override
    // is claimed. The recursive, expression-shape-driven fallback this test
    // originally guarded (`emit_async_cleanup_source_expression`'s
    // `Type::Named`/`Type::Object` arm reaching an `ObjectUpdate` override)
    // is no longer what frees this specific shape, confirmed clean with
    // valgrind reporting zero heap blocks in use at exit across 200
    // iterations before and after this change, so this now asserts the more
    // direct path fires instead: the field is released through `Fields`,
    // recursing into `ReleasePlan::Box`'s own release block.
    let source = r#"
        interface Widget {
            name: string;
            label?: string;
        }

        function main() {
            const base: Widget = { name: "Ada" };
            const updated: Widget = { ...base, label: "value".toUpperCase() };
            console.log(updated.name);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-object-update-boxed-allocating-{}",
        std::process::id()
    ));
    compile(
        &program,
        "object_update_boxed_allocating",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("native.cleanup.field") && ir.contains("native.cleanup.box.inner"),
        "expected the override to be released through Fields, recursing into ReleasePlan::Box:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_parameterless_named_async_void_function() {
    let source = r#"
        async function load(): Promise<void> {
            console.log("loaded");
            return;
        }

        async function main(): Promise<void> {
            await load();
            console.log("done");
            return;
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-function-{}", std::process::id()));
    compile(&program, "async_function", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("__tyrus_async_poll_load"));
    assert!(ir.contains("define ptr @load()"));
    assert!(ir.contains("tyrus_async_task_await"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn stores_copy_parameters_in_named_async_frames() {
    let source = r#"
        async function load(value: i32): Promise<void> {
            console.log(value);
        }

        async function main(): Promise<void> {
            await load(41);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-param-{}", std::process::id()));
    compile(&program, "async_param", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("define ptr @load(i32"));
    assert!(ir.contains("async.frame.param.value"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn retains_promise_parameters_and_releases_async_frame_handles() {
    let source = r#"
        async function forward(value: Promise<i32>): Promise<i32> {
            return await value;
        }

        async function main(): Promise<void> {
            const source: Promise<i32> = Promise.resolve(41);
            const value: i32 = await forward(source);
            console.log(value);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-promise-param-{}", std::process::id()));
    compile(
        &program,
        "async_promise_param",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.param.retain"));
    assert!(ir.contains("async.await.retain"));
    assert!(ir.contains("__tyrus_async_drop_forward"));
    assert!(ir.contains("async.drop.dependency.present"));
    assert!(ir.contains("async.drop.value.present"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn adopts_direct_promise_returns_without_an_extra_async_frame_suspension() {
    let source = r#"
        async function source(): Promise<i32> {
            return 42;
        }

        async function fromParameter(value: Promise<i32>): Promise<i32> {
            return value;
        }

        async function fromCall(): Promise<i32> {
            return source();
        }

        async function inferred() {
            return source();
        }

        async function main(): Promise<void> {
            const first: i32 = await fromParameter(source());
            const second: i32 = await fromCall();
            const third: i32 = await inferred();
            console.log(first + second + third);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-direct-adopt-{}", std::process::id()));
    compile(
        &program,
        "async_direct_adopt",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_promise_adopt"));
    assert!(ir.contains("async.return.adopt"));
    assert!(ir.contains("call void @tyrus_promise_free(ptr %call)"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn supports_defaulted_and_validated_copy_async_parameters() {
    let source = r#"
        async function load(@min(1) value: i32 = 41): Promise<i32> {
            return value;
        }

        async function main(): Promise<void> {
            const value: i32 = await load();
            console.log(value);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-default-param-{}", std::process::id()));
    compile(
        &program,
        "async_default_param",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.param.value"));
    assert!(ir.contains("@min(1)"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_and_releases_optional_copy_async_parameters() {
    let source = r#"
        async function valueOrDefault(value?: i32): Promise<i32> {
            return value ?? 41;
        }

        async function main(): Promise<void> {
            const missing: i32 = await valueOrDefault();
            const present: i32 = await valueOrDefault(42);
            console.log(missing + present);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-optional-param-{}", std::process::id()));
    compile(
        &program,
        "async_optional_param",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.optional.clone"));
    assert!(ir.contains("async.drop.value.present"));
    assert!(ir.contains("release.optional"));
    assert!(ir.contains("async.argument.optional.release"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn persists_copy_array_rest_and_destructured_async_parameters() {
    let source = r#"
        interface Pair { left: i32; right: i32; }

        async function fromArray([left, right]: i32[]): Promise<i32> {
            await Promise.resolve();
            return left + right;
        }

        async function fromObject({ left, right }: Pair): Promise<i32> {
            await Promise.resolve();
            return left + right;
        }

        async function fromRest(...values: i32[]): Promise<i32> {
            await Promise.resolve();
            return values[0] + values[1];
        }

        async function main(): Promise<void> {
            const arrayValue: i32 = await fromArray([20, 22]);
            const objectValue: i32 = await fromObject({ left: 20, right: 22 });
            const restValue: i32 = await fromRest(20, 22);
            console.log(arrayValue + objectValue + restValue);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-pattern-param-{}", std::process::id()));
    compile(
        &program,
        "async_pattern_param",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.param.array.clone"));
    assert!(ir.contains("async.param.array.data"));
    assert!(ir.contains("async.drop.__tyrus_async_param_0.data"));
    assert!(ir.contains("__tyrus_async_poll_fromObject"));
    assert!(ir.contains("__tyrus_async_poll_fromRest"));
    // A rest parameter of Copy elements must clone into the frame like every
    // other array parameter. Adopting the caller's buffer by pointer gave it
    // two owners, the caller releases the synthesized rest array right after
    // the call, and the frame's drop glue released it again, and, because an
    // async frame outlives the call, reading `values[i]` afterwards was a
    // use-after-free.
    let rest_poll = ir
        .split("define")
        .find(|function| function.contains("__tyrus_async_poll_fromRest"))
        .expect("missing `fromRest` poll function in generated IR");
    assert!(
        rest_poll.contains("tyrus_array_slice"),
        "rest parameter adopts the caller's buffer instead of cloning it"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn deeply_clones_and_releases_string_array_async_parameters() {
    let source = r#"
        async function fromArray(values: string[]): Promise<usize> {
            await Promise.resolve();
            return values[0].length + values[1].length;
        }

        async function fromPattern([left, right]: string[]): Promise<usize> {
            await Promise.resolve();
            return left.length + right.length;
        }

        async function fromRest(...values: string[]): Promise<usize> {
            await Promise.resolve();
            return values[0].length + values[1].length;
        }

        async function main(): Promise<void> {
            const direct: usize = await fromArray(["twenty", "two"]);
            const destructured: usize = await fromPattern(["twenty", "two"]);
            const rest: usize = await fromRest("twenty", "two");
            console.log(direct + destructured + rest);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-string-array-{}", std::process::id()));
    compile(
        &program,
        "async_string_array",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_array_clone_strings"));
    assert!(ir.contains("async.param.string.array.clone"));
    assert!(ir.contains("@tyrus_array_drop_string_contents"));
    assert!(ir.contains("async.return.source.array.data"));
    assert!(ir.contains("__tyrus_async_poll_fromPattern"));
    assert!(ir.contains("__tyrus_async_poll_fromRest"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_and_releases_string_fields_in_async_object_parameters() {
    let source = r#"
        interface User { name: string; aliases: string[]; age: usize; }

        async function fromObject(value: User): Promise<usize> {
            await Promise.resolve();
            return value.name.length + value.aliases[0].length + value.age;
        }

        async function fromPattern({ name, aliases, age }: User): Promise<usize> {
            await Promise.resolve();
            return name.length + aliases[0].length + age;
        }

        async function main(): Promise<void> {
            const direct: usize = await fromObject({ name: "Ada", aliases: ["A"], age: 38 });
            const destructured: usize = await fromPattern({ name: "Ada", aliases: ["A"], age: 38 });
            console.log(direct + destructured);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-object-param-{}", std::process::id()));
    compile(
        &program,
        "async_object_param",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.payload.name.value"));
    assert!(ir.contains("async.payload.aliases.value"));
    assert!(ir.contains("async.payload.string.array.clone"));
    assert!(ir.contains("async.payload.drop.name.slot"));
    assert!(ir.contains("async.payload.drop.aliases.slot"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn deeply_clones_and_releases_nested_async_object_parameters() {
    let source = r#"
        interface Profile { name: string; aliases: string[]; }
        interface User { id: i32; profile: Profile; }

        async function userName(value: User): Promise<string> {
            await Promise.resolve();
            return value.profile.name;
        }

        async function main(): Promise<void> {
            await userName({
                id: 1,
                profile: { name: "Ada", aliases: ["A"] },
            });
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-nested-object-param-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_nested_object_param",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.payload.profile.value"));
    assert!(ir.contains("async.payload.name.value"));
    assert!(ir.contains("async.payload.aliases.value"));
    assert!(ir.contains("async.payload.drop.profile.slot"));
    assert!(ir.contains("async.payload.drop.name.slot"));
    assert!(ir.contains("async.payload.drop.aliases.slot"));
    assert!(ir.contains("async.return.source.array.data"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_copy_payload_for_named_async_function() {
    let source = r#"
        async function load(): Promise<i32> {
            return 41;
        }

        async function main(): Promise<void> {
            await load();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-payload-{}", std::process::id()));
    compile(&program, "async_payload", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.payload"));
    assert!(ir.contains("async.fulfill.value"));
    assert!(ir.contains("call i32 @tyrus_promise_fulfill"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_named_async_await_and_return_await_payload() {
    let source = r#"
        async function source(): Promise<i32> {
            return 41;
        }

        async function delegated(): Promise<i32> {
            return await source();
        }

        async function main(): Promise<void> {
            await delegated();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-return-await-{}", std::process::id()));
    compile(&program, "return_await", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("__tyrus_async_poll_delegated"));
    assert!(ir.contains("async.await.payload"));
    assert!(ir.contains("async.fulfill.value"));
    assert!(ir.contains("tyrus_promise_propagate_failure"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn stores_awaited_payload_in_an_async_binding() {
    let source = r#"
        async function source(): Promise<i32> {
            return 41;
        }

        async function main(): Promise<void> {
            const value: i32 = await source();
            console.log(value);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-await-binding-{}", std::process::id()));
    compile(&program, "await_binding", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.await.binding.payload"));
    assert!(ir.contains("async.frame.local.value"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn transfers_owned_awaited_bindings_and_assignments_into_the_async_frame() {
    let source = r#"
        async function source(value: string): Promise<string> {
            return value;
        }

        async function main(): Promise<void> {
            let value: string = await source("first");
            value = await source("second");
            console.log(value);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-owned-await-binding-assignment-{}",
        std::process::id()
    ));
    compile(
        &program,
        "owned_await_binding_assignment",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.await.binding.payload"));
    assert!(ir.contains("async.payload.drop.string"));
    assert!(
        ir.contains("async.payload.drop.string") && ir.contains("@tyrus_string_release_buffer"),
        "an async payload's string must be released through its ownership bit"
    );
    assert!(
        ir.contains("async.payload.drop.string") && ir.contains("@tyrus_string_release_buffer"),
        "an awaited binding's string must be released through its ownership bit"
    );
    assert!(
        ir.contains("@tyrus_string_release_buffer"),
        "a captured string must be released through its ownership bit"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn replaces_repeated_owned_await_bindings_before_the_next_loop_iteration() {
    let source = r#"
        async function source(value: string): Promise<string> {
            return value + "!";
        }

        async function main(): Promise<void> {
            for (let index: i32 = 0; index < 2; index += 1) {
                const value: string = await source("value");
                console.log(value);
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-repeated-owned-await-binding-{}",
        std::process::id()
    ));
    compile(
        &program,
        "repeated_owned_await_binding",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.local.initialized"));
    assert!(ir.contains("async.local.drop"));
    assert!(ir.contains("async.payload.drop.string"));
    assert!(ir.contains("@tyrus_string_release_buffer"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_async_try_catch_finally_for_rejected_await() {
    let source = r#"
        async function main(): Promise<void> {
            try {
                const failure: Error = { message: "boom", code: "ERR_BOOM" };
                console.log("before");
                await Promise.reject(failure);
                console.log("unreachable");
            } catch (error: Error) {
                console.log(error.message);
            } finally {
                console.log("cleanup");
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-try-{}", std::process::id()));
    compile(&program, "async_try", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("promise.reject"));
    assert!(ir.contains("async.error.message.clone"));
    assert!(ir.contains("async.try.recovered"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_multiple_suspensions_inside_one_async_try() {
    let source = r#"
        async function pause(): Promise<void> {}

        async function main(): Promise<void> {
            try {
                await pause();
                console.log("between");
                await pause();
                console.log("after");
            } catch (error: Error) {
                console.error(error.message);
            } finally {
                console.log("cleanup");
            }
            console.log("joined");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-multiple-try-awaits-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_multiple_try_awaits",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.state.2"));
    assert!(ir.contains("async.try.recovered"));
    assert!(ir.matches("async.await.state").count() >= 2);
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_ordered_aggregate_error_binding_for_promise_any() {
    let source = r#"
        async function main(): Promise<void> {
            try {
                const first: Error = { message: "first", code: "ERR_FIRST" };
                const second: Error = { message: "second", code: "ERR_SECOND" };
                await Promise.any([Promise.reject(first), Promise.reject(second)]);
            } catch (error: AggregateError) {
                console.log(error.message);
                console.log(error.errors.length);
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-aggregate-error-{}", std::process::id()));
    compile(&program, "aggregate_error", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_promise_any"));
    assert!(ir.contains("tyrus_promise_clone_aggregate_error"));
    assert!(ir.contains("tyrus_drop_async_aggregate_error"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_a_noncapturing_async_closure() {
    let source = r#"
        function increment(value: i32): i32 {
            return value + 1;
        }

        function setup(): void {
            const task = async (value: i32): Promise<i32> => {
                return increment(value);
            };
        }

        async function main(): Promise<void> {
            setup();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-closure-{}", std::process::id()));
    compile(&program, "async_closure", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("__tyrus_async_arrow_"));
    assert!(ir.contains("__tyrus_async_poll___tyrus_async_arrow_"));
    assert!(ir.contains("__tyrus_async_arrow_0_closure"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_copy_capture_for_async_closure() {
    let source = r#"
            function setup(): void {
                const captured: i32 = 41;
                const task = async (): Promise<i32> => {
                    return captured + 1;
                };
            }
        "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-capture-{}", std::process::id()));
    compile(&program, "async_capture", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.closure.environment"));
    assert!(ir.contains("async.closure.capture.value"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_and_drops_owned_capture_for_async_closure() {
    let source = r#"
        function setup(): void {
            const captured: string = "ready";
            const task = async (): Promise<string> => {
                return captured;
            };
            task();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-owned-capture-{}", std::process::id()));
    compile(
        &program,
        "async_owned_capture",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.payload.string.clone"));
    assert!(ir.contains("_environment_drop"));
    assert!(ir.contains("async.closure.capture.drop"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_owned_string_payload_with_clone_and_deep_cleanup() {
    let source = r#"
            async function load(): Promise<string> {
                return "value";
            }
        "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-string-{}", std::process::id()));
    compile(&program, "async_string", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.payload.string.clone"));
    assert!(ir.contains("tyrus_drop_async_string"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_owned_copy_array_payload_and_transfers_it_through_return_await() {
    let source = r#"
        async function values(): Promise<i32[]> {
            return [1, 2, 3];
        }

        async function delegated(): Promise<i32[]> {
            return await values();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-array-{}", std::process::id()));
    compile(&program, "async_array", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_drop_async_copy_array"));
    assert!(ir.contains("tyrus_promise_take_value"));
    assert!(ir.contains("async.await.payload"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_and_drops_owned_string_array_async_payloads() {
    let source = r#"
        async function labels(): Promise<string[]> {
            return ["ready", "done"];
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-string-array-payload-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_string_array_payload",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.payload.string.array.clone"));
    assert!(ir.contains("tyrus_drop_async_string_array"));
    assert!(ir.contains("async.return.source.array.data"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_and_drops_nested_object_async_payloads() {
    let source = r#"
        interface Metadata {
            label: string;
            aliases: string[];
        }

        interface Result {
            status: i32;
            metadata: Metadata;
        }

        async function result(): Promise<Result> {
            return {
                status: 200,
                metadata: { label: "ready", aliases: ["ok", "done"] },
            };
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-object-payload-{}", std::process::id()));
    compile(
        &program,
        "async_object_payload",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.payload.label.value"));
    assert!(ir.contains("async.payload.aliases.value"));
    assert!(ir.contains("__tyrus_drop_async_payload_"));
    assert!(ir.contains("tyrus_array_drop_string_contents"));
    assert!(ir.contains("async.return.source.aliases"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_and_drops_arrays_of_owned_objects_in_async_payloads_and_parameters() {
    let source = r#"
        interface User {
            name: string;
        }

        async function users(values: User[]): Promise<User[]> {
            return [{ name: "Ada" }, { name: "Grace" }];
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-owned-object-array-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_owned_object_array",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_array_clone_owned"));
    assert!(ir.contains("tyrus_array_drop_owned_contents"));
    assert!(ir.contains("__tyrus_clone_async_element_"));
    assert!(ir.contains("__tyrus_drop_async_element_"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_and_drops_owned_optional_async_payloads_and_parameters() {
    // The widening box owns its slot, not the value inside it, so the release path
    // must not free a static literal, and a bare `return;` must resolve with an
    // empty optional rather than a void payload. Both used to compile and crash at
    // run time; `async_runtime.rs` covers the behaviour end to end.
    let source = r#"
        interface User {
            name: string;
        }

        async function optionalUser(value?: User): Promise<User?> {
            return value;
        }

        async function main(): Promise<void> {
            await optionalUser({ name: "ada".toUpperCase() });
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-owned-optional-{}", std::process::id()));
    compile(
        &program,
        "async_owned_optional",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.optional.clone"));
    assert!(ir.contains("async.payload.drop.optional"));
    assert!(ir.contains("async.frame.param.store"));
    assert!(ir.contains("async.argument.optional.release"));
    assert!(ir.contains("async.argument.optional.inner"));
    assert!(ir.contains("async.return.source.name"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn persists_and_drops_recursive_owned_locals_across_awaits() {
    let source = r#"
        interface User {
            name: string;
        }

        async function pause(): Promise<void> {}

        async function main(): Promise<void> {
            const users: User[] = [{ name: "Ada" }, { name: "Grace" }];
            await pause();
            console.log(users.length);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-owned-local-{}", std::process::id()));
    compile(
        &program,
        "async_owned_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.users"));
    assert!(ir.contains("tyrus_array_clone_owned"));
    assert!(ir.contains("tyrus_array_drop_owned_contents"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_copy_awaits_inside_initializers_arguments_and_returns() {
    let source = r#"
        async function value(): Promise<i32> {
            return 20;
        }

        function add(left: i32, right: i32): i32 {
            return left + right;
        }

        async function total(): Promise<i32> {
            const doubled: i32 = (await value()) * 2;
            console.log(add(doubled, await value()));
            return add(await value(), 2);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-expression-await-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_expression_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.await.value"));
    assert!(ir.contains("async.continuation.value"));
    assert!(ir.contains("async.state.3"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_multiple_copy_awaits_in_one_linear_expression() {
    let source = r#"
        async function value(input: i32): Promise<i32> {
            return input;
        }

        async function nested(input: i32): Promise<i32> {
            return input;
        }

        async function main(): Promise<void> {
            const total: i32 = (await value(20)) + (await value(22));
            const result: i32 = await nested(await value(total));
            console.log(result);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-multiple-expression-awaits-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_multiple_expression_awaits",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.state.4"));
    assert!(ir.matches("async.frame.await.value").count() >= 4);
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn preserves_short_circuit_and_ternary_guards_around_await() {
    let source = r#"
        async function flag(): Promise<boolean> { return true; }
        async function value(): Promise<i32> { return 42; }
        async function fallback(input?: i32): Promise<i32> {
            return input ?? await value();
        }

        async function main(): Promise<void> {
            const andValue: boolean = false && await flag();
            const orValue: boolean = true || await flag();
            const thenValue: i32 = true ? await value() : 0;
            const elseValue: i32 = true ? 0 : await value();
            const fallbackValue: i32 = await fallback();
            const presentValue: i32 = await fallback(7);
            console.log(andValue, orValue, thenValue, elseValue, fallbackValue, presentValue);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-expression-guards-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_expression_guards",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.expression.guard.schedule"));
    assert!(ir.contains("async.expression.guard.bypass"));
    assert!(ir.contains("async.expression.guard.after"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_a_copy_await_in_an_async_condition() {
    let source = r#"
        async function enabled(): Promise<boolean> {
            return true;
        }

        async function main(): Promise<void> {
            if (await enabled()) {
                console.log("enabled");
            } else {
                console.log("disabled");
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-condition-await-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_condition_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.if.selected"));
    assert!(ir.contains("async.if.alternative"));
    assert!(ir.contains("async.if.after"));
    assert!(!ir.contains("async.frame.await.value"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_repeated_awaits_in_a_while_condition_with_break_and_continue_targets() {
    let source = r#"
        async function belowLimit(value: i32): Promise<boolean> {
            return value < 3;
        }

        async function main(): Promise<void> {
            let count: i32 = 0;
            while (await belowLimit(count)) {
                count += 1;
                if (count === 1) {
                    continue;
                }
                if (count > 10) {
                    break;
                }
            }
            console.log(count);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-while-await-{}", std::process::id()));
    compile(
        &program,
        "async_while_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.while.body"));
    assert!(ir.contains("async.while.schedule"));
    assert!(ir.contains("async.while.after"));
    assert!(ir.contains("call ptr @belowLimit"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_repeated_awaits_in_a_do_while_condition_after_the_first_body() {
    let source = r#"
        async function belowLimit(value: i32): Promise<boolean> {
            return value < 3;
        }

        async function main(): Promise<void> {
            let count: i32 = 0;
            do {
                count += 1;
                if (count === 1) {
                    continue;
                }
                if (count > 10) {
                    break;
                }
            } while (await belowLimit(count));
            console.log(count);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-do-while-await-{}", std::process::id()));
    compile(
        &program,
        "async_do_while_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.do_while.body"));
    assert!(ir.contains("async.do_while.schedule"));
    assert!(ir.contains("async.do_while.after"));
    assert!(ir.contains("call ptr @belowLimit"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_repeated_awaits_in_a_for_condition_with_ordered_update() {
    let source = r#"
        async function belowLimit(value: i32): Promise<boolean> {
            return value < 3;
        }

        async function main(): Promise<void> {
            let total: i32 = 0;
            for (let index: i32 = 0; await belowLimit(index); index += 1) {
                if (index === 0) {
                    continue;
                }
                total += index;
                if (total > 10) {
                    break;
                }
            }
            console.log(total);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-for-await-{}", std::process::id()));
    compile(&program, "async_for_await", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.for.body"));
    assert!(ir.contains("async.for.update"));
    assert!(ir.contains("async.for.schedule"));
    assert!(ir.contains("async.for.after"));
    assert!(ir.contains("async.frame.local.index"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_a_direct_await_inside_the_selected_if_branch() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function label(): Promise<string> { return "ready"; }

        async function main(): Promise<void> {
            const enabled: boolean = true;
            if (enabled) {
                const nested: string = "nested".toUpperCase();
                console.log("before");
                await pause();
                console.log(nested);
                const resumedLabel: string = await label();
                console.log(resumedLabel);
                console.log("after");
            } else {
                console.log("disabled");
            }
            console.log("joined");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-if-branch-await-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_if_branch_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.if.selected"));
    assert!(ir.contains("async.if.alternative"));
    assert!(ir.contains("async.if.after"));
    assert!(ir.contains("async.frame.local.nested"));
    assert!(ir.contains("async.frame.local.resumedLabel"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_multiple_awaits_inside_the_selected_if_branch() {
    let source = r#"
        async function pause(): Promise<void> {}

        async function main(): Promise<void> {
            const enabled: boolean = true;
            if (enabled) {
                console.log("before");
                await pause();
                console.log("between");
                await pause();
                console.log("after");
            } else {
                console.log("disabled");
            }
            console.log("joined");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-if-branch-multiple-awaits-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_if_branch_multiple_awaits",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("i32 2"));
    assert!(ir.contains("async.if.after"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_a_repeated_await_inside_a_while_body() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function step(): Promise<i32> { return 1; }

        async function main(): Promise<void> {
            let count: i32 = 0;
            while (count < 4) {
                const iterationLabel: string = "loop".toUpperCase();
                await pause();
                const increment: i32 = await step();
                count += increment;
                await pause();
                console.log(iterationLabel);
                if (count === 2) {
                    continue;
                }
                if (count === 3) {
                    break;
                }
            }
            console.log(count);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-while-body-await-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_while_body_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.while_body.condition"));
    assert!(ir.contains("async.while_body.selected"));
    assert!(ir.contains("async.while_body.after"));
    assert!(ir.contains("async.local.previous.string"));
    assert!(ir.contains("async.frame.local.increment"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_a_repeated_await_inside_a_do_while_body() {
    let source = r#"
        async function pause(): Promise<void> {}

        async function main(): Promise<void> {
            let count: i32 = 0;
            do {
                await pause();
                count += 1;
                await pause();
            } while (count < 3);
            console.log(count);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-do-while-body-await-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_do_while_body_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.do_while_body.selected"));
    assert!(ir.contains("async.do_while_body.condition"));
    assert!(ir.contains("async.do_while_body.after"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_a_repeated_await_inside_a_for_body() {
    let source = r#"
        async function pause(): Promise<void> {}

        async function main(): Promise<void> {
            let total: i32 = 0;
            for (let index: i32 = 0; index < 4; index += 1) {
                await pause();
                if (index === 1) {
                    continue;
                }
                await pause();
                total += index;
                if (total > 2) {
                    break;
                }
            }
            console.log(total);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-for-body-await-{}", std::process::id()));
    compile(
        &program,
        "async_for_body_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.for_body.selected"));
    assert!(ir.contains("async.for_body.update"));
    assert!(ir.contains("async.for_body.condition"));
    assert!(ir.contains("async.for_body.after"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_a_repeated_await_inside_a_for_of_body() {
    let source = r#"
        async function pause(): Promise<void> {}

        async function main(): Promise<void> {
            const values: i32[] = [1, 2, 3];
            let total: i32 = 0;
            for (const value of values) {
                await pause();
                total += value;
                await pause();
            }
            console.log(total);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-for-of-body-await-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_for_of_body_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.for_of.condition"));
    assert!(ir.contains("async.for_of.selected"));
    assert!(ir.contains("async.for_of.update"));
    assert!(ir.contains("async.for_of.after"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_the_complete_native_promise_library_surface() {
    let source = r#"
        function capabilityPromise(): Promise<i32> {
            const capability = Promise.withResolvers<i32>();
            capability.resolve(42);
            return capability.promise;
        }

        async function main(): Promise<void> {
            await Promise.resolve(Promise.resolve(42));
            await Promise.resolve().then((): void => {});
            await Promise.all<i32>([Promise.resolve(20), Promise.resolve(22)]).then((values: i32[]): void => {
                console.log(values.length);
            });
            await Promise.race<i32>([Promise.resolve(42), Promise.resolve(7)]);
            await Promise.any<i32>([Promise.reject<i32>({ message: "skip", code: "ERR_SKIP" }), Promise.resolve(42)]);
            await Promise.allSettled<i32>([Promise.resolve(42), Promise.reject<i32>({ message: "expected", code: "ERR_EXPECTED" })]).then((results): void => {
                console.log(results.length);
            });
            await Promise.resolve(21).then((value: i32): i32 => value * 2);
            await Promise.resolve(42).then((value: i32): Promise<i32> => Promise.resolve(value));
            await Promise.reject<i32>({ message: "boom", code: "ERR_BOOM" }).catch((error: Error): i32 => 42);
            await Promise.resolve(42).finally((): void => {});
            await capabilityPromise();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-promise-library-{}", std::process::id()));
    compile(&program, "promise_library", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    for symbol in [
        "tyrus_promise_resolve",
        "tyrus_promise_reject",
        "tyrus_promise_all_typed",
        "tyrus_promise_race",
        "tyrus_promise_all_settled_typed",
        "tyrus_promise_any",
        "tyrus_promise_with_resolvers",
        "tyrus_promise_then",
        "tyrus_promise_catch",
        "tyrus_promise_finally",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` in generated IR");
    }
    assert!(ir.contains("__tyrus_drop_settled_array_"));
    assert!(ir.contains("promise.resolve.flatten"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn clones_and_releases_owned_string_async_parameters() {
    let source = r#"
        async function load(value: string): Promise<void> {
            console.log(value);
        }

        async function main(): Promise<void> {
            await load("owned");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-string-param-{}", std::process::id()));
    compile(
        &program,
        "async_string_param",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.param.string.clone"));
    assert!(
        ir.contains("async.drop.value") && ir.contains("@tyrus_string_release_buffer"),
        "an async string parameter must be released through its ownership bit"
    );
    assert!(
        ir.contains("@tyrus_string_release_buffer"),
        "a captured string must be released through its ownership bit"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_multiple_top_level_await_states_in_async_main() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            console.log("before");
            await load();
            console.log("between");
            await load();
            console.log("after");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-states-{}", std::process::id()));
    compile(&program, "async_states", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.state.0"));
    assert!(ir.contains("async.state.1"));
    assert!(ir.contains("async.state.2"));
    assert!(ir.contains("async.is_state.2"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_nonblocking_tasks_sleep_as_an_awaitable_promise() {
    let source = r#"
        async function main(): Promise<void> {
            await __tyrus_task_sleepAsync(1);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-tasks-sleep-{}", std::process::id()));
    compile(&program, "tasks_sleep", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("call ptr @tyrus_task_sleep_async(i64 1)"));
    assert!(ir.contains("tyrus_async_task_await"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_public_cooperative_task_cancellation() {
    let source = r#"
        async function main(): Promise<void> {
            const operation: Promise<void> = __tyrus_task_sleepAsync(1000);
            const cancelled: boolean = __tyrus_task_cancel(operation, "Cancelled by caller");
            console.log(cancelled);
            try {
                await operation;
            } catch (error: Error) {
                console.log(error.message);
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-tasks-cancel-{}", std::process::id()));
    compile(&program, "tasks_cancel", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("call i32 @tyrus_task_cancel"));
    assert!(ir.contains("async.error.message.clone"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn stores_copy_locals_in_the_async_frame_across_awaits() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let count: i32 = 0;
            const label: string = "completed";
            await load();
            count += 1;
            await load();
            console.log(count);
            console.log(label);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-locals-{}", std::process::id()));
    compile(&program, "async_locals", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.count"));
    assert!(ir.contains("async.frame.local.label"));
    assert!(ir.contains("async.state.2"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn stores_and_releases_owned_const_string_locals_across_awaits() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const message: string = "before".toUpperCase();
            await load();
            console.log(message);
            console.log("assert:", "BEFORE");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-owned-string-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_owned_string_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.message"));
    assert!(
        ir.contains("async.drop.message") && ir.contains("@tyrus_string_release_buffer"),
        "an async string local must be released through its ownership bit"
    );
    assert!(
        ir.contains("@tyrus_string_release_buffer"),
        "an async frame local's string must be released through its ownership bit"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn tracks_and_releases_mutable_string_locals_across_awaits_and_reassignments() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let message: string = "before".toUpperCase();
            await load();
            message = "static";
            message = "after".toUpperCase();
            await load();
            message += " concat";
            console.log(message);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-mutable-string-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_mutable_string_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.message.owned"));
    assert!(ir.contains("release.reassigned.async.string"));
    assert!(ir.contains("concat"));
    assert!(ir.contains("release.tracked.local.string"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn accepts_mutable_async_string_reassignment_from_owned_function_return() {
    let source = r#"
            function message(): string { return "static"; }
            async function load(): Promise<void> {}
            async function main(): Promise<void> {
                let value: string = "before";
                await load();
                value = message();
                console.log(value);
            }
        "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-owned-string-assignment-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_owned_string_assignment",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("owned.return"));
    assert!(ir.contains("release.reassigned.async.string"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
}

#[test]
fn accepts_const_string_local_from_owned_function_return() {
    let source = r#"
            function message(): string { return "static"; }
            async function load(): Promise<void> {}
            async function main(): Promise<void> {
                const value: string = message();
                await load();
                console.log(value);
            }
        "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-owned-string-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_owned_string_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("owned.return"));
    assert!(
        ir.contains("@tyrus_string_release_buffer"),
        "an async frame local's string must be released through its ownership bit"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
}

// `jwt.sign` is a native crypto namespace call, not a `Str`-receiver
// instance method, so it fell through `async_owned_string_expression`'s
// method check (which only recognizes calls like `"x".trim()`) and hit the
// "async frame storage ... is not implemented yet" codegen error for any
// const holding its result inside an `async function`, even unawaited,
// since it is declared after the function's last suspension point but a
// non-Copy type still runs the frame-storage classification.
#[test]
fn stores_and_releases_owned_string_local_from_native_crypto_call_in_async_fn() {
    let source = r#"
        import { jwt } from "tyrus:crypto";

        interface SessionClaims {
            sub: string;
        }

        async function load(): Promise<void> {}

        async function main(): Promise<void> {
            await load();
            try {
                const secret: string = "0123456789abcdef0123456789abcdef";
                const payload: SessionClaims = { sub: "user-42" };
                const token: string = jwt.sign(payload, secret, {});
                console.log(token);
            } catch (error: Error) {
                console.error(error.message);
            }
        }
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-jwt-async-frame-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-jwt-async-frame-{}", std::process::id()));
    compile(&program, "jwt_async_frame", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_crypto_jwt_sign"));
    assert!(ir.contains("async.frame.local.token"));
    assert!(
        ir.contains("@tyrus_string_release_buffer"),
        "an async frame local's string must be released through its ownership bit"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

// An aggregate is *cloned* into the async frame (`strdup` per string field),
// not moved like a plain string local, so the source must be released right
// after the clone. `jwt.verify` left no pending ownership registration to
// identity-match, inside an async function `record_owned_native_result` is a
// deliberate no-op, and no shape predicate recognized it, so both claim
// strings from `tyrus_json_document_get_string` leaked (confirmed under
// Valgrind: 22 bytes in 2 blocks, gone after the fix).
#[test]
fn releases_cloned_claims_source_from_native_crypto_call_in_async_fn() {
    let source = r#"
        import { jwt } from "tyrus:crypto";

        interface SessionClaims {
            role: string;
            sub: string;
        }

        async function load(): Promise<void> {}

        async function main(): Promise<void> {
            await load();
            try {
                const secret: string = "0123456789abcdef0123456789abcdef";
                const payload: SessionClaims = { role: "administrator", sub: "user-42" };
                const token: string = jwt.sign(payload, secret, {});
                const claims: SessionClaims = jwt.verify<SessionClaims>(token, secret, {});
                console.log(claims.sub);
            } catch (error: Error) {
                console.error(error.message);
            }
        }
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-jwt-claims-clone-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-jwt-claims-clone-{}", std::process::id()));
    compile(
        &program,
        "jwt_claims_clone",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_crypto_jwt_verify"));
    // The frame copy is a clone, so the aggregate the call returned is still
    // owned by this scope and gets its own release slot.
    assert!(ir.contains("async.payload.string.clone"));
    assert!(
        ir.contains("native.cleanup.owned"),
        "cloned claims source is never released; its string fields leak"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn stores_and_releases_const_array_literals_across_awaits() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const numbers: i32[] = [20, 22];
            const labels: string[] = ["twenty", "two"];
            await load();
            console.log(numbers[0] + numbers[1]);
            console.log(labels[0]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-array-locals-{}", std::process::id()));
    compile(
        &program,
        "async_array_locals",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.numbers"));
    assert!(ir.contains("async.frame.local.labels"));
    assert!(ir.contains("async.drop.numbers.data"));
    assert!(ir.contains("async.drop.labels.data"));
    assert!(ir.contains("release.local.array"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn deeply_releases_owned_string_array_locals_across_awaits() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const labels: string[] = "twenty,two".split(",");
            await load();
            console.log(labels[0]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-owned-string-array-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_owned_string_array_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.labels"));
    assert!(ir.contains("@tyrus_array_drop_string_contents"));
    assert!(ir.contains("async.drop.labels.slot"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn releases_fresh_copy_array_method_results_across_awaits() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const source: i32[] = [20, 22];
            const reversed: i32[] = source.toReversed();
            await load();
            console.log(reversed[0] + reversed[1]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-copy-array-method-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_copy_array_method_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.reversed"));
    assert!(ir.contains("async.drop.reversed.data"));
    assert!(ir.contains("release.local.array"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn replaces_and_releases_mutable_copy_array_locals_across_awaits() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let values: i32[] = [20, 22];
            await load();
            values = values.toReversed();
            await load();
            console.log(values[0]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-mutable-copy-array-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_mutable_copy_array_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.values"));
    assert!(ir.contains("release.reassigned.async.array"));
    assert!(ir.contains("async.local.values.old.data"));
    assert!(ir.contains("async.drop.values.data"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn tracks_shallow_and_deep_mutable_string_array_cleanup_across_awaits() {
    let source = r#"
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let labels: string[] = ["static", "array"];
            await load();
            labels[0] = "cloned";
            labels.push("pushed".toUpperCase());
            labels.unshift(labels[0]);
            labels.reverse();
            labels.fill("filled".toUpperCase(), 0, 1);
            labels.copyWithin(1, 0, 1);
            labels.sort();
            const removed: string[] = labels.splice(0, 1, "replacement".toUpperCase());
            await load();
            console.log(removed[0]);
            const removedLast: string? = labels.pop();
            const removedFirst: string? = labels.shift();
            await load();
            console.log(removedLast ?? "missing");
            console.log(removedFirst ?? "missing");
            labels = "owned,array".split(",");
            await load();
            labels[1] = labels[0];
            labels = ["final", "static"];
            await load();
            console.log(labels[0]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-mutable-string-array-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_mutable_string_array_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.labels.array.ownership"));
    assert!(ir.contains("normalize.async.string.array.for.mutation"));
    assert!(ir.contains("async.string.array.mutation.clone.status"));
    assert!(ir.contains("async.string.array.element.clone"));
    assert!(ir.contains("async.string.array.element.previous"));
    assert!(ir.contains("@tyrus_array_push_owned_string"));
    assert!(ir.contains("@tyrus_array_unshift_owned_string"));
    assert!(ir.contains("@tyrus_array_pop"));
    assert!(ir.contains("@tyrus_array_shift"));
    assert!(ir.contains("@tyrus_array_reverse"));
    assert!(ir.contains("@tyrus_array_fill_owned_string"));
    assert!(ir.contains("@tyrus_array_copy_within_owned_strings"));
    assert!(ir.contains("stable_sort.take.right"));
    assert!(ir.contains("@tyrus_array_splice_owned_strings"));
    assert!(ir.contains("release.reassigned.async.string.array.deep"));
    assert!(ir.contains("release.reassigned.async.string.array.shallow"));
    assert!(ir.contains("release.tracked.local.string.array.deep"));
    assert!(ir.contains("release.tracked.local.string.array.shallow"));
    assert!(ir.contains("@tyrus_array_drop_string_contents"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn stores_static_object_locals_and_releases_nested_array_buffers_across_awaits() {
    let source = r#"
        interface Snapshot {
            count: i32;
            label: string;
            tags: string[];
        }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            const snapshot: Snapshot = {
                count: 42,
                label: "ready",
                tags: ["async", "frame"],
            };
            await load();
            console.log(snapshot.count);
            console.log(snapshot.label);
            console.log(snapshot.tags[0]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-static-object-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_static_object_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.snapshot"));
    assert!(ir.contains("async.drop.snapshot.tags.slot"));
    assert!(ir.contains("async.drop.snapshot.tags.data"));
    assert!(ir.contains("release.static.object.string.array"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn stores_and_mutates_copy_object_locals_across_awaits() {
    let source = r#"
        interface Cursor {
            row: i32;
            column: i32;
            visible: boolean;
        }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let cursor: Cursor = { row: 1, column: 2, visible: true };
            await load();
            cursor.row = 3;
            cursor = { row: 4, column: 5, visible: false };
            await load();
            console.log(cursor.row);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-mutable-copy-object-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_mutable_copy_object_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.cursor"));
    assert!(ir.contains("%row = getelementptr"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn deeply_replaces_owned_object_locals_across_awaits() {
    let source = r#"
        interface Snapshot {
            count: i32;
            label: string;
            tags: string[];
            note?: string;
        }
        async function load(): Promise<void> {}
        async function main(): Promise<void> {
            let snapshot: Snapshot = { count: 1, label: "first", tags: ["static"] };
            await load();
            snapshot.count = 2;
            snapshot = {
                count: 3,
                label: "second".toUpperCase(),
                tags: "owned,array".split(","),
                note: "present".toUpperCase(),
            };
            await load();
            console.log(snapshot.label);
            console.log(snapshot.tags[0]);
            console.log(snapshot.note ?? "missing");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-mutable-owned-object-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_mutable_owned_object_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.snapshot"));
    assert!(ir.contains("async.drop.snapshot.slot"));
    assert!(ir.contains("async.payload.label.slot"));
    assert!(ir.contains("@tyrus_array_clone_strings"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn emits_async_main_for_the_tokio_runtime() {
    let source = r#"
        async function main(): Promise<void> {
            console.log("async main");
            console.log("assert:", "async main");
            return;
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-main-{}", std::process::id()));
    compile(&program, "async_main", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    for symbol in [
        "__tyrus_async_poll_main",
        "tyrus_promise_pending",
        "tyrus_async_task_new",
        "tyrus_async_task_schedule",
        "tyrus_async_block_on",
        "tyrus_promise_fulfill",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` in async main IR");
    }
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn accepts_native_promise_bindings_during_codegen() {
    let source = "const pending: Promise<i32> = Promise.resolve(1);";
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-promise-binding-{}", std::process::id()));
    compile(&program, "promise_binding", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_promise_resolve"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn rejects_await_expression_before_llvm_codegen() {
    let error = compile_error(
        r#"
            const main = (): void => {
                const value = await ready;
            };
        "#,
    );
    assert!(error.contains("await codegen is not implemented yet"));
}

#[test]
fn emits_context_typed_numeric_literals() {
    let source = r#"
        const calculate = (big: i64, small: f32): void => {
            const next: i64 = big + 2;
            const ratio: f32 = small + 2.5;
            console.log(next);
            console.log(ratio);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-typed-numeric-{}", std::process::id()));
    compile(&program, "typed_numeric", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("add i64"));
    assert!(ir.contains("fadd float"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_reassoc_only_for_explicit_algebraic_float_methods() {
    let ir = compile_to_ir(
        r#"
            const calculate = (a: f64, b: f64, c: f32, d: f32): void => {
                const sum: f64 = a.algebraicAdd(b);
                const difference: f64 = a.algebraicSub(b);
                const product: f32 = c.algebraicMul(d);
                const quotient: f64 = a.algebraicDiv(b);
                const remainder: f64 = a.algebraicRem(b);
                const nan: f64 = (0.0 / 0.0).algebraicAdd(a);
                const infinity: f64 = (1.0 / 0.0).algebraicSub(b);
                const signedZero: f64 = (-0.0).algebraicRem(1.0);
                const strict: f64 = a + b;
                console.log(sum, difference, product, quotient, remainder, nan, infinity, signedZero, strict);
            };
        "#,
        "algebraic_float_methods",
    );
    assert!(ir.contains("fadd reassoc double"), "{ir}");
    assert!(ir.contains("fsub reassoc double"), "{ir}");
    assert!(ir.contains("fmul reassoc float"), "{ir}");
    assert!(ir.contains("fdiv reassoc double"), "{ir}");
    assert!(ir.contains("frem reassoc double"), "{ir}");
    assert!(ir.contains("fadd double"), "{ir}");
    assert!(!ir.contains("fast fadd"), "{ir}");
}

#[test]
fn omits_absent_optional_fields_when_printing_a_struct() {
    let source = r#"
        interface Account {
            id: i32;
            nickname?: string;
        }
        const account: Account = { id: 1 };
        console.log(account);
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-opt-print-{}", std::process::id()));
    compile(&program, "opt_print", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // The optional field is guarded by a null check and a runtime "printed" flag
    // decides the separator, so absent optionals are skipped.
    assert!(ir.contains("obj.field.print"));
    assert!(ir.contains("obj.printed"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn console_log_prints_multiple_arguments_on_one_line() {
    let source = r#"
        interface User {
            id: i32;
            name: string;
            active: boolean;
        }

        const main = (): void => {
            const user = { id: 1, name: "Ada", active: true };
            console.log("user", user);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-console-log-{}", std::process::id()));
    compile(&program, "console_log", output.to_str().unwrap(), false).unwrap();

    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("print.arg.space"),
        "expected a separator between console.log arguments"
    );
    assert!(
        ir.contains("obj.open"),
        "expected anonymous object printing"
    );
    assert!(ir.contains("id: "), "expected first object field label");
    assert!(ir.contains("name: "), "expected string object field label");
    assert!(ir.contains("active: "), "expected bool object field label");
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn console_error_and_warn_write_to_stderr() {
    let source = r#"
        interface Item { group: i32; value: i32; }
        const main = (): void => {
            console.log("out");
            console.error("err", 1);
            console.warn("warn", true);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-console-stderr-{}", std::process::id()));
    compile(&program, "console_stderr", output.to_str().unwrap(), false).unwrap();

    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("declare i32 @printf(ptr, ...)"));
    assert!(ir.contains("declare i32 @dprintf(i32, ptr, ...)"));
    assert!(
        ir.contains("call i32 (i32, ptr, ...) @dprintf(i32 2"),
        "expected console.error/console.warn output to target stderr"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn console_warn_and_error_wrap_the_whole_line_in_one_color_check_each() {
    let source = r#"
        const main = (): void => {
            console.warn("code", 42, "failed");
            console.error("boom");
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-console-color-{}", std::process::id()));
    compile(&program, "console_color", output.to_str().unwrap(), false).unwrap();

    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert_eq!(
        ir.matches("tyrus_console_stderr_color_enabled").count(),
        // One `declare` plus one `call` per colorized line (warn + error).
        3,
        "expected exactly one color-enabled check per console.warn/console.error call"
    );
    assert_eq!(
        ir.matches("tyrus_stderr_lock_begin").count(),
        // One `declare` plus one `call` per colorized line (warn + error).
        3,
        "expected exactly one stderr lock acquired per console.warn/console.error call, not per argument"
    );
    assert_eq!(
        ir.matches("tyrus_stderr_lock_end").count(),
        3,
        "expected exactly one stderr lock released per console.warn/console.error call, not per argument"
    );
    // 33m = yellow (warn), 31m = red (error).
    assert!(
        ir.contains("\\1B[33m"),
        "expected console.warn to use yellow"
    );
    assert!(ir.contains("\\1B[31m"), "expected console.error to use red");
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn console_log_print_and_print_raw_never_check_color() {
    let source = r#"
        const main = (): void => {
            console.log("out");
            print("also out");
            printRaw("raw\n");
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-console-no-color-{}", std::process::id()));
    compile(
        &program,
        "console_no_color",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();

    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        !ir.contains("tyrus_console_stderr_color_enabled"),
        "console.log/print/printRaw must never check or apply color"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn print_error_and_print_warn_write_to_stderr_like_console_error_and_warn() {
    // `printError`/`printWarn` are ambient aliases for `console.error`/
    // `console.warn`: same stderr destination, same whole-line ANSI color
    // (yellow for warn, red for error), same single-lock-per-line wake.
    let source = r#"
        const main = (): void => {
            printError("boom", 1);
            printWarn("careful", true);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-print-error-warn-{}", std::process::id()));
    compile(
        &program,
        "print_error_warn",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();

    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("declare i32 @dprintf(i32, ptr, ...)"),
        "printError/printWarn must target stderr through dprintf like console.error/warn"
    );
    assert!(
        ir.contains("call i32 (i32, ptr, ...) @dprintf(i32 2"),
        "printError/printWarn must call dprintf on fd 2 (stderr)"
    );
    assert_eq!(
        ir.matches("tyrus_console_stderr_color_enabled").count(),
        // One `declare` plus one `call` per colored line (printError + printWarn).
        3,
        "expected exactly one color-enabled check per printError/printWarn call"
    );
    assert_eq!(
        ir.matches("tyrus_stderr_lock_begin").count(),
        3,
        "expected exactly one stderr lock acquired per printError/printWarn call, not per argument"
    );
    assert_eq!(
        ir.matches("tyrus_stderr_lock_end").count(),
        3,
        "expected exactly one stderr lock released per printError/printWarn call, not per argument"
    );
    // 31m = red (printError), 33m = yellow (printWarn).
    assert!(
        ir.contains("\\1B[31m"),
        "expected printError to use red like console.error"
    );
    assert!(
        ir.contains("\\1B[33m"),
        "expected printWarn to use yellow like console.warn"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn print_and_console_log_emit_the_same_shape_of_ir() {
    // `print` is an ambient global alias sharing `console.log`'s emission
    // path (`Codegen::emit_print_line`), so both should reach stdout through
    // the same number of `printf` calls and the same argument separator.
    for (callee, source) in [
        (
            "print",
            r#"const main = (): void => { print("a", 1, true); };"#,
        ),
        (
            "console.log",
            r#"const main = (): void => { console.log("a", 1, true); };"#,
        ),
    ] {
        let tokens = tyrus_core::lexer::lex(source).unwrap();
        let program = Parser::new(tokens).parse_program().unwrap();
        let output = std::env::temp_dir().join(format!(
            "tyrus-print-alias-{}-{}",
            callee.replace('.', "_"),
            std::process::id()
        ));
        compile(&program, "print_alias", output.to_str().unwrap(), false)
            .unwrap_or_else(|error| panic!("`{callee}` case must compile: {error}"));
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        assert!(
            ir.contains("print.arg.space"),
            "`{callee}` expected a separator between arguments"
        );
        assert!(
            ir.contains("print.newline"),
            "`{callee}` expected a trailing newline"
        );
        std::fs::remove_file(ir_path).unwrap();
    }
}

#[test]
fn print_raw_omits_the_trailing_newline() {
    let source = r#"const main = (): void => { printRaw("no newline"); };"#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-print-raw-{}", std::process::id()));
    compile(&program, "print_raw", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("no newline"));
    assert!(
        !ir.contains("print.newline"),
        "printRaw must not emit a trailing newline literal"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn only_print_raw_and_print_cr_flush_stdout() {
    let source = r#"
        const main = (): void => {
            print("a");
            printRaw("b");
            printCR("c");
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-print-flush-{}", std::process::id()));
    compile(&program, "print_flush", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert_eq!(
        ir.matches("call i32 @fflush(ptr null)").count(),
        // One for printRaw, one for printCR; print never flushes.
        2,
        "expected exactly one fflush for printRaw and one for printCR, none for print"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn print_cr_clears_the_line_only_when_stdout_is_a_terminal() {
    let source = r#"const main = (): void => { printCR("=====>"); printCR("=>"); };"#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-print-cr-{}", std::process::id()));
    compile(&program, "print_cr", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert_eq!(
        ir.matches("tyrus_stdout_is_terminal").count(),
        // One `declare` plus one `call` per `printCR` call.
        3,
        "expected exactly one is-terminal check per printCR call"
    );
    assert!(
        ir.contains(r#"c"\0D\1B[K\00""#),
        "expected the clear-line sequence to be `\\r\\x1B[K` as a single static string"
    );
    assert!(
        !ir.contains("print.newline"),
        "printCR must not append `\\n`"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn consecutive_string_literals_fold_into_a_single_printf_call() {
    // `print("a", "b", "c")` must compile to one static string and one
    // `printf` call for the literal run, not one call per literal plus one
    // per separating space (five calls, the naive count).
    let source = r#"const main = (): void => { print("a", "b", "c"); };"#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-print-fold-{}", std::process::id()));
    compile(&program, "print_fold", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains(r#"c"a b c\00""#),
        "expected the three literals and their separators folded into one \"a b c\" constant, got:\n{ir}"
    );
    assert_eq!(
        ir.matches("@print.str").count(),
        // One global-constant definition for the folded run, plus one
        // reference to it in the single `printf` call.
        2,
        "expected exactly one printf call for the whole folded literal run"
    );
    assert_eq!(
        ir.matches("print.arg.space").count(),
        0,
        "an all-literal argument list must never emit separate space literals"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn a_non_literal_argument_still_flushes_the_literal_run_around_it() {
    // `print("a", x, "b")`: the literal run before `x` and the one after it
    // are each folded on their own, but a runtime value in between still
    // breaks the run into two separate flushes plus its own separator.
    let source = r#"
        const main = (): void => {
            const x: i32 = 1;
            print("a", x, "b");
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-print-fold-split-{}", std::process::id()));
    compile(
        &program,
        "print_fold_split",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains(r#"c"a\00""#),
        "expected the leading \"a\" run on its own"
    );
    assert!(
        ir.contains(r#"c" b\00""#),
        "expected the trailing run to fold its leading separator space into \" b\""
    );
    assert!(
        ir.contains("print.arg.space"),
        "expected the separator before the non-literal argument `x` to stay its own call"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn print_writes_to_stdout_and_print_raw_shares_the_same_printf_declaration() {
    let source = r#"
        const main = (): void => {
            print("out");
            printRaw("also-out");
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-print-stdout-{}", std::process::id()));
    compile(&program, "print_stdout", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("declare i32 @printf(ptr, ...)"));
    assert!(
        !ir.contains("@dprintf"),
        "print/printRaw must never route through stderr's dprintf"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn print_and_console_log_each_take_the_stdout_lock_exactly_once() {
    let source = r#"
        const main = (): void => {
            print("a", 1, "b");
            console.log("c", 2, "d");
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-print-lock-{}", std::process::id()));
    compile(&program, "print_lock", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert_eq!(
        ir.matches("tyrus_stdout_lock_begin").count(),
        // One `declare` plus one `call` per line (print + console.log).
        3,
        "expected exactly one stdout lock acquired per call, not per argument"
    );
    assert_eq!(
        ir.matches("tyrus_stdout_lock_end").count(),
        3,
        "expected exactly one stdout lock released per call, not per argument"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn a_union_typed_argument_falls_back_to_the_unlocked_print_path() {
    // The union runtime dispatch was never adapted to run under the
    // single-line lock (see `Codegen::print_line_has_union_arg`), so a line
    // containing one must skip locking entirely, not just for that argument.
    let source = r#"
        function show(value: string | i32): void {
            print("value:", value);
        }
        const main = (): void => { show(42); };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-print-union-nolock-{}", std::process::id()));
    compile(
        &program,
        "print_union_nolock",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        !ir.contains("tyrus_stdout_lock_begin"),
        "a union-typed argument must keep the unlocked fallback path"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn a_throwing_argument_is_evaluated_before_the_stdout_lock_is_taken() {
    // The whole point of the two-pass design: if evaluating an argument
    // triggers a `throw` (which unwinds via `longjmp`, jumping clean out of
    // this function), that must happen strictly *before* the lock is
    // acquired -- otherwise the matching `tyrus_stdout_lock_end` would never
    // run and every other thread's next print would deadlock forever.
    let source = r#"
        function risky(): i32 throws string {
            throw "boom";
        }
        const main = (): void => {
            try {
                print("a", risky(), "b");
            } catch (e: string) {
                console.log("caught:", e);
            }
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-print-throw-order-{}", std::process::id()));
    compile(
        &program,
        "print_throw_order",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    let risky_call = ir
        .find("call i32 @risky()")
        .expect("expected a call to `risky`");
    let lock_begin = ir
        .find("call void @tyrus_stdout_lock_begin()")
        .expect("expected a stdout lock acquisition");
    assert!(
        risky_call < lock_begin,
        "`risky()` must be called before the stdout lock is taken, so a throw \
         mid-argument never leaves the lock held"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn a_user_defined_print_never_reaches_codegen() {
    // `print` is a reserved ambient builtin (E0003), so redeclaring it is
    // rejected at parse time -- codegen never even sees the program.
    let source = r#"
        function print(label: string): void {
            console.log("shadowed:", label);
        }
        const main = (): void => { print("hello"); };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let error = Parser::new(tokens)
        .parse_program()
        .expect_err("redeclaring `print` must be rejected before codegen runs");
    assert_eq!(error.code, Some("E0003"));
}

#[test]
fn emits_full_numeric_type_set_constants_and_conversions() {
    let source = r#"
        const main = (): void => {
            const signed: i128 = i128.MAX;
            // `isize`/`usize` are as wide as a pointer on the target, so they
            // expose no `MIN`/`MAX`; only their values take part here.
            const pointerSigned: isize = -1;
            const signedMinLiteral: i128 = -170_141_183_460_469_231_731_687_303_715_884_105_728;
            const inferredHuge = 3_000_000_000_000_000_000_000;
            const explicitHuge: i128 = inferredHuge;
            const unsigned: u128 = u128.MAX;
            const pointerUnsigned: usize = 4_294_967_296;
            const unsignedFromLiteral: u128 = 170_141_183_460_469_231_731_687_303_715_884_105_728;
            const smallUnsigned: u32 = 42;
            const unsignedSum: u64 = (smallUnsigned as u64) + 1;
            const wideFloat: f128 = unsignedSum as f128;
            const narrowed: u32 = wideFloat as u32;
            const signedNarrow: i64 = signed as i64;
            let values: i32[] = [1, 2];
            const count: usize = values.length;
            const pushed: usize = values.push(3);
            const first: i32 = values[0 as usize];
            console.log(signed);
            console.log(pointerSigned);
            console.log(signedMinLiteral);
            console.log(explicitHuge);
            console.log(unsigned);
            console.log(pointerUnsigned);
            console.log(unsignedFromLiteral);
            console.log(wideFloat);
            console.log(narrowed);
            console.log(signedNarrow);
            console.log(count);
            console.log(pushed);
            console.log(first);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-full-numeric-{}", std::process::id()));
    compile(&program, "full_numeric", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("i128"));
    assert!(ir.contains("3000000000000000000000"));
    assert!(ir.contains("uitofp"));
    assert!(ir.contains("fptoui"));
    assert!(ir.contains("add i64"));
    assert!(ir.contains("__tyrus_print_i128"));
    assert!(ir.contains("__tyrus_print_u128"));
    assert!(ir.contains("__tyrus_print_f128"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_narrow_integer_types_at_their_own_width() {
    let source = r#"
        const main = (): void => {
            const tiny: i8 = -128;
            const small: i16 = -30_000;
            const byte: u8 = 255;
            const word: u16 = 65_535;
            console.log(tiny);
            console.log(small);
            console.log(byte);
            console.log(word);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-narrow-int-{}", std::process::id()));
    compile(&program, "narrow_int", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("alloca i8"), "expected an 8-bit slot");
    assert!(ir.contains("alloca i16"), "expected a 16-bit slot");
    // printf takes varargs, so anything narrower than `int` reaches it widened:
    // signed values with their sign, unsigned values with zeroes.
    assert!(ir.contains("sext i8"), "expected i8 printed with its sign");
    assert!(
        ir.contains("sext i16"),
        "expected i16 printed with its sign"
    );
    assert!(ir.contains("zext i8"), "expected u8 printed without a sign");
    assert!(
        ir.contains("zext i16"),
        "expected u16 printed without a sign"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_narrow_and_unsigned_maximums_without_a_bogus_range_check() {
    // An unsigned maximum has its top bit set, so a coercion that forgot the
    // source type read it as `-1` and aborted at runtime. The constants must
    // survive the declaration untouched.
    let source = r#"
        const main = (): void => {
            const byte: u8 = u8.MAX;
            const word: u16 = u16.MAX;
            const wide: u32 = u32.MAX;
            const low: i8 = i8.MIN;
            const high: i16 = i16.MAX;
            console.log(byte);
            console.log(word);
            console.log(wide);
            console.log(low);
            console.log(high);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-narrow-max-{}", std::process::id()));
    compile(&program, "narrow_max", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        !ir.contains("cast.range.error"),
        "a constant assigned to its own type must not be range-checked"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_narrow_integer_conversions_parsing_and_arrays() {
    let source = r#"
        const main = (): void => {
            const wide: i32 = 200;
            const byte: u8 = wide as u8;
            const maybe: u8? = 300 as u8?;
            const parsed: u8? = parseInt("42");
            const text: string = byte.toString();
            const bytes: u8[] = [1, 2, 255];
            console.log(byte, maybe, parsed, text, bytes);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-narrow-conv-{}", std::process::id()));
    compile(&program, "narrow_conv", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // A checked conversion into a narrower type, and the fallible one that
    // yields absence instead of aborting.
    assert!(ir.contains("cast.range.error"));
    assert!(ir.contains("tyrus_parse_u8"));
    // A `u8[]` stores one byte per element, not four.
    assert!(ir.contains("i8"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_enum_members_as_native_constants() {
    let source = r#"
        enum Status { Success, Error, Pending }
        enum HttpStatus { Ok = 200, NotFound = 404 }
        enum Role { Admin = "admin", User = "user" }
        enum Flag { Enabled = true, Disabled = false }
        const main = (): void => {
            const s: Status = Status.Pending;
            const code: HttpStatus = HttpStatus.NotFound;
            const role: Role = Role.Admin;
            const flag: Flag = Flag.Enabled;
            console.log(s as i32);
            console.log(code as i32);
            console.log(role as string);
            console.log(flag as boolean);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-enum-{}", std::process::id()));
    compile(&program, "enum_lowering", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // No runtime object: nominal discriminant 2 (Pending) and int value 404.
    assert!(ir.contains("i32 2"));
    assert!(ir.contains("404"));
    // String enum member lowers to a global string constant.
    assert!(ir.contains("admin"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_tuple_print_and_index_assignment() {
    let source = r#"
        const main = (): void => {
            let pair: [i32, string] = [1, "one"];
            console.log(pair);
            pair[0] = 5;
            console.log(pair[0]);
            const nested: [[i32, i32], boolean] = [[3, 4], true];
            console.log(nested);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-tuple-ops-{}", std::process::id()));
    compile(&program, "tuple_ops", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // Tuple is a native anonymous struct; index assignment stores into a field.
    assert!(ir.contains("tuple_index_target"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn expands_array_spread_with_runtime_length_and_memcpy() {
    // `[...a, 4, 5]` must expand `a` element-by-element, not store the whole
    // array struct into one slot. The buffer is copied with `llvm.memcpy` and
    // the length is computed at run time (fixed elements + spread lengths).
    let source = r#"
        const main = (): void => {
            const a: i32[] = [1, 2, 3];
            const b: i32[] = [...a, 4, 5];
            console.log(b.length);
            console.log(b[0]);
            console.log(b[3]);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-array-spread-{}", std::process::id()));
    compile(&program, "array_spread", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("llvm.memcpy"), "spread should emit a memcpy");
    assert!(
        ir.contains("array_length"),
        "spread length is computed at run time"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_runtime_calls_for_dynamic_map() {
    let source = r#"
        const main = (): void => {
            let scores: Record<string, i32> = { alice: 10 };
            scores["bob"] = 20;
            console.log(scores.size);
            const alice: i32? = scores["alice"];
            console.log(scores.has("bob"));
            console.log(scores.delete("bob"));
            const names: string[] = scores.keys();
            console.log(names.length);
            if (alice) {
                console.log(alice);
            }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-map-ops-{}", std::process::id()));
    compile(&program, "map_ops", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    for symbol in [
        "tyrus_map_new",
        "tyrus_map_insert",
        "tyrus_map_get",
        "tyrus_map_size",
        "tyrus_map_has",
        "tyrus_map_delete",
        "tyrus_map_keys",
    ] {
        assert!(ir.contains(symbol), "expected `{symbol}` in IR");
    }
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_lazy_map_get_or_insert_control_flow() {
    let source = r#"
        const fallback = (): i32 => {
            console.log("fallback");
            return 42;
        };
        const main = (): void => {
            let values: Map<string, i32> = Map<string, i32>();
            const first = values.getOrInsert("answer", fallback());
            const second = values.getOrInsert("answer", fallback());
            console.log(first, second);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output =
        std::env::temp_dir().join(format!("tyrus-map-get-or-insert-{}", std::process::id()));
    compile(
        &program,
        "map_get_or_insert",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("tyrus_map_has"));
    assert!(ir.contains("map.get_or_insert.hit"));
    assert!(ir.contains("map.get_or_insert.miss"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_conditional_throw_for_assertions() {
    // `assert`/`assertEqual` compile to a conditional `throw`, reusing the
    // try/catch machinery so a failure is catchable by the test harness.
    let source = r#"
        const main = (): void => {
            assert(1 + 1 === 2);
            assert(2 > 1, "two beats one");
            assertEqual(2 + 3, 5);
            assertEqual("a", "a");
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-assert-{}", std::process::id()));
    compile(&program, "assert_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("assert.fail"),
        "assert must branch to a fail block"
    );
    assert!(
        ir.contains("@longjmp"),
        "a failing assert throws via longjmp"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn escaping_closure_clones_owned_captures_and_generates_a_destructor() {
    // A closure capturing an owned value used to store the captured pointer in
    // its environment, so a closure outliving the capture read freed memory.
    // The environment must instead clone the capture (`strdup` for a string)
    // and expose a destructor that releases the clone, mirroring the async
    // closure path. Both halves are asserted here because dropping either one
    // reintroduces a use-after-free or a leak.
    let source = r#"
        const makeCounter = (label: string): () => usize => {
            const held: string = label.toUpperCase();
            return (): usize => {
                return held.length;
            };
        };
        const main = (): void => {
            const counter = makeCounter("ab");
            console.log(counter());
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-closure-drop-{}", std::process::id()));
    compile(&program, "closure_drop", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("@tyrus_string_share"),
        "an owned capture must be cloned into the environment, not aliased"
    );
    assert!(
        ir.contains("_environment_drop"),
        "an escaping environment must have a generated destructor"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn reference_counts_a_returned_closure_bound_to_a_name() {
    // Every closure-typed binding owns a reference it releases at scope exit,
    // so both programs release. What separates them is the alias: `const g = f`
    // copies a closure that already exists, so it retains, adding an owner,
    // while a binding straight from a call receives a reference the callee
    // already accounted for and does not.
    let owned = r#"
        const makeCounter = (label: string): () => usize => {
            const held: string = label.toUpperCase();
            return (): usize => { return held.length; };
        };
        const main = (): void => {
            const f = makeCounter("ab");
            console.log(f());
        };
    "#;
    let aliased = r#"
        const makeCounter = (label: string): () => usize => {
            const held: string = label.toUpperCase();
            return (): usize => { return held.length; };
        };
        const main = (): void => {
            const f = makeCounter("ab");
            const g = f;
            console.log(g());
        };
    "#;
    let emit = |source: &str, name: &str| {
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let output = std::env::temp_dir().join(format!("tyrus-{name}-{}", std::process::id()));
        compile(&program, name, output.to_str().unwrap(), false).unwrap();
        let ir_path = output.with_extension("ll");
        let ir = std::fs::read_to_string(&ir_path).unwrap();
        std::fs::remove_file(ir_path).unwrap();
        ir
    };
    let owned_ir = emit(owned, "closure_owned");
    assert!(
        owned_ir.contains("tyrus_closure_release"),
        "an owned closure binding must release its reference at scope exit"
    );
    assert!(
        !owned_ir.contains("tyrus_closure_retain"),
        "a binding straight from a call must not add a reference"
    );
    assert!(
        emit(aliased, "closure_aliased").contains("tyrus_closure_retain"),
        "aliasing a closure must add a reference for the new owner"
    );
}

#[test]
fn emits_conversions_array_methods_and_process_exit() {
    let source = r#"
        const main = (): void => {
            const n: i32 = 42;
            console.log(n.toString());
            console.log(String(true));
            const i: i64? = parseInt("42");
            const f: f64? = parseFloat("3.5");
            const num: f64? = Number("2.5");
            console.log(i ?? -1);
            console.log(f ?? 0.0);
            console.log(num ?? 0.0);
            const a: i32[] = Array.of(1, 2, 3);
            console.log(a.at(-1) ?? 0);
            const ks: usize[] = a.keys();
            console.log(ks.length);
            const es: [usize, i32][] = a.entries();
            console.log(es.length);
            process.exit(0);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-tier1-{}", std::process::id()));
    compile(&program, "tier1", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    for symbol in [
        "tyrus_format_i128",
        "tyrus_parse_i64",
        "tyrus_parse_f64_leading",
        "tyrus_parse_f64_whole",
        "tyrus_array_at",
        "tyrus_array_keys",
        "@exit",
    ] {
        assert!(ir.contains(symbol), "expected `{symbol}` in IR");
    }
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_runtime_calls_for_set_and_map_collections() {
    let source = r#"
        const main = (): void => {
            let s: Set<i32> = Set<i32>();
            s.add(1);
            console.log(s.has(1));
            console.log(s.size);
            for (const v of s) {
                console.log(v);
            }
            let m: Map<i32, string> = Map<i32, string>();
            m.set(7, "seven");
            console.log(m.get(7) ?? "none");
            const entries: [i32, string][] = m.entries();
            console.log(entries.length);
            for (const e of m) {
                console.log(e[0]);
            }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-collections-{}", std::process::id()));
    compile(&program, "collections", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    for symbol in [
        "tyrus_set_new",
        "tyrus_set_add",
        "tyrus_set_has",
        "tyrus_set_values",
        "tyrus_map_new",
        "tyrus_map_insert",
        "tyrus_map_get",
        "tyrus_map_keys",
        "tyrus_map_values",
    ] {
        assert!(ir.contains(symbol), "expected `{symbol}` in IR");
    }
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_const_assertions_as_zero_cost_values() {
    let source = r#"
        const main = (): void => {
            const status: "ready" = "ready" as const;
            const values: readonly i32[] = [1, 2, 3] as const;
            console.log(status);
            console.log(values[0]);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-const-assert-{}", std::process::id()));
    compile(&program, "const_assert", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("ready"));
    assert!(!ir.contains("__tyrus_print_const"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_tagged_union_discriminant_narrowing() {
    let source = r#"
        type Shape =
            | { kind: "circle"; radius: f64 }
            | { kind: "square"; size: f64 }
            | { kind: "rect"; width: f64; height: f64 };

        const printShape = (shape: Shape): void => {
            if (shape.kind === "circle") {
                console.log(shape.radius);
            } else if (shape.kind === "square") {
                console.log(shape.size);
            } else {
                console.log(shape.width);
                console.log(shape.height);
            }
        };

        const main = (): void => {
            const shape: Shape = { kind: "rect", width: 10.0, height: 5.0 };
            printShape(shape);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!(
        "tyrus-tagged-union-narrowing-{}",
        std::process::id()
    ));
    compile(
        &program,
        "tagged_union_narrowing",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("union.tag.matches"));
    assert!(ir.contains("union.payload"));
    assert!(ir.contains("{ i8, [4 x i64] }"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_equality_for_a_non_union_object_field_without_narrowing() {
    let source = r#"
        interface RequestMetadata {
            cookies: string;
        }

        const main = (): void => {
            const request: RequestMetadata = { cookies: "{}" };
            if (request.cookies === "{}") {
                console.log("no cookies");
            }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!(
        "tyrus-non-union-field-equality-{}",
        std::process::id()
    ));
    compile(
        &program,
        "non_union_field_equality",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("no cookies"));
    assert!(!ir.contains("union.tag.matches"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_object_literal_return_as_tagged_union() {
    let source = r#"
        type Result =
            | { tag: "success"; data: string }
            | { tag: "error"; code: i32; message: string };

        const createExample = (): Result => {
            return { tag: "error", code: 404, message: "Not Found" };
        };

        const main = (): void => {
            const result: Result = createExample();
            console.log(result);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-union-object-return-{}", std::process::id()));
    compile(
        &program,
        "union_object_return",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("union.value"));
    assert!(ir.contains("union.payload"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_result_return_propagation_and_match() {
    let source = r#"
        function load(): Result<i32, string> { return Ok(7); }
        function useResult(): Result<i32, string> {
            const value = load()?;
            return Ok(value);
        }
        function inspect(result: Result<i32, string>): Result<i32, string> {
            if (result) {
                return Ok(result);
            } else {
                return Err(result);
            }
        }
        const main = (): void => {
            const result = useResult();
            match (result) {
                Ok(value) => { console.log(value); }
                Err(error) => { console.log(error); }
            }
        };
    "#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-result-codegen-{}", std::process::id()));
    compile(&program, "result_codegen", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("result.success"));
    assert!(ir.contains("result.tag"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_non_copy_result_payload_storage() {
    let source = r#"
        function load(): Result<string, string> { return Ok("ready"); }
        const main = (): void => {
            const result = load();
            match (result) {
                Ok(value) => { console.log(value); }
                Err(error) => { console.log(error); }
            }
        };
    "#;
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-result-non-copy-codegen-{}",
        std::process::id()
    ));
    compile(
        &program,
        "result_non_copy_codegen",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("result.tag"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn result_with_owned_payload_uses_union_clone_and_drop_glue() {
    let ir = compile_to_ir(
        r#"
            function load(): Result<i32, string> {
                return Err("failed".toUpperCase());
            }

            function main(): void {
                match (load()) {
                    Ok(value) => { console.log(value); }
                    Err(error) => { console.log(error); }
                }
            }
        "#,
        "result_owned_payload_glue",
    );
    assert!(
        ir.contains("async.union.clone.variant"),
        "Result cloning must walk its active tagged-union payload:\n{ir}"
    );
    assert!(
        ir.contains("@tyrus_string_share"),
        "Result cloning must retain an owned string payload:\n{ir}"
    );
    assert!(
        ir.contains("drop.union.variant"),
        "Result cleanup must drop its active tagged-union payload:\n{ir}"
    );
}

#[test]
fn emits_transparent_primitive_borrows() {
    let source = r#"
        const increment = (value: &i32): i32 => value + 1;
        const main = (): void => {
            const value: i32 = 41;
            console.log(increment(&value));
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-borrow-{}", std::process::id()));
    compile(&program, "borrow", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("define i32 @increment(i32"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_runtime_string_concatenation() {
    let source = r#"
        export const greetingWithConcatenation = (name: string): void => {
            console.log("Hello, " + name);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-concat-test-{}", std::process::id()));
    compile(&program, "concat_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // Concatenation is two `memcpy`s into one buffer whose size is the sum of
    // two lengths the values already carry. What this replaced called `strlen`
    // on both operands to learn those sizes, then walked both buffers again
    // through `strcpy` and `strcat`, four traversals to copy two strings.
    assert!(
        ir.contains("@llvm.memcpy"),
        "expected the concatenation to copy by length:\n{ir}"
    );
    for absent in ["@strlen", "@strcpy", "@strcat"] {
        assert!(
            !ir.contains(absent),
            "`{absent}` walks to a terminator the value no longer needs:\n{ir}"
        );
    }
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_optional_object_fields_and_object_updates() {
    let source = r#"
        interface User {
            name: string;
            age: i32;
            nickname?: string;
        }

        const main = (): void => {
            const user: User = { name: "Ada", age: 36 };
            const renamed: User = { ...user, name: "Grace" };
            const withNickname: User = { ...renamed, nickname: "Amazing Grace" };
            console.log(withNickname.name);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-object-test-{}", std::process::id()));
    compile(&program, "object_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("insertvalue"));
    assert!(ir.contains("Amazing Grace"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_static_object_pick_and_omit_projections() {
    let ir = compile_to_ir(
        r#"
            interface User {
                name: string;
                age: i32;
                nickname?: string;
            }

            function main(): void {
                const user: User = { name: "Ada", age: 36 };
                const picked = user.pick(["name", "nickname"]);
                const omitted = user.omit(["age"]);
                console.log(picked.name, omitted.name);
            }
        "#,
        "object_pick_omit_projection",
    );
    assert!(
        ir.contains("object.projection.field"),
        "missing projection loads:\n{ir}"
    );
    assert!(
        ir.contains("object.projection.field.slot"),
        "missing projection stores:\n{ir}"
    );
    assert!(
        !ir.contains("object.projection.key"),
        "static projection must not materialize keys at runtime:\n{ir}"
    );
}

#[test]
fn emits_runtime_string_for_template_literal() {
    let source = r#"
        const greet = (name: string): void => {
            console.log(`Hello, ${name}`);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-template-test-{}", std::process::id()));
    compile(&program, "template_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // Joined in one pass: the parts carry their lengths, so there is nothing
    // to measure and no format string to walk.
    assert!(ir.contains("@llvm.memcpy"));
    assert!(ir.contains("@tyrus_string_alloc"));
    for absent in ["@snprintf", "@calloc"] {
        assert!(
            !ir.contains(absent),
            "a template literal no longer measures its parts with `{absent}`:\n{ir}"
        );
    }
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn interpolates_wide_and_unsigned_primitives_as_strings() {
    // Wide and unsigned integers, `boolean` and floats must each be rendered to
    // a string (not passed as raw `%d`/`%lld` varargs, which would mis-size a
    // 128-bit value and corrupt the remaining arguments).
    let source = r#"
        const main = (): void => {
            const a: u128 = 42;
            const b: usize = 7;
            const c: boolean = true;
            const d: f64 = 1.5;
            const e: i128 = -9000000000;
            console.log(`${a} ${b} ${c} ${d} ${e}`);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-template-wide-{}", std::process::id()));
    compile(&program, "template_wide", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // Every interpolated scalar goes through a string formatter, so the format
    // string only ever uses `%s` placeholders.
    assert!(ir.contains("tyrus_format_u128"));
    assert!(ir.contains("tyrus_format_i128"));
    assert!(ir.contains("tyrus_format_f64"));
    assert!(
        !ir.contains("%lld"),
        "template must not pass raw integer varargs"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_readonly_non_copy_function_arguments_without_consuming_callers() {
    let source = r#"
        interface User {
            name: string;
        }

        const greet = (name: string): void => {
            console.log(name);
        };

        const showUser = (user: User): void => {
            console.log(user.name);
        };

        const main = (): void => {
            const name: string = "Ada";
            greet(name);
            console.log(name);

            const user: User = { name: "Grace" };
            showUser(user);
            console.log(user.name);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-readonly-call-{}", std::process::id()));
    compile(&program, "readonly_call", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("call void @greet"));
    assert!(ir.contains("call void @showUser"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_for_of_over_a_tuple_without_allocating() {
    let source = r#"
        const main = (): void => {
            const point: [i32, i32, i32] = [10, 20, 30];
            for (const value of point) {
                console.log(value);
            }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();

    let output = std::env::temp_dir().join(format!("tyrus-tuple-forof-{}", std::process::id()));
    compile(&program, "tuple_forof", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // The tuple is spilled to a stack slot and walked in place: no heap buffer
    // is allocated to iterate it.
    assert!(ir.contains("forof_tuple"));
    assert!(ir.contains("forof.cond"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_in_place_field_mutation() {
    let source = r#"
        interface Line {
            length: i64;
        }

        interface Point {
            x: i64;
            y: i64;
        }

        const main = (): void => {
            let p: Point = { x: 1, y: 2 };
            p.x = 10;
            p.y += 5;
            console.log(p.x);

            let points: Point[] = [{ x: 0, y: 0 }];
            points[0].x = 99;
            console.log(points[0].x);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();

    let output = std::env::temp_dir().join(format!("tyrus-field-assign-{}", std::process::id()));
    compile(&program, "field_assign", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // A field write lowers to a GEP into the struct slot followed by a store.
    assert!(ir.contains("getelementptr"));
    assert!(ir.contains("store"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_typescript_style_tuples() {
    let source = r#"
        const lengthSquared = (point: [f64, f64]): f64 => {
            const x: f64 = point[0];
            const y: f64 = point[1];
            return x * x + y * y;
        };

        const main = (): void => {
            const point: [f64, f64] = [3.0, 4.0];
            const [x, y] = point;
            console.log(x);
            console.log(y);
            console.log(lengthSquared(point));
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-tuple-{}", std::process::id()));
    compile(&program, "tuple_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("define double @lengthSquared({ double, double }"));
    assert!(ir.contains("extractvalue { double, double }"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_indirect_call_for_arrow_function_value() {
    let source = r#"
        const main = (): void => {
            const factor: i32 = 2;
            const double: (i32) => i32 = (value: i32): i32 => value * factor;
            const result: i32 = double(21);
            console.log(result);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-arrow-test-{}", std::process::id()));
    compile(&program, "arrow_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("__tyrus_arrow_0"));
    assert!(ir.contains("closure_environment"));
    assert!(ir.contains("call i32 %"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn monomorphizes_explicit_and_inferred_generic_calls() {
    let source = r#"
        const identity = <T>(value: T): T => value;

        const main = (): void => {
            const count: i32 = identity<i32>(42);
            const message: string = identity("tyrus");
            console.log(count);
            console.log(message);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-generics-test-{}", std::process::id()));
    compile(&program, "generics_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("@identity.__tyrus_generic.i32"));
    assert!(ir.contains("@identity.__tyrus_generic.string"));
    assert_eq!(
        ir.matches("define i32 @identity.__tyrus_generic.i32")
            .count(),
        1
    );
    assert_eq!(
        ir.matches("define { ptr, i64 } @identity.__tyrus_generic.string")
            .count(),
        1
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_native_file_operations_for_node_compatible_fs_methods() {
    let source = r#"
        __tyrus_fs_writeFileSync("message.txt", "hello");
        const message: string = __tyrus_fs_readFileSync("message.txt");
        console.log(message);
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-test-{}", std::process::id()));
    compile(&program, "fs_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("@tyrus_fs_read_file_sync"));
    assert!(ir.contains("@tyrus_fs_write_file_sync"));
    assert!(ir.contains("@tyrus_fs_take_error"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_read_file_sync_resolves_the_path_before_opening_and_frees_it_after() {
    let source = r#"
        __tyrus_fs_readFileSync("message.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-fs-resolve-read-{}", std::process::id()));
    compile(&program, "fs_resolve_read", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call { ptr, i64 } @tyrus_fs_read_file_sync("),
        "expected the path to be resolved inside the runtime wrapper:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_read_file_sync_return_value_is_registered_as_owned() {
    // `readFileSync`'s returned buffer is a fresh `calloc`, but nothing
    // registered it for cleanup, a leak on every call. Asserted here at the
    // IR level; the actual leak is guarded by `tests/leaks/clean/`.
    let source = r#"
        function main() {
            const message: string = __tyrus_fs_readFileSync("message.txt");
            console.log(message);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-fs-owned-{}", std::process::id()));
    compile(&program, "fs_owned", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_string_release_buffer("),
        "expected readFileSync's result to be released at scope exit:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_readdir_emits_call_to_tyrus_fs_readdir() {
    let source = r#"
        __tyrus_fs_readdir("./");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-readdir-{}", std::process::id()));
    compile(&program, "fs_readdir", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_readdir("),
        "expected call to tyrus_fs_readdir:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_readdir_with_options_passes_options_pointer() {
    let source = r#"
        __tyrus_fs_readdir("./", { recursive: true });
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-readdir-opts-{}", std::process::id()));
    compile(&program, "fs_readdir_opts", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_readdir("),
        "expected call to tyrus_fs_readdir:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_mkdir_emits_call_to_tyrus_fs_mkdir() {
    let source = r#"
        __tyrus_fs_mkdir("./test-dir");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-mkdir-{}", std::process::id()));
    compile(&program, "fs_mkdir", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_mkdir("),
        "expected call to tyrus_fs_mkdir:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_rm_emits_call_to_tyrus_fs_rm() {
    let source = r#"
        __tyrus_fs_rm("./test.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-rm-{}", std::process::id()));
    compile(&program, "fs_rm", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_rm("),
        "expected call to tyrus_fs_rm:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_rm_with_options_passes_options_pointer() {
    let source = r#"
        __tyrus_fs_rm("./test-dir", { recursive: true, force: true });
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-rm-opts-{}", std::process::id()));
    compile(&program, "fs_rm_opts", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_rm("),
        "expected call to tyrus_fs_rm:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_cp_emits_call_to_tyrus_fs_cp() {
    let source = r#"
        __tyrus_fs_cp("./a.txt", "./b.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-cp-{}", std::process::id()));
    compile(&program, "fs_cp", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_cp("),
        "expected call to tyrus_fs_cp:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_mv_emits_call_to_tyrus_fs_mv() {
    let source = r#"
        __tyrus_fs_mv("./a.txt", "./b.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-mv-{}", std::process::id()));
    compile(&program, "fs_mv", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_mv("),
        "expected call to tyrus_fs_mv:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_remove_all_emits_call_to_tyrus_fs_removeall() {
    let source = r#"
        __tyrus_fs_removeAll("./test-dir");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-removeAll-{}", std::process::id()));
    compile(&program, "fs_remove_all", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_remove_all("),
        "expected call to tyrus_fs_remove_all:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_stat_emits_call_to_tyrus_fs_stat() {
    let source = r#"
        __tyrus_fs_stat("./message.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-stat-{}", std::process::id()));
    compile(&program, "fs_stat", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_stat("),
        "expected call to tyrus_fs_stat:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_metadata_emits_call_to_tyrus_fs_metadata() {
    let source = r#"
        __tyrus_fs_metadata("./message.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-metadata-{}", std::process::id()));
    compile(&program, "fs_metadata", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_metadata("),
        "expected call to tyrus_fs_metadata:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_disk_usage_emits_call_to_tyrus_fs_disk_usage() {
    let source = r#"
        __tyrus_fs_disk_usage("./");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-disk-usage-{}", std::process::id()));
    compile(&program, "fs_disk_usage", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_disk_usage("),
        "expected call to tyrus_fs_disk_usage:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_mime_emits_call_to_tyrus_fs_mime() {
    let source = r#"
        __tyrus_fs_mime("./file.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-mime-{}", std::process::id()));
    compile(&program, "fs_mime", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call ptr @tyrus_fs_mime("),
        "expected call to tyrus_fs_mime:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_chmod_emits_call_to_tyrus_fs_chmod() {
    let source = r#"
        __tyrus_fs_chmod("./file.txt", 0);
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-chmod-{}", std::process::id()));
    compile(&program, "fs_chmod", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_chmod("),
        "expected call to tyrus_fs_chmod:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_chown_emits_call_to_tyrus_fs_chown() {
    let source = r#"
        __tyrus_fs_chown("./file.txt", 1000, 1000);
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-chown-{}", std::process::id()));
    compile(&program, "fs_chown", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_chown("),
        "expected call to tyrus_fs_chown:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_readlink_emits_call_to_tyrus_fs_readlink() {
    let source = r#"
        __tyrus_fs_readlink("./file.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-readlink-{}", std::process::id()));
    compile(&program, "fs_readlink", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call { ptr, i64 } @tyrus_fs_readlink("),
        "expected call to tyrus_fs_readlink:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_symlink_emits_call_to_tyrus_fs_symlink() {
    let source = r#"
        __tyrus_fs_symlink("./target.txt", "./link.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-symlink-{}", std::process::id()));
    compile(&program, "fs_symlink", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_symlink("),
        "expected call to tyrus_fs_symlink:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_hard_link_emits_call_to_tyrus_fs_hard_link() {
    let source = r#"
        __tyrus_fs_hard_link("./target.txt", "./link.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-hard-link-{}", std::process::id()));
    compile(&program, "fs_hard_link", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_hard_link("),
        "expected call to tyrus_fs_hard_link:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_canonicalize_emits_call_to_tyrus_fs_canonicalize() {
    let source = r#"
        __tyrus_fs_canonicalize("./file.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-canonicalize-{}", std::process::id()));
    compile(&program, "fs_canonicalize", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call { ptr, i64 } @tyrus_fs_canonicalize("),
        "expected call to tyrus_fs_canonicalize:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_glob_emits_call_to_tyrus_fs_glob() {
    let source = r#"
        __tyrus_fs_glob("*.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-glob-{}", std::process::id()));
    compile(&program, "fs_glob", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_glob("),
        "expected call to tyrus_fs_glob:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_search_emits_call_to_tyrus_fs_search() {
    let source = r#"
        __tyrus_fs_search("*.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-search-{}", std::process::id()));
    compile(&program, "fs_search", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_search("),
        "expected call to tyrus_fs_search:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_diff_emits_call_to_tyrus_fs_diff() {
    let source = r#"
        __tyrus_fs_diff("./a.txt", "./b.txt");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-diff-{}", std::process::id()));
    compile(&program, "fs_diff", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_diff("),
        "expected call to tyrus_fs_diff:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_atomic_write_emits_call_to_tyrus_fs_atomic_write() {
    let source = r#"
        __tyrus_fs_atomic_write("./file.txt", "hello");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-atomic-write-{}", std::process::id()));
    compile(&program, "fs_atomic_write", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_atomic_write("),
        "expected call to tyrus_fs_atomic_write:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_temp_dir_emits_call_to_tyrus_fs_temp_dir() {
    let source = r#"
        __tyrus_fs_temp_dir();
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-temp-dir-{}", std::process::id()));
    compile(&program, "fs_temp_dir", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_fs_temp_dir("),
        "expected call to tyrus_fs_temp_dir:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_temp_file_emits_call_to_tyrus_fs_temp_file() {
    let source = r#"
        __tyrus_fs_temp_file();
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-temp-file-{}", std::process::id()));
    compile(&program, "fs_temp_file", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call { ptr, i64 } @tyrus_fs_temp_file("),
        "expected call to tyrus_fs_temp_file:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn fs_watch_emits_call_to_tyrus_fs_watch() {
    let source = r#"
        __tyrus_fs_watch("./tmp");
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-fs-watch-{}", std::process::id()));
    compile(&program, "fs_watch", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call ptr @tyrus_fs_watch("),
        "expected call to tyrus_fs_watch:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_fs_take_error("),
        "expected error guard call:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_modulo_and_exponentiation_for_integers_and_floats() {
    let source = r#"
        const integerModulo = (left: i32, right: i32): i32 => left % right;
        const integerPower = (base: i32, exponent: i32): i32 => base ** exponent;
        const floatModulo = (left: f64, right: f64): f64 => left % right;
        const floatPower = (base: f64, exponent: f64): f64 => base ** exponent;
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-operators-test-{}", std::process::id()));
    compile(&program, "operators_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("srem i32"));
    assert!(ir.contains("frem double"));
    assert!(ir.contains("@__tyrus_pow_i32"));
    assert!(ir.contains("@llvm.pow.f64"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_modulo_and_power_assignments() {
    let source = r#"
        const main = (): void => {
            let value: i32 = 10;
            value %= 4;
            value **= 3;
            console.log(value);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!(
        "tyrus-compound-operators-test-{}",
        std::process::id()
    ));
    compile(
        &program,
        "compound_operators_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("@__tyrus_pow_i32"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_short_circuit_logical_assignments() {
    let source = r#"
        const main = (): void => {
            let enabled: boolean = true;
            enabled &&= false;
            enabled ||= true;
            let name: string? = "Ada";
            name ??= "guest";
            console.log(enabled);
            console.log(name ?? "missing");
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!(
        "tyrus-logical-assignments-test-{}",
        std::process::id()
    ));
    compile(
        &program,
        "logical_assignments_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("logical.assign"));
    assert!(ir.contains("logical.continue"));
    assert!(ir.contains("is_null"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_lazy_logical_and_nullish_expressions() {
    let source = r#"
        const evaluateBoolean = (): boolean => true;
        const evaluateString = (): string => "fallback";
        const printMissing = (missing?: string): void => {
            console.log(missing ?? evaluateString());
        };
        const main = (): void => {
            const disabled: boolean = false;
            const enabled: boolean = true;
            console.log(disabled && evaluateBoolean());
            console.log(enabled || evaluateBoolean());
            printMissing();
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-lazy-operators-{}", std::process::id()));
    compile(&program, "lazy_operators", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();

    assert!(ir.matches("logical.right").count() >= 2);
    assert!(ir.matches("logical.merge").count() >= 2);
    assert!(ir.contains("coalesce.fallback:"));
    assert!(ir.contains("coalesce.present:"));
    assert!(ir.contains("coalesce.merge:"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn runtime_safety_aborts_route_through_runtime_panic() {
    // Compiler-inserted safety checks (here: integer division by zero) must
    // abort via the runtime panic helper (stderr + exit), never printing the
    // error to stdout via `puts`.
    let source = r#"
        const getZero = (): i32 => 0;
        const main = (): void => {
            console.log(10 / getZero());
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-runtime-panic-{}", std::process::id()));
    compile(&program, "runtime_panic", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call void @tyrus_panic"),
        "safety abort should call the runtime panic helper, got:\n{ir}"
    );
    assert!(ir.contains("tyrus runtime error: integer division by zero"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn lowers_optional_unwrap_ast_to_runtime_guard() {
    // User-written optional force unwrap is rejected by the type checker
    // (E0716). Keep the backend lowering defensive for malformed or legacy ASTs.
    let source = r#"
        const show = (value?: string): void => {
            console.log(value!);
        };
        const main = (): void => {
            show();
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-guarded-unwrap-{}", std::process::id()));
    compile(&program, "guarded_unwrap", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();

    assert!(ir.contains("unwrap.failure:"));
    assert!(ir.contains("unwrap.present:"));
    // The failure path aborts through the runtime panic helper (stderr + exit),
    // not stdout via `puts`/`abort`.
    assert!(ir.contains("call void @tyrus_panic"));
    assert!(ir.contains("tyrus runtime error: attempted to unwrap null"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_lazy_optional_method_calls() {
    let source = r#"
        const show = (values?: i32[]): void => {
            const contains: boolean? = values?.includes(2);
            console.log(contains ?? false);
        };
        const main = (): void => {
            show();
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-optional-method-{}", std::process::id()));
    compile(&program, "optional_method", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();

    assert!(ir.contains("optional.absent:"));
    assert!(ir.contains("optional.present:"));
    assert!(ir.contains("optional.merge:"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_native_http_router_calls() {
    let source = r#"
        interface HealthRequest {}
        interface HealthResponse {
            status: string;
        }
        enum HttpStatus { Ok = 200 }
        const handler = (request: HealthRequest, reply: HttpReply<HealthResponse>): void => {
            reply.status(HttpStatus.Ok).send({ status: "ok" });
        };
        const app: HttpRouter = __tyrus_http_createRouter();
        app.cors({
            origin: ["http://localhost:5173"],
            methods: ["GET", "OPTIONS", "QUERY"],
            allowedHeaders: ["Content-Type"],
            exposedHeaders: [],
            credentials: false,
            maxAge: 3600
        });
        app.trustedProxies(["10.0.0.0/8"], "x-client-ip");
        app.rateLimit({ max: 100, globalMax: 250, ban: 3, banWindow: "15 minutes", timeWindow: "1 minute" });
        app.get("/health", {
            response: { 200: HealthResponse },
            config: { rateLimit: { max: 20, globalMax: 50, ban: 2, banWindow: "10 minutes", timeWindow: "1 minute" } },
            handler: handler
        });
        app.options("/health", { response: { 200: HealthResponse }, handler: handler });
        app.query("/health", { response: { 200: HealthResponse }, handler: handler });
        app.listen(3000);
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-http-test-{}", std::process::id()));
    compile(&program, "http_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("@tyrus_http_router_new"));
    assert!(ir.contains("@tyrus_http_router_cors"));
    assert!(ir.contains("@tyrus_http_router_trusted_proxies"));
    assert!(ir.contains("@tyrus_http_router_rate_limit"));
    assert!(ir.contains("@tyrus_http_router_get"));
    assert!(ir.contains("@tyrus_http_router_options"));
    assert!(ir.contains("@tyrus_http_router_query"));
    assert!(ir.contains("@tyrus_http_router_listen"));
    assert!(ir.contains("@__tyrus_http_callback_handler"));
    assert!(ir.contains("i64 20"));
    assert!(ir.contains("i64 50"));
    assert!(ir.contains("i64 250"));
    assert!(ir.contains("i64 3"));
    assert!(ir.contains("i64 2"));
    assert!(ir.contains("i64 900000"));
    assert!(ir.contains("i64 600000"));
    assert!(ir.contains("i64 60000"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_http_pre_handler_callback_table() {
    let ir = compile_to_ir(
        r#"
            interface HealthResponse { status: string; }
            enum HttpStatus { Ok = 200, Unauthorized = 401 }
            function requireApiKey(request: HttpRequest): HttpResponse | true {
                if (request.headers.includes("x-api-key")) { return true; }
                return { statusCode: HttpStatus.Unauthorized, body: "Unauthorized", cookies: "" };
            }
            const health = (request: {}, reply: HttpReply<HealthResponse>): void => {
                reply.status(HttpStatus.Ok).send({ status: "ok" });
            };
            const app: HttpRouter = __tyrus_http_createRouter();
            app.get("/health", {
                response: { 200: HealthResponse },
                preHandler: [requireApiKey],
                handler: health
            });
        "#,
        "http_pre_handler",
    );
    assert!(
        ir.contains("@__tyrus_http_pre_handler_requireApiKey"),
        "{ir}"
    );
    assert!(ir.contains("@__tyrus_http_pre_handlers_"), "{ir}");
    assert!(ir.contains("pre_handler.has_response"), "{ir}");
    assert!(ir.contains("pre_handler.response"), "{ir}");
}

#[test]
fn emits_http_response_hook_callback() {
    let ir = compile_to_ir(
        r#"
            enum HttpStatus { Ok = 200 }
            function recordAccess(access: HttpAccessLog): void {
                console.log(access.requestId, access.duration.milliseconds);
            }
            const app: HttpRouter = __tyrus_http_createRouter();
            app.onResponse(recordAccess);
        "#,
        "http_response_hook",
    );
    assert!(ir.contains("@tyrus_http_router_on_response"), "{ir}");
    assert!(
        ir.contains("@__tyrus_http_response_hook_recordAccess"),
        "{ir}"
    );
}

#[test]
fn emits_http_server_logger_option() {
    let ir = compile_to_ir(
        r#"
            const app: HttpRouter = __tyrus_http_createRouter();
            app.listen(3000, { logger: true });
        "#,
        "http_server_logger",
    );
    assert!(ir.contains("i64 -1, i64 1, { ptr, i64 }"), "{ir}");
    assert!(ir.contains("@tyrus_http_router_listen"), "{ir}");
}

#[test]
fn emits_http_csrf_policy() {
    let ir = compile_to_ir(
        r#"
            const app: HttpRouter = __tyrus_http_createRouter();
            app.csrf({ cookie: "__Host-csrf", header: "x-csrf-token" });
        "#,
        "http_csrf",
    );
    assert!(ir.contains("@tyrus_http_router_csrf"), "{ir}");
    assert!(ir.contains("csrf_options"), "{ir}");
}

#[test]
fn emits_http_no_content_void_response_contract() {
    let ir = compile_to_ir(
        r#"
            enum HttpStatus { NoContent = 204 }
            const remove = (request: {}, reply: HttpReply<void>): void => {
                reply.status(HttpStatus.NoContent).send();
            };
            const app: HttpRouter = __tyrus_http_createRouter();
            app.delete("/users/:id", {
                response: { 204: void },
                handler: remove
            });
        "#,
        "http_no_content_void",
    );
    assert!(ir.contains("http.reply.empty.body"), "{ir}");
    assert!(ir.contains("@tyrus_http_router_delete"), "{ir}");
}

#[test]
fn emits_http_schema_wrapper_validation_and_json_calls() {
    let source = r#"
        interface CreateUserRequest {
            @notEmpty()
            name: string;
            @min(18)
            age: i32;
            amount: decimal;
            tags: string[];
        }
        interface UserResponse {
            @notEmpty()
            id: string;
            name: string;
            nickname?: string;
            adult: boolean;
            amount: decimal;
            tags: string[];
        }
        type CreateUserRouteRequest = {
            body: CreateUserRequest;
        };
        enum HttpStatus { Created = 201 }
        const createUser = (request: CreateUserRouteRequest, reply: HttpReply<UserResponse>): void => {
            reply.status(HttpStatus.Created).send({ id: "user-1", name: request.body.name, adult: true, amount: request.body.amount, tags: request.body.tags });
        };
        const app: HttpRouter = __tyrus_http_createRouter();
        app.post("/users", {
            body: CreateUserRequest,
            response: { 201: UserResponse },
            handler: createUser
        });
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-http-schema-test-{}", std::process::id()));
    compile(
        &program,
        "http_schema_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();

    assert!(ir.contains("@__tyrus_http_callback_createUser"));
    assert!(ir.contains("@tyrus_json_document_parse"));
    assert!(ir.contains("@tyrus_json_document_get_string"));
    assert!(ir.contains("@tyrus_json_document_get_i32"));
    assert!(ir.contains("@tyrus_json_document_get_decimal"));
    assert!(ir.contains("@tyrus_json_document_get_array"));
    assert!(ir.contains("@tyrus_json_array_get_string"));
    assert!(ir.contains("@tyrus_json_array_free"));
    assert!(ir.contains("@tyrus_json_array_builder_new"));
    assert!(ir.contains("@tyrus_json_builder_add_raw"));
    assert!(ir.contains("automatic.json.add_array"));
    assert!(ir.contains("@tyrus_json_document_has_only_fields"));
    assert!(ir.contains("@tyrus_json_document_free"));
    assert!(ir.contains("http.json.known_fields.valid"));
    assert!(ir.contains("@tyrus_validate_CreateUserRequest_ok"));
    assert!(ir.contains("@tyrus_validate_UserResponse_ok"));
    assert!(ir.contains("@tyrus_json_builder_add_string"));
    assert!(ir.contains("@tyrus_json_builder_add_decimal"));
    assert!(ir.contains("automatic.json.optional.has_value"));
    assert!(ir.contains("automatic.json.optional.skip"));
    assert!(ir.contains("automatic.json.finish"));
    assert!(
        !ir.contains("http.json.builder"),
        "HTTP responses must use the same object writer as `toJson()`:\n{ir}"
    );
    assert!(ir.contains("@tyrus_http_set_validation_error"));
    // The body needs no ownership hand-off any more: a `string` carries its own
    // ownership bit, so `finalize_response` releases whatever it finds, a
    // literal releases as a no-op, an allocation is reclaimed. The side table
    // that used to answer "may I free this?" is gone with the pointer it
    // stood in for.
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_http_inline_declarative_route_handlers() {
    let source = r#"
        interface UserParams {
            id: string;
        }
        interface CreateUserBody {
            name: string;
        }
        interface UserQuery {
            active: boolean;
        }
        interface AuthHeaders {
            authorization: string;
        }
        interface UserCookies {
            session: string;
        }
        interface UserResponse {
            id: string;
            name: string;
        }
        interface ApiError {
            message: string;
        }
        interface CookieOptions {
            domain?: string;
            path?: string;
            maxAge?: i64;
            secure?: boolean;
            httpOnly?: boolean;
            sameSite?: string;
        }
        enum HttpStatus { Created = 201 }
        const app: HttpRouter = __tyrus_http_createRouter();
        app.post("/users/:id", {
            params: UserParams,
            query: UserQuery,
            headers: AuthHeaders,
            cookies: UserCookies,
            body: CreateUserBody,
            response: { 201: UserResponse, 409: ApiError },
            handler: (request, reply) => {
                const active: boolean = request.query.active;
                const authorization: string = request.headers.authorization;
                const session: string = request.cookies.session;
                console.log(active);
                console.log(authorization);
                console.log(session);
                reply.status(HttpStatus.Created).send({
                    id: request.params.id,
                    name: request.body.name
                });
            }
        });
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-http-inline-schema-test-{}",
        std::process::id()
    ));
    compile(
        &program,
        "http_inline_schema_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();

    assert!(ir.contains("@__tyrus_http_inline_handler_"));
    assert!(ir.contains("@tyrus_json_document_get_string"));
    assert!(ir.contains("@tyrus_json_document_get_bool"));
    assert!(ir.contains("@tyrus_validate_UserParams_ok"));
    assert!(ir.contains("@tyrus_validate_UserQuery_ok"));
    assert!(ir.contains("@tyrus_validate_AuthHeaders_ok"));
    assert!(ir.contains("@tyrus_validate_UserCookies_ok"));
    assert!(ir.contains("@tyrus_validate_CreateUserBody_ok"));
    assert!(ir.contains("@tyrus_validate_UserResponse_ok"));
    assert!(ir.contains("i32 201"));
    std::fs::remove_file(ir_path).unwrap();
}

/// Emitting a function leaves the builder inside it, so a route registered from
/// within another function has to put the builder back. Without that, the
/// `router.get` call, `listen` and the caller's own return were appended to the
/// handler instead: IR that names values from a different function, which
/// `compile`'s verify step rejects.
#[test]
fn registers_an_async_inline_handler_from_inside_a_function() {
    let source = r#"
        enum HttpStatus { Ok = 200 }
        interface OkResponse {
            ok: boolean;
        }
        const main = (): void => {
            const app: HttpRouter = __tyrus_http_createRouter();
            app.get("/ok", {
                response: { 200: OkResponse },
                handler: async (request, reply) => {
                    reply.status(HttpStatus.Ok).send({ ok: true });
                }
            });
            app.listen(3000);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-http-async-inline-test-{}",
        std::process::id()
    ));
    // `compile` runs `module.verify()`, so misplaced instructions fail here.
    compile(
        &program,
        "http_async_inline_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("@__tyrus_http_inline_handler_"));
    assert!(ir.contains("@tyrus_http_router_listen"));
    std::fs::remove_file(ir_path).unwrap();
}

/// An absent optional field is an answer, not a failure. The read branches
/// three ways so the runtime's "no such field" status becomes the empty value
/// rather than a rejected request.
#[test]
fn emits_a_three_way_read_for_an_optional_request_field() {
    let source = r#"
        enum HttpStatus { Created = 201 }
        interface CreateBody {
            name: string;
            nickname?: string;
            age?: i32;
        }
        interface CreatedResponse {
            name: string;
        }
        const main = (): void => {
            const app: HttpRouter = __tyrus_http_createRouter();
            app.post("/users", {
                body: CreateBody,
                response: { 201: CreatedResponse },
                handler: (request, reply) => {
                    reply.status(HttpStatus.Created).send({ name: request.body.name });
                }
            });
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-http-optional-field-test-{}",
        std::process::id()
    ));
    compile(
        &program,
        "http_optional_field_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("http.json.optional.present"));
    assert!(ir.contains("http.json.optional.absent"));
    assert!(ir.contains("http.json.optional.invalid"));
    assert!(ir.contains("@tyrus_json_document_get_i32"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_http_reply_status_send_handlers() {
    let source = r#"
        enum HttpStatus { Created = 201, Conflict = 409 }
        interface CreateUserBody {
            name: string;
        }
        interface UserResponse {
            id: string;
            name: string;
        }
        interface ApiError {
            message: string;
        }
        const app: HttpRouter = __tyrus_http_createRouter();
        app.post("/users", {
            body: CreateUserBody,
            response: { 201: UserResponse, 409: ApiError },
            handler: (request, reply) => {
                const conflict: boolean = request.body.name === "conflict";
                if (conflict) {
                    return reply.status(HttpStatus.Conflict).send({ message: "Email already exists" });
                }
                reply
                    .setCookie("session", "abc", { path: "/", secure: true, httpOnly: true, sameSite: "lax" })
                    .clearCookie("preview")
                    .header("x-request-id", "request-42")
                    .appendHeader("link", "</users?page=2>; rel=next")
                    .removeHeader("x-unused")
                    .type("application/json; charset=utf-8")
                    .status(HttpStatus.Created)
                    .send({
                        id: "user-1",
                        name: request.body.name
                    });
            }
        });
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-http-reply-schema-test-{}",
        std::process::id()
    ));
    compile(
        &program,
        "http_reply_schema_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();

    assert!(ir.contains("@__tyrus_http_inline_handler_"));
    assert!(ir.contains("@__tyrus_http_callback___tyrus_http_inline_handler_"));
    assert!(ir.contains("@tyrus_http_reply_set_cookie"));
    assert!(ir.contains("@tyrus_http_reply_set_cookie_with_options"));
    assert!(ir.contains("@tyrus_http_reply_clear_cookie"));
    assert!(ir.contains("@tyrus_http_reply_header"));
    assert!(ir.contains("@tyrus_http_reply_append_header"));
    assert!(ir.contains("@tyrus_http_reply_remove_header"));
    assert!(ir.contains("@tyrus_http_reply_type"));
    assert!(ir.contains("@tyrus_validate_ApiError_ok"));
    assert!(ir.contains("Email already exists"));
    assert!(ir.contains("http.reply.status.ptr"));
    assert!(ir.contains("http.reply.body.ptr"));
    assert!(ir.contains("@tyrus_validate_CreateUserBody_ok"));
    assert!(ir.contains("@tyrus_validate_UserResponse_ok"));
    assert!(ir.contains("i32 201"));
    let set_cookie = ir.find("call i32 @tyrus_http_reply_set_cookie").unwrap();
    let clear_cookie = ir.find("call i32 @tyrus_http_reply_clear_cookie").unwrap();
    let status = ir.rfind("http.reply.status.ptr").unwrap();
    let body = ir.find("http.reply.body.ptr").unwrap();
    assert!(set_cookie < clear_cookie && clear_cookie < status && status < body);
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_http_named_declarative_route_handlers() {
    let source = r#"
        interface UserParams {
            id: string;
        }
        interface UserResponse {
            id: string;
        }
        type GetUserRequest = {
            params: UserParams;
        };
        enum HttpStatus { Ok = 200 }
        const getUser = (request: GetUserRequest, reply: HttpReply<UserResponse>): void => {
            reply.status(HttpStatus.Ok).send({ id: request.params.id });
        };
        const app: HttpRouter = __tyrus_http_createRouter();
        app.get("/users/:id", {
            params: UserParams,
            response: { 200: UserResponse },
            handler: getUser
        });
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-http-named-schema-test-{}",
        std::process::id()
    ));
    compile(
        &program,
        "http_named_schema_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();

    assert!(ir.contains("@__tyrus_http_callback_getUser"));
    assert!(ir.contains("@tyrus_validate_UserParams_ok"));
    assert!(ir.contains("@tyrus_validate_UserResponse_ok"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_async_http_handlers_that_return_promises_to_the_runtime() {
    let source = r#"
        interface HealthResponse {
            status: string;
        }
        enum HttpStatus { Ok = 200 }
        async function health(request: {}, reply: HttpReply<HealthResponse>): Promise<void> {
            await __tyrus_task_sleepAsync(1);
            reply.status(HttpStatus.Ok).send({ status: "ok" });
        }
        const app: HttpRouter = __tyrus_http_createRouter();
        app.get("/health", {
            response: { 200: HealthResponse },
            handler: health
        });
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-http-async-test-{}", std::process::id()));
    compile(&program, "http_async_test", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();

    assert!(ir.contains("@__tyrus_async_poll_health"));
    assert!(ir.contains("@__tyrus_http_callback_health"));
    assert!(ir.contains("call ptr @health"));
    assert!(ir.contains("ret ptr %response"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_native_typescript_array_methods() {
    let source = r#"
        interface Score {
            score: i32;
            id: i32;
        }
        const main = (): void => {
            let values: i32[] = [1, 2, 3];
            const first: i32? = values.first();
            const last: i32? = values.last();
            const total: i32 = values.sum();
            const multiplied: i32 = values.product();
            const average: f64? = values.avg();
            let scores: Score[] = [
                { score: 30, id: 3 },
                { score: 10, id: 1 },
                { score: 20, id: 2 },
            ];
            scores.sortBy("score", "desc");
            const byId: Score[] = scores.sortedBy("id");
            let rotated: i32[] = [1, 2, 3, 4];
            rotated.rotate(1);
            rotated.rotate(-1);
            console.log(first ?? -1);
            console.log(last ?? -1);
            console.log(total);
            console.log(multiplied);
            console.log(Array.isArray(values));
            console.log(Array.isArray("values"));
            values.push(4);
            values.unshift(0);
            const removed: i32[] = values.splice(1, 2, 8, 9, 10);
            console.log(removed.length);
            console.log(values.pop() ?? -1);
            console.log(values.shift() ?? -1);
            console.log(values.includes(2));
            const part: i32[] = values.slice(1, 3);
            const combined: i32[] = values.concat(part);
            values.reverse();
            values.fill(7, 0, 1);
            values.copyWithin(1, 2, 3);
            const reversed: i32[] = values.toReversed();
            const replaced: i32[] = values.with(0, 9);
            const random: i32? = values.random();
            const shuffled: i32[] = values.shuffle();
            const sample: i32[] = values.sample(2, { repeat: true });
            const words: string[] = ["tyrus", "arrays"];
            console.log(words.join(" "));
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-array-methods-{}", std::process::id()));
    compile(
        &program,
        "array_methods_test",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("@bool.true"),
        "missing static true result for Array.isArray(array)"
    );
    assert!(
        ir.contains("ptr @bool.false."),
        "missing static false result for Array.isArray(non-array)"
    );
    for symbol in [
        "tyrus_array_push",
        "tyrus_array_unshift",
        "tyrus_array_pop",
        "tyrus_array_shift",
        "tyrus_array_splice",
        "tyrus_array_index_of",
        "tyrus_array_slice",
        "tyrus_array_concat",
        "tyrus_array_reverse",
        "tyrus_array_fill",
        "tyrus_array_copy_within",
        "tyrus_array_with",
        "tyrus_array_random_index",
        "tyrus_array_shuffle",
        "tyrus_array_sample",
        "tyrus_array_join",
    ] {
        assert!(ir.contains(symbol), "missing native call `{symbol}`");
    }
    assert!(ir.contains("array_extreme.present"));
    assert!(ir.contains("array_extreme.done"));
    assert!(ir.contains("array_numeric.condition"));
    assert!(ir.contains("array_sum_next"));
    assert!(ir.contains("array_product_next"));
    assert!(ir.contains("array_average.condition"));
    assert!(ir.contains("stable_sort_key_left"));
    assert!(ir.contains("stable_sort_key_right"));
    assert!(ir.contains("array_rotate.reverse.condition"));
    assert!(ir.contains("array_rotate.done"));
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_contextual_synchronous_functional_array_methods() {
    let source = r#"
        interface Item { group: i32; value: i32; }
        interface WorkItem { title: string; completed: boolean; category: string; }
        const main = (): void => {
            const values: i32[] = [1, 2, 3, 4];
            const partitioned: [i32[], i32[]] = values.partition(value % 2 === 0);
            const windowed: i32[][] = values.windows(2);
            const scanned: i32[] = values.scan(0, (sum, value) => sum + value);
            const products: [i32, i32][] = values.cartesianProduct([10, 20]);
            const matrix: i32[][] = [[1, 2], [3, 4]];
            const transposed: i32[][] = matrix.transpose();
            const items: Item[] = [{ group: 1, value: 10 }, { group: 2, value: 20 }, { group: 1, value: 30 }];
            const tasks: WorkItem[] = [
                { title: "Plan", completed: true, category: "work" },
                { title: "Read", completed: false, category: "learning" },
                { title: "Review", completed: true, category: "work" }
            ];
            const [completed, pending] = tasks.partition("completed");
            const [focused, deferred] = tasks.partition("category", "work", "learning");
            const uniqueByGroup: Item[] = items.uniqueBy("group");
            const grouped: Map<i32, Item[]> = items.groupBy("group");
            const uniqueByParityCallback: i32[] = values.uniqueBy(value => value % 2);
            const uniqueByParityImplicit: i32[] = values.uniqueBy(value % 2);
            const groupedParityCallback: Map<i32, i32[]> = values.groupBy(value => value % 2);
            const groupedParityImplicit: Map<i32, i32[]> = values.groupBy(value % 2);
            const mapped: i32[] = values.map(value => value * 2);
            const filtered: i32[] = mapped.filter(value => value > 2);
            const filteredImplicit: i32[] = mapped.filter(value > 2);
            const hasLarge: boolean = values.some(value > 3);
            const allPositive: boolean = values.every(value > 0);
            const found: i32? = filtered.findLast(value => value === 8);
            const foundImplicit: i32? = values.find(value === 3);
            const foundLastImplicit: i32? = values.findLast(value > 1);
            const firstLargeIndex: i64 = values.findIndex(value > 2);
            const lastLargeIndex: i64 = values.findLastIndex(value > 2);
            const total: i32 = filtered.reduce((sum, value) => sum + value, 0);
            const right: i32 = filtered.reduceRight((sum, value) => sum - value);
            let sortable: i32[] = [3, 1, 2];
            sortable.sort((left, right) => left - right);
            const sorted: i32[] = sortable.toSorted();
            const nested: i32[][] = [[1], [2, 3]];
            const flat: i32[] = nested.flat();
            const expanded: i32[] = values.flatMap(value => [value, value]);
            filtered.forEach(value => { console.log(value); });
            console.log(found ?? 0);
            console.log(total);
            console.log(right);
            console.log(sorted[0]);
            console.log(flat[0]);
            console.log(expanded[0]);
            console.log(partitioned[0][0]);
            console.log(windowed[0][0]);
            console.log(scanned[4]);
            console.log(products[0][1]);
            console.log(transposed[0][1]);
            console.log(uniqueByGroup[1].value);
            console.log(completed[0].title);
            console.log(pending[0].title);
            console.log(focused[1].title);
            console.log(deferred.length);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!(
        "tyrus-functional-array-methods-{}",
        std::process::id()
    ));
    compile(
        &program,
        "functional_array_methods",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    for marker in [
        "array.map.condition",
        "array.filter.condition",
        "array.partition.condition",
        "partition.accepted",
        "partition.rejected",
        "array.windows.condition",
        "array.scan.condition",
        "array.cartesian.outer.condition",
        "array.transpose.columns.condition",
        "array.unique_by.condition",
        "array.group_by.condition",
        "array.find.done",
        "reduce.condition",
        "stable_sort.pass.condition",
        "stable_sort.merge.condition",
        "array.flat.condition",
        "array.flatMap.condition",
        "array.forEach.condition",
    ] {
        assert!(ir.contains(marker), "missing LLVM marker `{marker}`");
    }
    // Synchronous callbacks use stack-allocated environments, no free is needed.
    assert!(
        !ir.contains("closure_environment"),
        "synchronous callbacks must not use heap-allocated closure environments"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_zip_as_a_length_guarded_loop_with_a_recoverable_throw() {
    let ir = compile_to_ir(
        r#"
            const main = (): void => {
                const names: string[] = ["a", "b"];
                const scores: i32[] = [1, 2];
                try {
                    const pairs: [string, i32][] = names.zip(scores);
                    console.log(pairs.length);
                    console.log(pairs[0][0]);
                    console.log(pairs[0][1]);
                } catch (error: ZipError) {
                    console.log(error.code);
                    console.log(error.message);
                }
            };
        "#,
        "zip_length_guard",
    );

    for marker in [
        "zip.same_length",
        "zip.mismatch",
        "zip.proceed",
        "array.zip.condition",
        "zip.error.code",
        "zip.error.message",
    ] {
        assert!(ir.contains(marker), "missing LLVM marker `{marker}`");
    }
}

#[test]
fn releases_each_owned_map_callback_result_after_cloning_it_into_the_output() {
    let ir = compile_to_ir(
        r#"
            interface Entry {
                label: string;
            }

            const main = (): void => {
                const entries: Entry[] = [{ label: "value" }];
                console.log(entries.map((entry): string => entry.label));
            };
        "#,
        "temporary_map_callback_result_release",
    );

    let map_body = ir
        .split("array.map.body:")
        .nth(1)
        .and_then(|block| block.split("br label %array.map.condition").next())
        .expect("map code generation must emit its callback body");
    let push = map_body
        .find("call i64 @tyrus_array_push_owned_string")
        .expect("map code generation must append the cloned callback result");
    assert!(
        map_body[push..].contains("call void @tyrus_string_release_buffer("),
        "the owned callback result must be released after its clone is appended\n{map_body}"
    );
}

#[test]
fn moves_fresh_windows_and_transpose_rows_into_their_outer_arrays() {
    let source = r#"
        const main = (): void => {
            const values: i32[] = [1, 2, 3, 4];
            const windows: i32[][] = values.windows(2);
            const matrix: i32[][] = [[1, 2], [3, 4]];
            const transposed: i32[][] = matrix.transpose();
            console.log(windows.length);
            console.log(transposed.length);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-functional-array-owned-moves-{}",
        std::process::id()
    ));
    compile(
        &program,
        "functional_array_owned_moves",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("windows_slice"));
    assert!(ir.contains("transpose_column_value"));
    assert!(
        !ir.contains("call void @__tyrus_clone_async_element_array_i32"),
        "fresh nested arrays must move into the outer array instead of being cloned:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_native_string_methods() {
    let source = r#"
        const main = (): void => {
            const name: string = "tyrus";
            const len: i64 = name.length;
            const ch: string = name.charAt(0);
            const code: i32 = name.charCodeAt(1);
            const found: boolean = name.includes("r");
            const sliced: string = name.slice(0, 2);
            const trimmed: string = name.trim();
            const lower: string = name.toLowerCase();
            const upper: string = name.toUpperCase();
            const replaced: string = name.replace("s", "S");
            const regexMatch: string[]? = name.match(/r(st)/);
            const regexMatchAll: string[][] = name.matchAll(/[rs]/);
            const regexSearch: i32 = name.search(/st/);
            const regexReplaced: string = name.replace(/s+/, "S");
            const regexSplit: string[] = name.split(/s/);
            const constructedRegex: Regex = /TYRUS/i;
            const constructedRegexMatch: boolean = constructedRegex.test(name);
            const repeated: string = name.repeat(3);
            const padded: string = name.padStart(10, "-");
            const joined: string = name.concat("!", "?");
            console.log(len);
            console.log(ch);
            console.log(code);
            console.log(found);
            console.log(sliced);
            console.log(trimmed);
            console.log(lower);
            console.log(upper);
            console.log(replaced);
            if (regexMatch) {
                console.log(regexMatch[0]);
                console.log(regexMatch[1]);
            }
            console.log(regexSearch);
            console.log(regexReplaced);
            console.log(constructedRegexMatch);
            console.log(repeated);
            console.log(padded);
            console.log(joined);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-string-methods-{}", std::process::id()));
    compile(&program, "string_methods", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    for symbol in [
        "tyrus_string_char_at",
        "tyrus_string_char_code_at",
        "tyrus_string_includes",
        "tyrus_string_slice",
        "tyrus_string_trim",
        "tyrus_string_to_lower",
        "tyrus_string_to_upper",
        "tyrus_string_replace",
        "tyrus_regex_exec",
        "tyrus_regex_exec_all",
        "tyrus_string_search_regex",
        "tyrus_regex_replace",
        "tyrus_regex_split",
        "tyrus_string_repeat",
        "tyrus_string_pad_start",
    ] {
        assert!(ir.contains(symbol), "missing native call `{symbol}`");
    }
    // `length` and `+` are not calls at all any more: the count is a field of
    // the value, and concatenation is emitted inline as two `memcpy`s.
    assert!(
        ir.contains("tyrus_string_concat"),
        "`.concat()` is still a runtime call:\n{ir}"
    );
    // `length` is not a call at all any more: the count is a field of the value.
    assert!(
        !ir.contains("tyrus_string_len"),
        "`length` should read the character count from the value:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn preserves_the_environment_of_a_stored_callback() {
    let source = r#"
        const main = (): void => {
            const factor: i32 = 3;
            const scale: (i32) => i32 = value => value * factor;
            const values: i32[] = [1, 2];
            const first: i32[] = values.map(scale);
            const second: i32[] = values.map(scale);
            console.log(first[0]);
            console.log(second[1]);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-stored-callback-{}", std::process::id()));
    compile(&program, "stored_callback", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(ir.contains("closure_environment"));
    assert!(
        ir.contains("tyrus_closure_release"),
        "a stored closure must keep its environment through every call and release its reference at scope exit"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn non_escaping_callback_uses_stack_environment_without_malloc() {
    // The closure captures `factor` (i32, Copy) from the outer scope.
    // Because it is passed directly to a synchronous `map` call it is
    // non-escaping: the environment must be stack-allocated (`closure_env_stack`)
    // and must not use the heap label (`closure_environment`).
    let source = r#"
        const main = (): void => {
            const factor: i32 = 2;
            const numbers: i32[] = [1, 2, 3];
            const doubled: i32[] = numbers.map((n: i32): i32 => {
                return n * factor;
            });
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());
    let output = std::env::temp_dir().join(format!("tyrus-non-escaping-{}", std::process::id()));
    compile(&program, "non_escaping", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        !ir.contains("closure_environment"),
        "non-escaping callback must not use the heap closure environment label"
    );
    assert!(
        ir.contains("closure_env_stack"),
        "non-escaping callback must use a stack-allocated environment"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn a_confined_closure_captures_by_reference() {
    // A closure that only ever gets called stays inside the frame, so its
    // environment is a stack struct of pointers into that frame, no `malloc`,
    // no reference count, and a write from inside reaches the binding outside.
    let source = r#"
        function main(): void {
            let counter = 0;
            const bump = (): i32 => {
                counter = counter + 1;
                return counter;
            };
            console.log(bump());
        }
    "#;
    let ir = compile_to_ir(source, "confined-closure");
    assert!(ir.contains("closure_env_stack"));
    assert!(!ir.contains("call ptr @malloc"));
    assert!(!ir.contains("tyrus_closure_release"));
    // The capture is a pointer into the caller's frame, not a copy of the
    // value: one `ptr` field, stored straight from the outer slot.
    assert!(ir.contains("alloca { ptr }"));
    assert!(ir.contains("capture_ptr"));
}

#[test]
fn a_confined_closure_environment_is_never_released() {
    // Releasing a stack environment would decrement whatever the first captured
    // pointer happens to be and then hand a stack address to `free`. The
    // declaration must not claim ownership of one.
    let source = r#"
        function main(): void {
            let counter = 0;
            const bump = (): void => {
                counter = counter + 1;
            };
            bump();
            console.log(counter);
        }
    "#;
    let ir = compile_to_ir(source, "confined-closure-release");
    assert!(ir.contains("closure_env_stack"));
    assert!(!ir.contains("tyrus_closure_release"));
    assert!(!ir.contains("tyrus_closure_retain"));
}

#[test]
fn escaping_closure_heap_allocates_non_copy_capture() {
    // `f` is returned, so it outlives the frame that built it: the capture has
    // to be cloned into a heap environment the closure owns. Merely binding a
    // closure to a name is not what makes it escape, a closure that stays
    // inside its function points at the slots it captured instead, which is
    // what `a_confined_closure_captures_by_reference` covers.
    let source = r#"
        function make(): () => void {
            const label: string = "hello";
            const f: () => void = (): void => {
                console.log(label);
            };
            return f;
        }
        const main = (): void => {
            make()();
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-escaping-capture-{}", std::process::id()));
    compile(
        &program,
        "escaping_capture",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call ptr @malloc"),
        "escaping closure must heap-allocate its environment"
    );
    assert!(
        ir.contains("closure_environment"),
        "escaping closure must label its heap environment"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn emits_else_if_chain() {
    let source = r#"
        const main = (): void => {
            const score: i64 = 75;
            let grade: string = "";
            if (score >= 90) {
                grade = "A";
            } else if (score >= 80) {
                grade = "B";
            } else if (score >= 70) {
                grade = "C";
            } else {
                grade = "D";
            }
            console.log(grade);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-else-if-{}", std::process::id()));
    compile(&program, "else_if", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("br label"),
        "expected at least one branch in LLVM IR"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_unary_minus() {
    let source = r#"
        const main = (): void => {
            const val: i64 = 42;
            const result: i64 = -val;
            console.log(result);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-unary-minus-{}", std::process::id()));
    compile(&program, "unary_minus", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("sub i64 0"),
        "expected i64 negation via `sub i64 0, %val`"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_div_by_zero_check() {
    let source = r#"
        const main = (): void => {
            const x: i32 = 10 / 0;
            const y: i32 = 10 % 0;
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-div-zero-{}", std::process::id()));
    compile(&program, "div_zero", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("integer division by zero"),
        "expected div-by-zero check for `/`"
    );
    assert!(
        ir.contains("integer remainder by zero"),
        "expected div-by-zero check for `%`"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_decorated_object_fields() {
    let source = r#"
        interface ProductFilter {
            @min(5)
            pageSize: i32;
        }

        const main = (): void => {
            const size: i32 = 3;
            const filter: ProductFilter = {
                pageSize: size,
            };
            console.log(filter);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-validator-field-{}", std::process::id()));
    compile(&program, "validator_field", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("validator.failure"));
    assert!(ir.contains("call void @tyrus_validation_issue_add"));
    assert!(ir.contains("c\"pageSize\""));
    assert!(ir.contains(
        "tyrus validation error: `@min(5)` failed for `pageSize`: value must be greater than or equal to 5"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_named_validator_call_for_decorated_object_updates() {
    let source = r#"
        interface ProductFilter {
            @min(5)
            pageSize: i32;
        }

        const main = (): void => {
            const original: ProductFilter = { pageSize: 10 };
            const nextSize: i32 = 20;
            const updated: ProductFilter = { ...original, pageSize: nextSize };
            console.log(updated.pageSize);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-validator-object-update-{}",
        std::process::id()
    ));
    compile(
        &program,
        "validator_object_update",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.matches("call void @tyrus_validation_issues_begin")
            .count()
            >= 2
    );
    assert!(ir.matches("call void @tyrus_validation_issue_add").count() >= 2);
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_decorated_parameters() {
    let source = r#"
        const divide = (a: i32, @notEqual(0) b: i32): i32 => {
            return a / b;
        };

        const main = (): void => {
            const divisor: i32 = 0;
            console.log(divide(10, divisor));
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-validator-param-{}", std::process::id()));
    compile(&program, "validator_param", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("define void @tyrus_validate_param_divide_b_i32"));
    assert!(ir.contains("call void @tyrus_validate_param_divide_b_i32"));
    assert!(ir.contains("validator.failure"));
    assert!(ir.contains(
        "tyrus validation error: `@notEqual(0)` failed for `b`: value must be different from 0"
    ));
    assert!(!ir.contains("tyrus runtime error: integer division by zero"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_normalized_runtime_validator_checks() {
    let source = r#"
        interface ProductFilter {
            @min(1) @min(5) pageSize: i32;
        }

        const main = (): void => {
            const filter: ProductFilter = { pageSize: 7 };
            console.log(filter.pageSize);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-validator-normalized-{}", std::process::id()));
    compile(
        &program,
        "validator_normalized",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(!ir.contains("`@min(1)` failed for `pageSize`"));
    assert!(ir.contains("`@min(5)` failed for `pageSize`"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

/// A top-level declaration is emitted into `main` before its body, and the
/// blocks it leaves behind are where the body has to carry on from.
///
/// Resuming at the *last* block appended to `main` is not the same thing: a
/// validated declaration appends its failure block, which ends in a `throw`,
/// after the block that carries on. `main` then resumed inside code that had
/// already left the function, and a module-level `const` of a decorated
/// interface failed to compile at all: `` `main` was terminated before its
/// body``. The `async main` shape was worse, because it appended a fresh entry
/// block and orphaned the declarations, which is invalid IR for *any* top-level
/// declaration, decorated or not.
#[test]
fn a_top_level_declaration_is_carried_into_main() {
    for (name, source) in [
        (
            "global_validated_sync_main",
            r#"
            interface Counter { @min(1) total: i32; }
            const counter: Counter = { total: 5 };
            const main = (): void => { console.log(counter.total); };
        "#,
        ),
        (
            "global_validated_async_main",
            r#"
            interface Counter { @min(1) total: i32; }
            const counter: Counter = { total: 5 };
            async function main(): Promise<void> { console.log(counter.total); }
        "#,
        ),
        (
            "global_plain_async_main",
            r#"
            const total: i32 = 5;
            async function main(): Promise<void> { console.log(total); }
        "#,
        ),
    ] {
        let tokens = Token::lexer(source).filter_map(Result::ok).collect();
        let program = Parser::new(tokens).parse_program().unwrap();
        let output = std::env::temp_dir().join(format!("tyrus-{name}-{}", std::process::id()));
        compile(&program, name, output.to_str().unwrap(), false)
            .unwrap_or_else(|error| panic!("`{name}` did not compile: {error}"));
        std::fs::remove_file(output.with_extension("ll")).unwrap();
    }
}

#[test]
fn emits_runtime_validator_check_for_port_decorator() {
    let source = r#"
        const bind = (@port() p: i32): void => {
            console.log(p);
        };

        const main = (): void => {
            const requested: i32 = 70000;
            bind(requested);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-validator-port-{}", std::process::id()));
    compile(&program, "validator_port", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("validator.port"));
    assert!(ir.contains(
        "tyrus validation error: `@port()` failed for `p`: value must be a registered port between 1024 and 49151"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_extended_numeric_decorators() {
    let source = r#"
        interface NumericInput {
            @equal(42)
            answer: i32;

            @equal(true)
            active: boolean;

            @notEqual(false)
            enabled: boolean;

            @powerOfTwo()
            capacity: u64;

            @safeInteger()
            ratio: f64;
        }

        const main = (): void => {
            const answer: i32 = 42;
            const active: boolean = true;
            const enabled: boolean = true;
            const capacity: u64 = 64;
            const ratio: f64 = 42.0;
            const input: NumericInput = {
                answer: answer,
                active: active,
                enabled: enabled,
                capacity: capacity,
                ratio: ratio,
            };
            console.log(input.answer);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-validator-extended-numeric-{}",
        std::process::id()
    ));
    compile(
        &program,
        "validator_extended_numeric",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("validator.equal"));
    assert!(ir.contains("validator.bool"));
    assert!(ir.contains("validator.power_of_two"));
    assert!(ir.contains("validator.safe_integer"));
    assert!(ir.contains(
        "tyrus validation error: `@equal(42)` failed for `answer`: value must be equal to 42"
    ));
    assert!(ir.contains(
        "tyrus validation error: `@notEqual(false)` failed for `enabled`: value must be different from false"
    ));
    assert!(ir.contains(
        "tyrus validation error: `@powerOfTwo()` failed for `capacity`: value must be a power of two"
    ));
    assert!(ir.contains(
        "tyrus validation error: `@safeInteger()` failed for `ratio`: value must be a safe integer"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn validator_failure_throws_structured_validation_error() {
    let source = r#"
        const check = (@min(5) n: i32): void => {
            console.log(n);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-validator-throw-{}", std::process::id()));
    compile(&program, "validator_throw", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("validator.failure"),
        "expected a validator failure block"
    );
    assert!(
        ir.contains("validation.error.issues") && ir.contains("throw.longjmp"),
        "validator failure should throw a structured ValidationError, got:\n{ir}"
    );
    assert!(ir.contains("tyrus_validation_issue_add"));
    assert!(ir.contains("tyrus_validation_issues_count"));
    assert!(!ir.contains("call void @tyrus_panic_validation"));
    let failure_section = ir.split("validator.failure").nth(1).unwrap_or("");
    let next_block = failure_section
        .split("\n\n")
        .next()
        .unwrap_or(failure_section);
    assert!(
        !next_block.contains("@puts"),
        "validator failure must not print via puts (stdout)"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn caught_validation_error_releases_aggregated_issues() {
    let source = r#"
        const check = (@min(5) n: i32): void => { console.log(n); };
        const read = (): i32 => 1;
        const main = (): void => {
            try { check(read()); }
            catch (error: ValidationError) { console.log(error.issues.length); return; }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-validator-cleanup-{}", std::process::id()));
    compile(
        &program,
        "validator_cleanup",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("call void @tyrus_validation_issues_free"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn validation_failure_releases_owned_temporaries_before_longjmp() {
    let source = r#"
        interface Input { @minLength(3) name: string; }
        const read = (): string => "x";
        const check = (@minLength(3) name: string): void => { console.log(name); };
        const main = (): void => {
            try { const input: Input = { name: read() }; console.log(input.name); }
            catch (_error: ValidationError) {}
            try { check(read()); }
            catch (_error: ValidationError) {}
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-validator-failure-cleanup-{}",
        std::process::id()
    ));
    compile(
        &program,
        "validator_failure_cleanup",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let failure_blocks = ir
        .split("\n\n")
        .filter(|block| block.starts_with("validation.collection.failure"))
        .collect::<Vec<_>>();
    assert!(
        failure_blocks.iter().any(|block| {
            block.contains("call void @free(")
                || block.contains("call void @tyrus_string_release_buffer(")
        }) && ir
            .matches("call void @tyrus_string_release_buffer(")
            .count()
            >= 4,
        "object and parameter validation failures must release their owned temporaries:\n{ir}"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn optional_argument_box_is_released_when_validation_rejects_before_the_call() {
    let ir = compile_to_ir(
        r#"
            const read = (): i32 => 1;
            const check = (@min(5) value?: i32): void => { console.log(value ?? 0); };
            const main = (): void => {
                try { check(read()); }
                catch (_error: ValidationError) {}
            };
        "#,
        "optional-argument-validation-cleanup",
    );
    let failure_blocks = ir
        .split("\n\n")
        .filter(|block| block.starts_with("validation.collection.failure"))
        .collect::<Vec<_>>();
    assert!(
        failure_blocks
            .iter()
            .any(|block| block.contains("call void @free(")),
        "pre-call validation failure must release the caller-owned optional box:\n{ir}"
    );
}

#[test]
fn returning_validation_issues_clones_before_releasing_the_catch_binding() {
    let source = r#"
        const check = (@min(5) n: i32): void => { console.log(n); };
        const collect = (): readonly ValidationIssue[] => {
            try { check(1); }
            catch (error: ValidationError) { return error.issues; }
            return [];
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-validator-return-cleanup-{}",
        std::process::id()
    ));
    compile(
        &program,
        "validator_return_cleanup",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let clone_at = ir
        .find("call i32 @tyrus_array_clone_owned")
        .expect("the returned issue array should be deeply cloned");
    let free_at = ir
        .find("call void @tyrus_validation_issues_free")
        .expect("the original caught issue array should be released");
    assert!(
        clone_at < free_at,
        "the return clone must complete before catch cleanup releases its source:\n{ir}"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn validation_error_cleanup_covers_return_break_and_continue() {
    let source = r#"
        const check = (@min(5) n: i32): void => { console.log(n); };
        const read = (): i32 => 1;
        const returnFromCatch = (): void => {
            try { check(read()); }
            catch (error: ValidationError) { console.log(error.message); return; }
        };
        const breakFromCatch = (): void => {
            while (true) {
                try { check(read()); }
                catch (error: ValidationError) { console.log(error.message); break; }
            }
        };
        const continueFromCatch = (): void => {
            let running: boolean = true;
            while (running) {
                running = false;
                try { check(read()); }
                catch (error: ValidationError) { console.log(error.message); continue; }
            }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-validator-cleanup-flow-{}",
        std::process::id()
    ));
    compile(
        &program,
        "validator_cleanup_flow",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.matches("call void @tyrus_validation_issues_free")
            .count()
            >= 3
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn rethrow_transfers_validation_issue_ownership_to_outer_catch() {
    let source = r#"
        const check = (@min(5) n: i32): void => { console.log(n); };
        const read = (): i32 => 1;
        const main = (): void => {
            try {
                try { check(read()); }
                catch (error: ValidationError) { throw error; }
            } catch (error: ValidationError) {
                console.log(error.issues.length);
            }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-validator-rethrow-{}", std::process::id()));
    compile(
        &program,
        "validator_rethrow",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert_eq!(
        ir.matches("call void @tyrus_validation_issues_free")
            .count(),
        1
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_string_decorators() {
    let source = r#"
        interface SignupInput {
            @minLength(3)
            name: string;

            @email()
            email: string;

            @cpf()
            cpf: string;

            @cnpj()
            cnpj: string;
        }

        const main = (): void => {
            const name: string = "Ada";
            const email: string = "ada@example.com";
            const cpf: string = "123.456.789-09";
            const cnpj: string = "AB.CDE.F12/3456-80";
            const input: SignupInput = {
                name: name,
                email: email,
                cpf: cpf,
                cnpj: cnpj,
            };
            console.log(input.name);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-validator-string-{}", std::process::id()));
    compile(
        &program,
        "validator_string",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        !ir.contains("tyrus_string_len"),
        "`@minLength` should read the count from the value:\n{ir}"
    );
    assert!(ir.contains("tyrus_string_is_email"));
    assert!(ir.contains("tyrus_string_is_cpf"));
    assert!(ir.contains("tyrus_string_is_cnpj"));
    assert!(ir.contains(
        "tyrus validation error: `@minLength(3)` failed for `name`: value must contain at least 3 characters"
    ));
    assert!(ir.contains(
        "tyrus validation error: `@email()` failed for `email`: value must be a valid e-mail address"
    ));
    assert!(ir.contains(
        "tyrus validation error: `@cpf()` failed for `cpf`: value must be a valid Brazilian CPF"
    ));
    assert!(ir.contains(
        "tyrus validation error: `@cnpj()` failed for `cnpj`: value must be a valid Brazilian CNPJ"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_regex_decorator() {
    let source = r#"
        interface RouteInput {
            @regex(/^[a-z0-9-]+$/i)
            slug: string;
        }

        const main = (): void => {
            const slug: string = "release-2026";
            const input: RouteInput = {
                slug: slug,
            };
            console.log(input.slug);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-validator-regex-{}", std::process::id()));
    compile(&program, "validator_regex", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_string_matches_regex"));
    assert!(ir.contains("validator.regex"));
    assert!(ir.contains("(?i)^[a-z0-9-]+$"));
    assert!(ir.contains(
        "tyrus validation error: `@regex(/^[a-z0-9-]+$/i)` failed for `slug`: value must match /^[a-z0-9-]+$/i"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_array_decorators() {
    let source = r#"
        interface BatchInput {
            @minItems(2)
            tags: string[];

            @notEmptyItems()
            ids: i32[];
        }

        const main = (): void => {
            const tags: string[] = ["rust", "typescript"];
            const ids: i32[] = [1];
            const input: BatchInput = {
                tags: tags,
                ids: ids,
            };
            console.log(input.tags.length);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-validator-array-{}", std::process::id()));
    compile(&program, "validator_array", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("validator.array_len"));
    assert!(ir.contains(
        "tyrus validation error: `@minItems(2)` failed for `tags`: array must contain at least 2 items"
    ));
    assert!(ir.contains(
        "tyrus validation error: `@notEmptyItems()` failed for `ids`: array must not be empty"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_membership_decorators() {
    let source = r#"
        enum Role: string {
            Admin = "admin",
            User = "user",
        }

        const allowedRoles: Role[] = [Role.Admin, Role.User];

        interface AccessInput {
            @in(allowedRoles)
            role: Role;

            @notIn([0, -1])
            status: i32;

            @in([true])
            active: boolean;
        }

        const main = (): void => {
            const role: Role = Role.Admin;
            const status: i32 = 1;
            const active: boolean = true;
            const input: AccessInput = {
                role: role,
                status: status,
                active: active,
            };
            console.log(input.role);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-validator-membership-{}", std::process::id()));
    compile(
        &program,
        "validator_membership",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The string arm compares through the representation's equality helper
    // rather than naming `strcmp` inline. The name moved with it; what the test
    // is pinning is that the string candidate is compared at all.
    assert!(ir.contains("validator.in_string"));
    assert!(ir.contains("validator.in_integer"));
    assert!(ir.contains("validator.in_bool"));
    assert!(ir.contains(
        "tyrus validation error: `@in([\\22admin\\22, \\22user\\22])` failed for `role`: value must be one of [\\22admin\\22, \\22user\\22]"
    ));
    assert!(ir.contains(
        "tyrus validation error: `@notIn([0, -1])` failed for `status`: value must not be one of [0, -1]"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_unique_array_decorator() {
    let source = r#"
        interface BatchInput {
            @unique()
            tags: string[];

            @unique()
            ids: i32[];
        }

        const main = (): void => {
            const tags: string[] = ["rust", "typescript"];
            const ids: i32[] = [1, 2];
            const input: BatchInput = {
                tags: tags,
                ids: ids,
            };
            console.log(input.tags.length);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-validator-unique-{}", std::process::id()));
    compile(
        &program,
        "validator_unique",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("tyrus_array_unique"));
    assert!(ir.contains("validator.unique"));
    assert!(ir.contains(
        "tyrus validation error: `@unique()` failed for `tags`: array items must be unique"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_unique_object_array_decorator() {
    let source = r#"
        interface Point {
            x: i32;
            y: i32;
        }

        interface ShapeInput {
            @unique()
            points: Point[];
        }

        const main = (): void => {
            const first: Point = { x: 1, y: 2 };
            const second: Point = { x: 3, y: 4 };
            const points: Point[] = [first, second];
            const input: ShapeInput = { points: points };
            console.log(input.points.length);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-validator-unique-object-{}",
        std::process::id()
    ));
    compile(
        &program,
        "validator_unique_object",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("validator.unique.outer"));
    assert!(ir.contains("validator.unique_eq_field"));
    assert!(!ir.contains("call i64 @tyrus_array_unique"));
    assert!(ir.contains(
        "tyrus validation error: `@unique()` failed for `points`: array items must be unique"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_unique_tuple_array_decorator() {
    let source = r#"
        interface GridInput {
            @unique()
            cells: [i32, i32][];
        }

        const main = (): void => {
            const first: [i32, i32] = [1, 2];
            const second: [i32, i32] = [3, 4];
            const cells: [i32, i32][] = [first, second];
            const input: GridInput = { cells: cells };
            console.log(input.cells.length);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-validator-unique-tuple-{}",
        std::process::id()
    ));
    compile(
        &program,
        "validator_unique_tuple",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("validator.unique.outer"));
    assert!(ir.contains("validator.unique_tuple_left"));
    assert!(!ir.contains("call i64 @tyrus_array_unique"));
    assert!(ir.contains(
        "tyrus validation error: `@unique()` failed for `cells`: array items must be unique"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_validator_check_for_optional_presence_decorators() {
    let source = r#"
        interface SessionInput {
            @notNull()
            token: string?;
        }

        const main = (): void => {
            const token: string? = "abc";
            const input: SessionInput = {
                token: token,
            };
            console.log(input.token);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-validator-presence-{}", std::process::id()));
    compile(
        &program,
        "validator_presence",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("validator.required"));
    assert!(ir.contains(
        "tyrus validation error: `@notNull()` failed for `token`: value must not be null"
    ));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_overflow_check_for_add_in_debug() {
    let source = r#"
        const main = (): void => {
            const x: i32 = 2147483647 + 1;
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-overflow-add-{}", std::process::id()));
    compile(&program, "overflow_add", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("overflow.error"),
        "expected overflow check for `+` in debug mode"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_overflow_check_for_sub_in_debug() {
    let source = r#"
        const main = (): void => {
            const x: i32 = -2147483648 - 1;
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-overflow-sub-{}", std::process::id()));
    compile(&program, "overflow_sub", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("overflow.error"),
        "expected overflow check for `-` in debug mode"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_narrowing_cast_range_check_in_debug() {
    let source = r#"
        const take_i32 = (x: i32): void => {};
        const main = (): void => {
            const x: i64 = 1000;
            take_i32(x);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-narrow-cast-{}", std::process::id()));
    compile(&program, "narrow_cast", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("cast.range.error"),
        "expected range check for narrowing cast in debug mode"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn keeps_overflow_and_range_checks_in_release() {
    // These checks used to be skipped when optimizing, so `i32.MAX + 1` aborted
    // under test and silently produced `i32.MIN` in production, and
    // `u64.MAX as u32` aborted under test and silently produced `4294967295`.
    // A debug run then said nothing about the program that ships. Both profiles
    // now emit the same checks; `as T?` remains the way to recover from a value
    // that does not fit, instead of losing it.
    let source = r#"
        const main = (): void => {
            const x: i32 = 2147483647 + 1;
            const y: u32 = u64.MAX as u32;
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-overflow-release-{}", std::process::id()));
    compile(&program, "overflow_release", output.to_str().unwrap(), true).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("overflow.error"),
        "release must keep the signed overflow check"
    );
    assert!(
        ir.contains("cast.range.error"),
        "release must keep the narrowing cast range check"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_destructured_array_parameter() {
    let source = r#"
        const sumPair = ([a, b]: i32[]): i32 => a + b;
        const main = (): void => {
            console.log(sumPair([3, 7]));
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-destructure-arr-{}", std::process::id()));
    compile(&program, "destructure_arr", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("sumPair"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_destructured_object_parameter() {
    let source = r#"
        interface Point { x: i32; y: i32; }

        const getX = ({x}: Point): i32 => x;
        const main = (): void => {
            console.log(getX({ x: 42, y: 0 }));
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-destructure-obj-{}", std::process::id()));
    compile(&program, "destructure_obj", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("getX"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_for_of_loop_over_array() {
    let source = r#"
        const main = (): void => {
            const values: i32[] = [1, 2, 3];
            let total: i32 = 0;
            for (const value of values) {
                total += value;
            }
            console.log(total);
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-for-of-{}", std::process::id()));
    compile(&program, "for_of", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("forof.cond"));
    assert!(ir.contains("forof.body"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_typeof_as_string_constant() {
    let source = r#"
        const main = (): void => {
            const t: string = typeof 42;
            console.log(t);
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-typeof-{}", std::process::id()));
    compile(&program, "typeof_example", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("i32"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_tagged_union_struct_type() {
    let source = r#"
        const main = (): void => {
            const val: string | i32 = 42;
            console.log(val);
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-union-struct-{}", std::process::id()));
    compile(&program, "union_example", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("{ i8, [2 x i64] }"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_typeof_on_union_var() {
    let source = r#"
        const main = (): void => {
            const val: string | i32 = 42;
            const t: string = typeof val;
            console.log(t);
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-union-typeof-{}", std::process::id()));
    compile(&program, "union_typeof", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    // Since typeof val has a known concrete type (i32), it should
    // resolve at compile time to the global constant "i32".
    assert!(ir.contains(r#"c"i32""#));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_runtime_narrowing_with_typeof() {
    let source = r#"
        const main = (): void => {
            const val: string | i32 = "hello";
            if (typeof val === "string") {
                console.log("str", val);
            } else if (typeof val === "i32") {
                console.log("num", val);
            }
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-union-narrow-{}", std::process::id()));
    compile(&program, "union_narrow", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("call i32 @memcmp"));
    assert!(ir.contains("then:"));
    assert!(ir.contains("merge:"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn emits_wide_numeric_union_payload_without_truncating_storage() {
    let source = r#"
        const main = (): void => {
            const val: string | u128 = u128.MAX;
            if (typeof val === "u128") {
                console.log(val);
            }
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-union-u128-{}", std::process::id()));
    compile(&program, "union_u128", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    // Sixteen bytes of payload, in an element wide enough to carry `u128`'s
    // own alignment: a bag of `i64` is only 8-aligned, and storing a 16-aligned
    // value through it reads back as garbage rather than failing.
    assert!(ir.contains("{ i8, [1 x i128] }"));
    assert!(ir.contains(r#"c"u128""#));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn persists_a_copy_union_binding_across_another_await() {
    let source = r#"
        async function source(): Promise<boolean | i32> { return 42; }
        async function pause(): Promise<void> {}
        async function main(): Promise<void> {
            const result: boolean | i32 = await source();
            await pause();
            if (typeof result === "boolean") {
                console.log(result);
            } else {
                console.log(result + 1);
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-copy-union-local-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_copy_union_local",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.frame.local.result"));
    assert!(ir.contains("async.state.2"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn try_catch_emits_setjmp_and_context() {
    let source = r#"
        const main = (): void => {
            try {
                throw "something went wrong";
            } catch (e: string) {
                console.log(e);
            }
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-try-catch-{}", std::process::id()));
    compile(&program, "try_catch", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("_setjmp"), "expected _setjmp call in IR");
    assert!(
        ir.contains("tyrus.catch.top"),
        "expected TLS catch context in IR"
    );
    assert!(ir.contains("try.catch.body"), "expected catch body block");
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn try_catch_finally_emits_after_block() {
    let source = r#"
        const main = (): void => {
            try {
                throw "err";
            } catch (e: string) {
                console.log(e);
            } finally {
                console.log("cleanup");
            }
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-try-finally-{}", std::process::id()));
    compile(&program, "try_finally", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("try.after"), "expected after block in IR");
    assert!(ir.contains("try.merge"), "expected merge block in IR");
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn finally_runs_for_early_return_and_rethrow_paths() {
    let source = r#"
        const finishEarly = (): i32 => {
            try {
                return 42;
            } catch (error: string) {
                return 0;
            } finally {
                console.log("return cleanup");
            }
        };

        const rethrow = (): void => {
            try {
                throw "inner";
            } catch (error: string) {
                throw error;
            } finally {
                console.log("throw cleanup");
            }
        };
    "#;
    let tokens: Vec<Token> = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-try-finally-control-flow-{}",
        std::process::id()
    ));
    compile(
        &program,
        "try_finally_control_flow",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(&output.with_extension("ll")).unwrap();
    assert!(ir.contains("return cleanup"));
    assert!(ir.contains("throw cleanup"));
    assert!(ir.contains("throw.longjmp"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn user_main_with_arithmetic_and_for_of_emits_valid_ir() {
    // Regression: a user-defined `main` (the program entry point) containing an
    // overflow-checked `+` and a `for...of` loop must produce valid LLVM IR.
    // Previously trailing emission landed after a terminator, failing the
    // module verifier.
    let source = r#"
        const main = (): void => {
            let total: i32 = 5;
            total = total + 10;
            console.log(total);
            const items: i32[] = [1, 2, 3];
            for (const n of items) {
                console.log(n);
            }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-user-main-{}", std::process::id()));
    // `compile` runs `module.verify()`, so a malformed function fails here.
    compile(&program, "user_main", output.to_str().unwrap(), false).unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
}

#[test]
fn explicit_main_call_is_rejected_cleanly() {
    // A program that defines `main` and also calls it has top-level code after
    // the entry point; reject it with a clear diagnostic instead of emitting
    // invalid IR.
    let source = r#"
        const main = (): void => {
            console.log(1);
        };
        main();
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-main-call-{}", std::process::id()));
    let error = compile(&program, "main_call", output.to_str().unwrap(), false)
        .expect_err("calling an explicit `main` should be rejected");
    assert!(
        error.contains("runs automatically"),
        "expected a guiding diagnostic, got: {error}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
}

fn env_schema_for_ir(env_source: &str) -> tyrus_core::env::EnvSchema {
    let (vars, diagnostics) = tyrus_core::env::parse_env_source(env_source);
    assert!(
        diagnostics.is_empty(),
        "invalid env fixture: {diagnostics:?}"
    );
    tyrus_core::env::EnvSchema {
        env_file: ".env".to_string(),
        file_path: std::path::PathBuf::from(".env"),
        source: env_source.to_string(),
        vars,
    }
}

fn compile_with_env_to_ir(name: &str, env_source: &str, source: &str) -> String {
    let schema = env_schema_for_ir(env_source);
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-{name}-{}", std::process::id()));
    compile_with_env(
        &program,
        name,
        output.to_str().unwrap(),
        false,
        Some(&schema),
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    std::fs::remove_file(ir_path).unwrap();
    ir
}

#[test]
fn env_startup_runs_before_user_code_in_generated_main() {
    let ir = compile_with_env_to_ir(
        "env_startup",
        "@type(u32)\n@min(1024)\nPORT=3000\nTYRUS_ENV=development\n",
        r#"
            const port: u32 = process.env.PORT;
            console.log(port);
        "#,
    );
    let init = ir.find("call void @tyrus_env_init").expect("env init call");
    let require = ir
        .find("call void @tyrus_env_require")
        .expect("env require call");
    let user_read = ir
        .find("call i64 @tyrus_env_get_u64")
        .expect("typed getter");
    assert!(init < require);
    assert!(require < user_read);
    // The extra `@min` decorator validates through the shared panic path.
    assert!(ir.contains("tyrus_panic_validation"));
    // Both declared variables are required at startup.
    assert_eq!(ir.matches("call void @tyrus_env_require").count(), 2);
}

#[test]
fn env_startup_releases_owned_strings_used_only_for_validation() {
    let ir = compile_with_env_to_ir(
        "env_string_cleanup",
        "@type(string)\n@minLength(1)\nTYRUS_ENV=development\n",
        "console.log(\"ready\");",
    );
    let getter = ir
        .find("call { ptr, i64 } @tyrus_env_get_str")
        .expect("string getter");
    let release = ir[getter..]
        .find("@tyrus_string_release_buffer")
        .expect("validation string release");
    assert!(release > 0);
}

#[test]
fn env_startup_runs_inside_an_explicit_main() {
    let ir = compile_with_env_to_ir(
        "env_explicit_main",
        "@type(boolean)\nDEBUG=true\n",
        r#"
            const main = (): void => {
                const debug: boolean = process.env.DEBUG;
                console.log(debug);
            };
        "#,
    );
    assert!(ir.contains("call void @tyrus_env_init"));
    assert!(ir.contains("call void @tyrus_env_require"));
    assert!(ir.contains("call i1 @tyrus_env_get_bool"));
}

#[test]
fn sealed_env_startup_uses_binary_relative_runtime_loader() {
    let schema = env_schema_for_ir("@type(u32)\nPORT=3000\n");
    let tokens = tyrus_core::lexer::lex(
        r#"
            const port: u32 = process.env.PORT;
            console.log(port);
        "#,
    )
    .unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-env-sealed-{}", std::process::id()));
    compile_with_env_options(
        &program,
        "sealed-app",
        output.to_str().unwrap(),
        false,
        Some(&schema),
        Some(&SealedEnvMetadata {
            project_name: "sealed-app".to_string(),
            fingerprint: "abc123".to_string(),
        }),
    )
    .unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    std::fs::remove_file(ir_path).unwrap();
    assert!(ir.contains("call void @tyrus_env_init_sealed"));
    assert!(ir.contains("sealed-app"));
    assert!(ir.contains("abc123"));
    assert!(!ir.contains("call void @tyrus_env_init("));
}

#[test]
fn env_destructuring_reads_each_variable_through_getters() {
    let ir = compile_with_env_to_ir(
        "env_destructure",
        "@type(u32)\nPORT=3000\nHOST=localhost\n",
        r#"
            const { PORT, HOST } = process.env;
            console.log(HOST);
            console.log(PORT);
        "#,
    );
    assert!(ir.contains("call i64 @tyrus_env_get_u64"));
    assert!(ir.contains("call { ptr, i64 } @tyrus_env_get_str"));
}

#[test]
fn pipeline_desugars_to_nested_calls() {
    let source = r#"
        const double = (n: i64): i64 => n * 2;
        const main = (): void => {
            const value: i64 = 5 |> double |> double;
            console.log(value);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-pipe-{}", std::process::id()));
    compile(&program, "pipe", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // `5 |> double |> double` lowers to two calls to `double`.
    assert_eq!(ir.matches("call i64 @double").count(), 2);
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn topic_pipeline_lowers_to_explicit_topic_expression() {
    let source = r#"
        const add = (a: i64, b: i64): i64 => a + b;
        const main = (): void => {
            const value: i64 = 5 |> add(10, %) |> add(%, 2);
            console.log(value);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-topic-pipe-{}", std::process::id()));
    compile(&program, "topic_pipe", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert_eq!(ir.matches("call i64 @add").count(), 2);
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn cli_prompts_lower_to_runtime_calls() {
    // The module loader rewrites imported names to their `__tyrus_cli_*` targets;
    // the IR test invokes the targets directly (as the fs/http tests do).
    let source = r#"
        const main = (): void => {
            const name: string = __tyrus_cli_input({ message: "Name?", default: "app" });
            const secret: string = __tyrus_cli_password({ message: "Token?", confirm: true });
            const git: boolean = __tyrus_cli_confirm({ message: "Init git?", default: true });
            const target: string = __tyrus_cli_select({ message: "Target?", choices: ["script", "cli"] });
            const features: string[] = __tyrus_cli_multiselect({ message: "Features?", choices: ["a", "b"] });
            const ratio: f64 = __tyrus_cli_number({ message: "Ratio?", min: 1.0, max: 65535.0 });
            const port: i64 = __tyrus_cli_integer({ message: "Port?", default: 3000, min: 1, max: 65535 });
            console.log(name);
            console.log(secret);
            console.log(target);
            console.log(git);
            console.log(features[0]);
            console.log(ratio > 0.0);
            console.log(port);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-cli-{}", std::process::id()));
    compile(&program, "cli", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("call { ptr, i64 } @__tyrus_cli_input"));
    assert!(ir.contains("call { ptr, i64 } @__tyrus_cli_password"));
    assert!(ir.contains("call i1 @__tyrus_cli_confirm"));
    assert!(ir.contains("call { ptr, i64 } @__tyrus_cli_select"));
    // multiselect returns via a void call taking an out-parameter.
    assert!(ir.contains("call void @__tyrus_cli_multiselect"));
    assert!(ir.contains("call double @__tyrus_cli_number"));
    assert!(ir.contains("call i64 @__tyrus_cli_integer"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn style_text_lowers_to_tyrus_style_with_compile_time_ansi() {
    let source = r#"
        import { styleText } from "tyrus:utils";
        const main = (): void => {
            console.log(styleText(["bold", "red"], "hi"));
            console.log(styleText.green("ok"));
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-styletext-{}", std::process::id()));
    compile(&program, "styletext", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // Two styleText uses -> two tyrus_style calls.
    assert_eq!(ir.matches("call { ptr, i64 } @tyrus_style").count(), 2);
    // The ANSI open sequences are baked in as constants (bold+red = 1m;31m).
    assert!(ir.contains("1B") || ir.contains("\\1B") || ir.contains("[1m"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn figlet_lowers_to_runtime_call_with_compile_time_font() {
    let source = r#"
        import { figlet } from "tyrus:utils";
        const main = (): void => {
            console.log(figlet("HELLO"));
            console.log(figlet("HELLO", "slant"));
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-figlet-{}", std::process::id()));
    compile(&program, "figlet", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert_eq!(ir.matches("call { ptr, i64 } @tyrus_figlet").count(), 2);
    assert!(ir.contains("standard"));
    assert!(ir.contains("slant"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn lowers_optional_field_access_to_a_null_guarded_read() {
    // `?.field` used to be dropped by the parser, so `name?.length` compiled to
    // `name` and printed the string. It must branch on the receiver instead.
    let source = r#"
        const name: string? = "abc";
        const size: usize? = name?.length;
        console.log(size ?? 0);
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-opt-field-{}", std::process::id()));
    compile(&program, "opt_field", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("optional.field.is_null"));
    assert!(ir.contains("optional.field.absent"));
    assert!(ir.contains("optional.field.present"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn terminates_the_outer_merge_block_of_a_top_level_else_if() {
    // The inner `if` appends its blocks after the outer merge block, so closing
    // the last appended block instead of the builder's block left `%merge`
    // without a terminator and produced invalid IR.
    let source = r#"
        const value: i32 = 5;
        if (value > 10) {
            console.log("high");
        } else if (value > 3) {
            console.log("medium");
        } else {
            console.log("low");
        }
        console.log("done");
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-else-if-{}", std::process::id()));
    compile(&program, "else_if", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("ret i32 0"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn infers_an_omitted_return_type_from_the_function_body() {
    // The checker accepts an omitted return annotation without rewriting the
    // AST, so `Type::Infer` used to reach `llvm_type` and abort codegen.
    let source = r#"
        interface Point {
            x: i32;
        }
        function add(left: i32, right: i32) {
            return left + right;
        }
        function sign(value: i32) {
            if (value > 0) {
                return 1;
            }
            return -1;
        }
        function announce(message: string) {
            console.log(message);
        }
        function widen(value: i32) {
            return annotated(value);
        }
        function annotated(value: i32): i64 {
            return 7;
        }
        function origin() {
            const point: Point = { x: 7 };
            return point;
        }
        console.log(add(2, 3));
        console.log(sign(5));
        announce("ok");
        console.log(widen(1));
        console.log(origin().x);
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-inferred-ret-{}", std::process::id()));
    compile(&program, "inferred_ret", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The value-returning functions keep their inferred width; the one that only
    // logs stays `void`, because no `return` carries a value.
    assert!(ir.contains("define i32 @add"));
    assert!(ir.contains("define i32 @sign"));
    assert!(ir.contains("define void @announce"));
    // `widen` is declared before the annotated function it calls, so its return
    // type is only known once `annotated` has been forward-declared.
    assert!(ir.contains("define i64 @widen"));
    // An annotated local carries the interface type out through the `return`.
    assert!(ir.contains("define %Point @origin") || ir.contains("@origin"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn infers_a_return_type_that_depends_on_a_later_inferred_function() {
    // `outer` cannot be resolved until `inner` is, and `inner` is declared after
    // it, so the forward-declaration pass has to iterate to a fixed point.
    let source = r#"
        function outer(value: i32) {
            return inner(value);
        }
        function inner(value: i32) {
            return value * 2;
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-chained-ret-{}", std::process::id()));
    compile(&program, "chained_ret", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("define i32 @outer"));
    assert!(ir.contains("define i32 @inner"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn lowers_a_never_returning_function_to_a_void_signature() {
    let source = r#"
        function fail(message: string): never {
            throw message;
        }
        console.log("ok");
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-never-fn-{}", std::process::id()));
    compile(&program, "never_fn", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("define void @fail"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn switch_coerces_case_literals_to_the_subject_width() {
    // A wider subject with narrow integer-literal cases used to emit
    // `icmp eq i64 ..., i32 ...`, which is invalid IR. The labels must be
    // widened to the subject type first. Constant labels now reach the jump
    // table instead of the comparison chain, so the widening shows up on the
    // `switch` operands, the same requirement, checked where it now lives.
    let source = r#"
        const value: i64 = 2;
        switch (value) {
            case 1: { console.log("one"); }
            case 2: { console.log("two"); }
            default: { console.log("other"); }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-switch-i64-{}", std::process::id()));
    compile(&program, "switch_i64", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("switch i64"));
    assert!(ir.contains("i64 1, label"));
    assert!(ir.contains("i64 2, label"));
    assert!(!ir.contains("i32 1, label"));
    assert!(!ir.contains("i32 2, label"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn a_switch_over_constant_labels_becomes_a_jump_table() {
    // The comparison chain costs one `icmp` per case that misses, so the last
    // case of an N-case switch pays N comparisons. A `switch` instruction costs
    // the same no matter which label matches.
    let source = r#"
        function classify(n: i32): i32 {
            switch (n) {
                case 0: return 10;
                case 1: return 20;
                case 2: return 30;
                default: return 0;
            }
        }
        console.log(classify(1));
    "#;
    let ir = compile_to_ir(source, "switch-jump-table");
    assert!(ir.contains("switch i32"));
    assert!(!ir.contains("switch.cmp"));
    assert!(ir.contains("i32 0, label"));
    assert!(ir.contains("i32 1, label"));
    assert!(ir.contains("i32 2, label"));
}

#[test]
fn a_switch_over_enum_members_becomes_a_jump_table() {
    // An enum member is an ordinal fixed at compile time, so it is a label the
    // jump table can take even though it is not written as a literal.
    let source = r#"
        enum Color { Red, Green, Blue }
        function name(c: Color): i32 {
            switch (c) {
                case Color.Red: return 1;
                case Color.Green: return 2;
                case Color.Blue: return 3;
            }
            return 0;
        }
        console.log(name(Color.Green));
    "#;
    let ir = compile_to_ir(source, "switch-jump-table-enum");
    assert!(ir.contains("switch i32"));
    assert!(!ir.contains("switch.cmp"));
}

#[test]
fn a_switch_with_a_duplicate_label_stays_on_the_comparison_chain() {
    // LLVM rejects a `switch` carrying the same label twice. The chain gives a
    // duplicate the reachable meaning (the first arm wins) so it is the
    // correct fallback rather than an error.
    let source = r#"
        function classify(n: i32): i32 {
            switch (n) {
                case 1: return 10;
                case 1: return 20;
                default: return 0;
            }
        }
        console.log(classify(1));
    "#;
    let ir = compile_to_ir(source, "switch-duplicate-label");
    assert!(!ir.contains("switch i32"));
    assert!(ir.contains("switch.cmp"));
}

#[test]
fn a_string_switch_is_unaffected_by_the_jump_table() {
    // Text has no ordinal to switch on; the chain of comparisons is the only
    // form available and must survive untouched.
    let source = r#"
        function classify(s: string): i32 {
            switch (s) {
                case "a": return 1;
                case "b": return 2;
                default: return 0;
            }
        }
        console.log(classify("b"));
    "#;
    let ir = compile_to_ir(source, "switch-string");
    assert!(ir.contains("switch.next"));
    assert!(!ir.contains("switch i32"));
}

#[test]
fn a_ternary_over_scalar_operands_becomes_a_select() {
    // Three basic blocks and a phi collapse into one instruction, which the
    // backend lowers to a conditional move: nothing left to mispredict.
    let source = r#"
        function pick(a: i32, b: i32): i32 {
            return a > b ? a : b;
        }
        console.log(pick(7, 4));
    "#;
    let ir = compile_to_ir(source, "ternary-select");
    assert!(ir.contains("tern.select"));
    assert!(!ir.contains("tern.then"));
    assert!(!ir.contains("tern.phi"));
}

#[test]
fn a_ternary_widens_a_bare_literal_arm_to_the_other_arms_width() {
    // An integer literal with nothing to pin it down is emitted as `i32`, so
    // this used to build a `phi i32` fed by an `i64`, invalid IR, and a
    // compile error on a program that is perfectly well typed. The literal is
    // the arm with no width of its own, so it is the one that moves.
    let source = r#"
        function clamp(n: i64): i64 {
            return n > 3 ? 0 : n;
        }
        console.log(clamp(7));
    "#;
    let ir = compile_to_ir(source, "ternary-literal-width");
    assert!(ir.contains("i64"));
    assert!(!ir.contains("phi i32"));
    // Both arms qualify as branchless once they agree on a width.
    assert!(ir.contains("tern.select"));
}

#[test]
fn a_ternary_whose_arm_can_abort_keeps_its_branches() {
    // `select` evaluates both arms. The codegen guards `*` with an overflow
    // check that aborts the program, so speculating the multiply would abort on
    // an overflow the branching form never reaches, the arm has to stay behind
    // its branch.
    let source = r#"
        function guarded(a: i32, b: i32): i32 {
            return b === 0 ? 0 : a * b;
        }
        console.log(guarded(6, 7));
    "#;
    let ir = compile_to_ir(source, "ternary-guarded");
    assert!(ir.contains("tern.then"));
    assert!(ir.contains("tern.phi"));
}

#[test]
fn a_ternary_over_strings_keeps_its_branches() {
    // A `select` over two owned strings would move an allocation without
    // anyone deciding which arm owned it, so text stays on the branching form
    // where the existing ownership bookkeeping runs.
    let source = r#"
        function label(n: i32): string {
            const a = "left";
            const b = "right";
            return n > 0 ? a : b;
        }
        console.log(label(1));
    "#;
    let ir = compile_to_ir(source, "ternary-string");
    assert!(ir.contains("tern.then"));
    assert!(ir.contains("tern.phi"));
}

#[test]
fn lowers_multiple_direct_awaits_inside_switch_to_resumable_cases() {
    let source = r#"
        async function main(): Promise<void> {
            if (true) {
                switch (await Promise.resolve<string>("selected")) {
                    case await Promise.resolve<string>("selected"): {
                        await Promise.resolve<void>();
                        await Promise.resolve<void>();
                        break;
                    }
                    default: {
                        await Promise.resolve<void>();
                        break;
                    }
                }
            }
            console.log("done");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-switch-{}", std::process::id()));
    compile(&program, "async_switch", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.switch.case.0"));
    assert!(ir.contains("async.switch.end"));
    assert!(ir.contains("async.frame.local.__tyrus_async_switch_subject_"));
    assert!(ir.contains("async.switch.awaited.selected"));
    assert!(ir.contains("async.switch.context.if.join"));
    assert!(ir.contains("async.await.ready"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn produces_empty_optionals_as_null_pointers() {
    // A bare `return;` in an optional function and an uninitialized optional
    // binding both lower to a null pointer (the runtime shape of absence),
    // guarded on read by the null check that `??` compiles to.
    let source = r#"
        function findValue(found: boolean): i32? {
            if (found) {
                return 7;
            }
            return;
        }
        let pending: i32?;
        console.log(pending ?? 0);
        console.log(findValue(false) ?? -1);
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-empty-opt-{}", std::process::id()));
    compile(&program, "empty_opt", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // `findValue` returns a pointer, and the absent path returns null.
    assert!(ir.contains("ret ptr null"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn lowers_explicit_none_returns_and_initializers_to_empty_optionals() {
    let source = r#"
        function findValue(): i32? {
            return None;
        }
        const absent: i32? = None;
        console.log(absent ?? 0);
        console.log(findValue() ?? -1);
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-explicit-none-{}", std::process::id()));
    compile(&program, "explicit_none", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("@absent = global ptr null")
            && ir.contains("store ptr null, ptr @absent")
            && ir.contains("store ptr null, ptr %owned.return"),
        "explicit `None` was not lowered directly to an empty optional pointer:\n{ir}"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_rest_parameters_to_a_single_array_argument() {
    // Rest parameters used to compile to fragile LLVM varargs (garbage values,
    // and invalid IR for the empty call). They now take a single array
    // parameter, collected at the call site, so the function is not variadic.
    let source = r#"
        function sum(...xs: i32[]): i32 {
            let total: i32 = 0;
            for (const x of xs) {
                total += x;
            }
            return total;
        }
        const values: i32[] = [1, 2, 3];
        console.log(sum(1, 2, 3));
        console.log(sum());
        console.log(sum(...values));
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-rest-{}", std::process::id()));
    compile(&program, "rest_params", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // `sum` takes a single array-struct parameter, not LLVM varargs.
    assert!(ir.contains("define i32 @sum({ ptr, i64, i64 }"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn materializes_a_named_function_passed_as_an_argument() {
    // Passing a named function as a value used to abort codegen (`not in codegen
    // scope`). It now becomes a closure `{ thunk, null }` whose thunk adapts the
    // environment-first closure ABI to the plain function signature.
    let source = r#"
        function apply(f: (i32) => i32, v: i32): i32 {
            return f(v);
        }
        const double = (x: i32): i32 => x * 2;
        console.log(apply(double, 21));
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-fnvalue-{}", std::process::id()));
    compile(&program, "fn_value", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // A forwarding thunk is generated for the named function used as a value.
    assert!(ir.contains("@__tyrus_fnval_double"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn lowers_optional_conditions_and_logical_statements() {
    // An optional used as a condition lowers to a presence check, and a logical
    // expression statement short-circuits for effect without producing a value.
    let source = r#"
        function effect(): void {
            console.log("ran");
        }
        function run(name: string?): void {
            const label: string = name ? name : "anon";
            console.log(label);
            name && effect();
        }
        run("hi");
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-optcond-{}", std::process::id()));
    compile(&program, "opt_cond", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("optional.is_present"));
    assert!(ir.contains("logical.stmt.right"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn lowers_for_of_with_destructuring() {
    // The desugaring binds each element to a synthetic item, then destructures
    // it in the loop body, so both bindings are read inside the loop.
    let source = r#"
        const pairs: [i32, i32][] = [[1, 2], [3, 4]];
        for (const [a, b] of pairs) {
            console.log(a + b);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-forof-destr-{}", std::process::id()));
    compile(&program, "forof_destr", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("forof"));
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn parse_builtins_use_the_runtime_entry_point_for_the_annotated_width() {
    // The annotation picks the parse width (Rust's `str::parse::<T>()` model),
    // so each binding must call the entry point for its own type rather than
    // parsing as `i64`/`f64` and truncating.
    let source = r#"
        const main = (): void => {
            const port: i32? = parseInt("8080");
            const count: u32? = parseInt("7");
            const size: usize? = parseInt("9");
            const wide: i64? = parseInt("9999999999");
            const ratio: f32? = parseFloat("3.5");
            const whole: f32? = Number("2.5");
            const fallback = parseInt("42");
            console.log(port ?? -1);
            console.log(count ?? 0);
            console.log(size ?? 0);
            console.log(wide ?? -1);
            console.log(ratio ?? 0.0);
            console.log(whole ?? 0.0);
            console.log(fallback ?? -1);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-parse-width-{}", std::process::id()));
    compile(&program, "parse_width", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    for symbol in [
        "tyrus_parse_i32",
        "tyrus_parse_u32",
        "tyrus_parse_usize",
        // The unannotated binding keeps the `i64?` default.
        "tyrus_parse_i64",
        "tyrus_parse_f32_leading",
        "tyrus_parse_f32_whole",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` in IR");
    }
    let _ = std::fs::remove_file(&ir_path);
}

#[test]
fn a_plain_cast_checks_the_bounds_of_both_types() {
    // Whether an integer cast preserves the value depends on the bounds of both
    // types, not on their widths. The check used to fire only when the cast
    // narrowed, and it compared against signed bounds of the target width, so a
    // negative value cast to a `u32` of the same width was reinterpreted in
    // silence and a valid `u32` above `i32::MAX` aborted for no reason.
    let source = r#"
        const main = (): void => {
            const negative: i32 = -5;
            console.log(negative as u32);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-sign-cast-{}", std::process::id()));
    compile(&program, "sign_cast", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("cast.range.error"),
        "a same-width cast that changes signedness must be checked"
    );
    let _ = std::fs::remove_file(&ir_path);

    // A cast whose source range is contained in the target range always
    // preserves the value, so it carries no check at all.
    let source = r#"
        const main = (): void => {
            const small: i32 = 5;
            console.log(small as i64);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-widen-cast-{}", std::process::id()));
    compile(&program, "widen_cast", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        !ir.contains("cast.range.error"),
        "a cast that always fits must not pay for a check"
    );
    let _ = std::fs::remove_file(&ir_path);
}

#[test]
fn an_optional_cast_range_checks_instead_of_truncating() {
    // `as T?` is a fallible cast: a value that does not fit `T` becomes absence.
    // The optional payload used to be reinterpreted in place, so an `i64?` box
    // read as an `i32?` box handed back the low 32 bits (`9999999999` came out
    // as `1410065407`) and an `f64?` box read as `f32?` came out as garbage.
    let source = r#"
        const main = (): void => {
            const narrowed = parseInt("9999999999") as i32?;
            const unsigned = parseInt("-5") as u32?;
            const single = parseFloat("3.5") as f32?;
            const truncated = parseFloat("2.9") as i32?;
            const wide: i64 = 9999999999;
            const scalar = wide as i32?;
            console.log(narrowed ?? -1);
            console.log(unsigned ?? 0);
            console.log(single ?? -1.0);
            console.log(truncated ?? -1);
            console.log(scalar ?? -1);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output = std::env::temp_dir().join(format!("tyrus-optional-cast-{}", std::process::id()));
    compile(&program, "optional_cast", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // The payload is loaded out of the source box, range checked, converted and
    // boxed again at the target width.
    for symbol in [
        "cast.present",
        "cast.absent",
        "cast.payload",
        "cast.fits",
        "cast.empty",
        "fptosi",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` in IR");
    }
    // A fallible cast yields absence; it must not reach the abort that a plain
    // narrowing cast inserts.
    assert!(
        !ir.contains("cast.range.error"),
        "an optional cast must not abort on an out-of-range value"
    );
    let _ = std::fs::remove_file(&ir_path);
}

#[test]
fn validators_on_an_optional_target_guard_on_presence() {
    // A validator on an optional applies to the value it carries, so the payload
    // checks must sit behind a null guard. Optional fields used to emit no checks
    // at all, and a decorated optional numeric parameter produced invalid IR
    // because the validator function was typed as the payload while the argument
    // arrived as a nullable pointer.
    let source = r#"
        interface Profile {
            @email()
            mail?: string;

            @min(18)
            age?: i32;
        }

        const readMail = (): string => "a@b.com";
        const readAge = (): i32 => 30;

        const acceptAge = (@min(18) age?: i32): void => {
            console.log(age ?? -1);
        };

        const main = (): void => {
            try {
                const profile: Profile = { mail: readMail(), age: readAge() };
                console.log(profile.age ?? -1);
                acceptAge(readAge());
                acceptAge();
            } catch (error: ValidationError) {
                console.log(error.issues.length);
            }
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let mut checker = BorrowChecker::new();
    assert_eq!(checker.check_program(&program), Vec::<String>::new());

    let output =
        std::env::temp_dir().join(format!("tyrus-optional-validator-{}", std::process::id()));
    // `compile` verifies the module, so an optional parameter whose validator
    // signature disagreed with the argument would fail here.
    compile(
        &program,
        "optional_validator",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The payload checks sit behind a presence branch, and the payload is loaded
    // from the optional before being validated.
    assert!(ir.contains("validator.present"), "missing presence guard");
    assert!(ir.contains("validator.absent"), "missing absent branch");
    assert!(ir.contains("validator.payload"), "missing payload load");
    let _ = std::fs::remove_file(output.with_extension("ll"));
}

#[test]
fn lowers_await_of_a_promise_held_in_a_local() {
    // The suspension scan runs before any local has a slot, so `pending` has no type
    // to read off the codegen scope. Missing it made this a bare `Await` expression
    // in the entry block, which no continuation had lowered.
    let source = r#"
        async function load(): Promise<i32> {
            return 21;
        }

        async function main(): Promise<void> {
            const pending = load();
            const value = await pending;
            console.log("value:", value);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-deferred-{}", std::process::id()));
    compile(&program, "async_deferred", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The await became a real suspension: the frame parks the promise and resumes.
    assert!(ir.contains("tyrus_async_task_await"));
    assert!(ir.contains("async.await.binding.payload"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_await_inside_an_async_closure_stored_in_a_local() {
    let source = r#"
        async function load(value: i32): Promise<i32> {
            return value * 2;
        }

        async function main(): Promise<void> {
            const factor: i32 = 20;
            const task = async (): Promise<i32> => {
                const doubled = await load(factor);
                return doubled + 1;
            };
            const value = await task();
            console.log("value:", value);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-closure-await-{}", std::process::id()));
    compile(
        &program,
        "async_closure_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("__tyrus_async_poll___tyrus_async_arrow_0"));
    assert!(ir.contains("async.closure.capture.value"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn async_closures_do_not_clean_up_locals_of_the_enclosing_frame() {
    // The closure body is emitted as its own poll function. With the caller's scopes
    // still in place it emitted a cleanup for `one`, a slot in *main's* frame,
    // inside the poll of `two`, which is a cross-function reference and invalid IR.
    // `compile` verifies the module, so a regression fails right here.
    let source = r#"
        async function main(): Promise<void> {
            const one = async (): Promise<i32> => {
                return 1;
            };
            const two = async (): Promise<i32> => {
                return 2;
            };
            const first = await one();
            const second = await two();
            console.log("sum:", first + second);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-two-closures-{}", std::process::id()));
    compile(
        &program,
        "async_two_closures",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let closure_poll = ir
        .split("define i32 @__tyrus_async_poll___tyrus_async_arrow_1")
        .nth(1)
        .expect("second closure must have a poll function");
    let closure_poll = closure_poll.split("\n}").next().unwrap();
    assert!(
        !closure_poll.contains("async.frame.local.one"),
        "closure poll reached into the caller's frame:\n{closure_poll}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn boxes_an_awaited_payload_into_an_optional_binding() {
    // `Promise<string>` settles with a bare string, while `string?` is a pointer to
    // the payload. Storing the payload straight into the optional slot made `??`
    // dereference the characters of the string as if they were a pointer.
    let source = r#"
        async function load(): Promise<string> {
            return "value";
        }

        async function main(): Promise<void> {
            const text: string? = await load();
            console.log("text:", text ?? "none");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-optional-{}", std::process::id()));
    compile(&program, "async_optional", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("optional_storage"),
        "awaited payload was stored without boxing it into the optional"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn infers_the_payload_of_promise_all_from_its_arguments() {
    // Without a type argument the payload used to resolve to `unknown[]`, which has
    // no frame storage, so the binding failed to compile even though it type-checks.
    let source = r#"
        async function load(value: i32): Promise<i32> {
            return value * 2;
        }

        async function main(): Promise<void> {
            const values = await Promise.all([load(1), load(2)]);
            console.log("second:", values[1]);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-promise-all-{}", std::process::id()));
    compile(
        &program,
        "async_promise_all",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn joins_the_try_continuation_when_the_catch_returns() {
    // The merge block of a try with a suspension is created up front. When the catch
    // ended in `return`, nothing branched into it and nothing terminated it, so the
    // module carried an empty block without a terminator. `compile` verifies the
    // module, so a regression fails right here.
    let source = r#"
        async function verify(): Promise<void> {
            try {
                const failure: Error = { message: "failure", code: "ERR_FAILURE" };
                await Promise.reject(failure);
            } catch (error: Error) {
                console.log(error.message);
                return;
            } finally {
                console.log("cleanup");
            }
        }

        async function main(): Promise<void> {
            await verify();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-try-return-{}", std::process::id()));
    compile(
        &program,
        "async_try_return",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_an_await_binding_inside_a_try_block() {
    // A try body lowers the same suspensions a loop body does: bare `await`, binding
    // and assignment. Only the bare form used to be recognized, so `const value =
    // await promise;` inside a `try` was rejected as an unsupported position.
    let source = r#"
        async function load(value: i32): Promise<i32> {
            return value * 2;
        }

        async function main(): Promise<void> {
            let total: i32 = 0;
            try {
                const doubled = await load(21);
                total = await load(doubled);
                console.log("total:", total);
            } catch (error: Error) {
                console.log("failed:", error.message);
            } finally {
                console.log("done");
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-try-binding-{}", std::process::id()));
    compile(
        &program,
        "async_try_binding",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // Both suspensions park the frame and resume into the try body.
    assert_eq!(ir.matches("call void @tyrus_async_task_await").count(), 2);
    assert!(ir.contains("async.try.recovered"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_multiple_awaits_inside_an_async_catch_with_owned_error_storage() {
    let source = r#"
        async function run(): Promise<void> {
            try {
                await Promise.reject<void>({ message: "boom", code: "ERR_BOOM" });
            } catch (error: Error) {
                const first: string = await Promise.resolve<string>("first");
                const second: string = await Promise.resolve<string>(first);
                console.log(error.message, second);
            } finally {
                console.log("done");
            }
        }

        async function main(): Promise<void> {
            await run();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-catch-await-{}", std::process::id()));
    compile(
        &program,
        "async_catch_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.catch.0.state.0"));
    assert!(ir.contains("async.catch.0.state.1"));
    assert!(ir.contains("async.frame.local.__tyrus_async_catch_error_0"));
    assert!(ir.contains("async.catch.propagate"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_awaits_in_a_catch_when_the_try_does_not_suspend() {
    let source = r#"
        function fail(): void throws Error {
            const error: Error = { message: "boom", code: "ERR_BOOM" };
            throw error;
        }

        async function message(): Promise<string> {
            return "recovered";
        }

        async function run(): Promise<void> {
            try {
                fail();
            } catch (error: Error) {
                const recovered: string = await message();
                console.log(error.message, recovered);
                await Promise.resolve();
            } finally {
                console.log("cleanup");
            }
            console.log("after");
        }

        async function main(): Promise<void> {
            await run();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-catch-only-{}", std::process::id()));
    compile(
        &program,
        "async_catch_only",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.try.setjmp"));
    assert!(ir.contains("async.try.catch.entry"));
    assert!(ir.contains("async.catch.0.state.0"));
    assert!(ir.contains("async.catch.0.state.1"));
    assert!(ir.contains("async.try.recovered"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_awaits_in_catch_after_a_suspending_if_try_body() {
    let source = r#"
        async function step(shouldFail: boolean): Promise<void> throws Error {
            if (shouldFail) {
                const error: Error = { message: "boom", code: "ERR_BOOM" };
                throw error;
            }
        }

        async function recover(): Promise<string> {
            return "recovered";
        }

        async function run(flag: boolean): Promise<void> {
            try {
                if (flag) {
                    await step(true);
                } else {
                    await step(false);
                }
            } catch (error: Error) {
                const message: string = await recover();
                console.log(error.message, message);
                await Promise.resolve();
            } finally {
                console.log("cleanup");
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-if-catch-{}", std::process::id()));
    compile(&program, "async_if_catch", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.if.after"));
    assert!(ir.contains("async.catch.0.state.0"));
    assert!(ir.contains("async.catch.0.state.1"));
    assert!(ir.contains("async.catch.fulfilled"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_multiple_awaits_inside_async_finally_with_pending_completion_state() {
    // The try body suspends on a direct await; a suspension nested inside an `if`
    // inside the try body has no continuation lowering yet and the analyzer rejects
    // it with `E3002`. The `finally` still suspends twice
    // and runs on both the fulfilled and rejected completion of the try.
    let source = r#"
        function step(shouldFail: boolean): Promise<void> {
            return shouldFail ? Promise.reject<void>({ message: "boom", code: "ERR_BOOM" }) : Promise.resolve();
        }

        async function run(shouldFail: boolean): Promise<void> {
            try {
                await step(shouldFail);
            } catch (error: Error) {
                console.log(error.message);
            } finally {
                const first: string = await Promise.resolve<string>("first");
                const second: string = await Promise.resolve<string>(first);
                console.log(second);
            }
        }

        async function main(): Promise<void> {
            await run(false);
            await run(true);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-finally-await-{}", std::process::id()));
    compile(
        &program,
        "async_finally_await",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.finally.0.state.0"));
    assert!(ir.contains("async.finally.0.state.1"));
    assert!(ir.contains("async.frame.local.__tyrus_async_finally_mode_0"));
    assert!(ir.contains("async.frame.local.__tyrus_async_finally_failure_0"));
    assert!(ir.contains("async.finally.propagate.pending"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_async_finally_after_a_suspending_if_try_body() {
    let source = r#"
        function step(shouldFail: boolean): Promise<void> {
            return shouldFail ? Promise.reject<void>({ message: "boom", code: "ERR_BOOM" }) : Promise.resolve();
        }

        async function run(shouldFail: boolean): Promise<void> {
            try {
                if (shouldFail) {
                    await step(true);
                } else {
                    await step(false);
                }
            } catch (error: Error) {
                console.log(error.message);
            } finally {
                await Promise.resolve();
                await Promise.resolve();
                console.log("cleanup");
            }
        }

        async function main(): Promise<void> {
            await run(false);
            await run(true);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-if-finally-{}", std::process::id()));
    compile(
        &program,
        "async_if_finally",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.if.after"));
    assert!(ir.contains("async.finally.0.state.0"));
    assert!(ir.contains("async.finally.0.state.1"));
    assert!(ir.contains("async.finally.propagate.pending"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_await_inside_both_if_branches_within_a_try_body() {
    // The try body is a single `if` whose two suspending branches share one resume
    // state, but a rejection routes to the local `catch` instead of propagating,
    // and the `finally` runs once where success and recovery converge.
    let source = r#"
        function step(shouldFail: boolean): Promise<void> {
            return shouldFail ? Promise.reject<void>({ message: "boom", code: "ERR_BOOM" }) : Promise.resolve();
        }

        async function run(shouldFail: boolean): Promise<void> {
            try {
                if (shouldFail) {
                    await step(true);
                } else {
                    await step(false);
                }
            } catch (error: Error) {
                console.log(error.message);
            } finally {
                console.log("cleanup");
            }
        }

        async function main(): Promise<void> {
            await run(false);
            await run(true);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-try-if-{}", std::process::id()));
    compile(&program, "async_try_if", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The if-branch machine is used inside the try, and both the fulfilled and the
    // failed edges of the suspension are generated (the failed one is the catch).
    assert!(ir.contains("async.if.selected"));
    assert!(ir.contains("async.if.after"));
    assert!(ir.contains("async.await.fulfilled"));
    assert!(ir.contains("async.await.failed"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_await_in_both_branches_of_an_if() {
    // Each branch owns an independent state chain, so distinct bindings and
    // multiple suspensions resume without sharing a payload layout.
    let source = r#"
        async function step(value: i32): Promise<i32> {
            return value;
        }

        async function run(flag: boolean): Promise<void> {
            if (flag) {
                console.log("then");
                const left: i32 = await step(7);
                await Promise.resolve();
                console.log(left);
            } else {
                console.log("else");
                const right: i32 = await step(9);
                await Promise.resolve();
                console.log(right);
            }
            console.log("after");
        }

        async function main(): Promise<void> {
            await run(true);
            await run(false);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-if-both-{}", std::process::id()));
    compile(&program, "async_if_both", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The condition dispatches directly to the first state of each path and each
    // path schedules its own second suspension before the common join.
    assert!(ir.contains("async.if.selected"));
    assert!(ir.contains("async.if.alternative"));
    assert!(ir.contains("async.if.after"));
    assert!(ir.matches("call void @tyrus_async_task_await").count() >= 4);
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_await_in_an_if_condition() {
    let source = r#"
        async function enabled(): Promise<boolean> {
            return true;
        }

        async function value(): Promise<i32> {
            return 7;
        }

        async function run(): Promise<void> {
            if (await enabled()) {
                console.log("enabled");
            } else {
                console.log("disabled");
            }
            if ((await value()) > 0) {
                console.log("positive");
            }
        }

        async function main(): Promise<void> {
            await run();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-if-condition-{}", std::process::id()));
    compile(
        &program,
        "async_if_condition",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.condition.payload"));
    assert!(ir.contains("async.if.selected"));
    assert!(ir.contains("async.if.alternative"));
    assert!(ir.contains("async.if.after"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_a_suspending_if_nested_in_a_while_with_loop_transfers() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function main(): Promise<void> {
            let index: i32 = 0;
            let total: i32 = 0;
            while (index < 6) {
                index += 1;
                if (index % 2 === 0) {
                    await pause();
                    if (index === 2) { continue; }
                }
                total += index;
                if (index === 5) { break; }
            }
            console.log(total);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-nested-while-if-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_nested_while_if",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.control.condition"));
    assert!(ir.contains("async.control.after"));
    assert!(ir.contains("async.if.selected"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_await_through_recursively_nested_control_flow() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function main(): Promise<void> {
            let outer: i32 = 0;
            while (outer < 2) {
                outer += 1;
                let inner: i32 = 0;
                while (inner < 2) {
                    inner += 1;
                    if (outer + inner > 0) {
                        await pause();
                    }
                }
            }
            console.log(outer);
        }
        async function both(flag: boolean): Promise<void> {
            while (flag) {
                if (flag) { await pause(); break; } else { await pause(); break; }
            }
        }
        async function switchInTry(): Promise<void> {
            let index: i32 = 0;
            while (index < 2) {
                index += 1;
                try {
                    switch (index) {
                        case 1: { await pause(); }
                        default: { await pause(); }
                    }
                } catch (error: Error) {} finally { console.log("cleanup"); }
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-recursive-control-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_recursive_control",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.recursive.while.condition"));
    assert!(ir.contains("async.recursive.if.selected"));
    assert!(ir.contains("async.recursive.try.after"));
    assert!(ir.contains("async.switch.case.0"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_suspending_finally_through_recursive_control_flow() {
    let source = r#"
        async function pause(): Promise<void> {}
        async function run(): Promise<i32> {
            let index: i32 = 0;
            while (index < 1) {
                index += 1;
                try {
                    await pause();
                    return 7;
                } catch (error: Error) {
                    await pause();
                } finally {
                    await pause();
                }
            }
            return -1;
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-async-recursive-finally-{}",
        std::process::id()
    ));
    compile(
        &program,
        "async_recursive_finally",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.recursive.finally.entry"));
    assert!(ir.contains("async.switch.finally.completion.return"));
    assert!(ir.contains("async.finally.state"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn rejects_the_promise_when_an_async_function_throws() {
    // A `throw` is lowered as a jump to a catch context kept in thread-local storage.
    // A poll function has none installed, so a throw that no `catch` of the async
    // function itself handles used to abort the process instead of failing the
    // Promise the caller is awaiting.
    let source = r#"
        async function failing(): Promise<void> throws Error {
            const boom: Error = { message: "boom", code: "ERR_BOOM" };
            throw boom;
        }

        async function main(): Promise<void> {
            try {
                await failing();
            } catch (error: Error) {
                console.log("caught:", error.message);
            }
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-async-throw-{}", std::process::id()));
    compile(&program, "async_throw", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let poll = ir
        .split("define i32 @__tyrus_async_poll_failing")
        .nth(1)
        .expect("the async function must have a poll function")
        .split("\n}")
        .next()
        .unwrap();
    assert!(
        poll.contains("tyrus_promise_reject_pending"),
        "the throw did not reject the Promise:\n{poll}"
    );
    assert!(
        !poll.contains("uncaught exception"),
        "the throw still aborts the process:\n{poll}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

/// A tyrus string carries a length, not a terminator, so the abort line has to
/// bound what it prints. With `%s` it printed the message and then kept reading:
/// for a literal, the bytes that followed were the format string itself, and
/// the line came out as `uncaught exception: sync failureuncaught exception: %s`.
#[test]
fn an_uncaught_throw_prints_only_the_message_it_was_given() {
    let source = r#"
        function boom(): i32 throws string {
            throw "sync failure";
        }

        function main(): void {
            boom();
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-uncaught-{}", std::process::id()));
    compile(&program, "uncaught_throw", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("uncaught exception: %.*s"),
        "the abort line must bound the message by its recorded length"
    );
    assert!(
        !ir.contains("uncaught exception: %s"),
        "the unbounded format would read past the buffer"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn lowers_an_await_nested_in_a_loop_condition() {
    // `while (await ready())` lowered, but `while ((await next(i)) < limit)` did not:
    // the condition is not the suspension, it *reads* it. The whole condition is
    // emitted again on every resumption, with the `await` replaced by its payload.
    let source = r#"
        async function next(value: i32): Promise<i32> {
            return value + 1;
        }

        async function main(): Promise<void> {
            let index: i32 = 0;
            while ((await next(index)) < 4) {
                index = index + 1;
            }
            console.log("index:", index);
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-async-loop-condition-{}", std::process::id()));
    compile(
        &program,
        "async_loop_condition",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("async.condition.payload"));
    assert!(ir.contains("async.while.body"));
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn releases_allocated_strings_and_arrays_at_scope_exit() {
    // A method that builds a fresh string or array hands its allocation to the
    // caller. Nothing released it, so every such call leaked, and inside a
    // loop the leak grew with the iteration count, which is memory exhaustion
    // for a long-running program rather than a tidy-up detail. Measured with
    // valgrind before the fix: 3 bytes per iteration, exactly proportional.
    let source = r#"
        const main = (): void => {
            let total: usize = 0;
            const numbers: i32[] = [1, 2, 3];
            for (let i: i32 = 0; i < 10; i += 1) {
                const shouted: string = "abc".toUpperCase();
                const doubled: i32[] = numbers.map((value: i32): i32 => value * 2);
                total += shouted.length + doubled.length;
            }
            console.log(total);
        };
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-scope-release-{}", std::process::id()));
    compile(&program, "scope_release", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The release is a `free` of the allocation the method handed over. Before
    // the fix this program emitted none at all.
    let releases = ir.matches("call void @free(").count();
    assert!(
        releases >= 2,
        "the string and the array built inside the loop must both be released, \
         found {releases} call(s) to `free`"
    );
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn array_count_with_no_argument_emits_no_runtime_call_at_all() {
    // Same value already extracted for `.length`, zero allocation, zero loop.
    let source = r#"
        function main() {
            const numbers: i32[] = [1, 2, 3];
            console.log(numbers.count());
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-count-length-{}", std::process::id()));
    compile(&program, "count_length", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        !ir.contains("tyrus_array_count_equal") && !ir.contains("array.count"),
        "expected no runtime call and no loop for a bare `.count()`:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn array_count_with_a_value_emits_tyrus_array_count_equal() {
    let source = r#"
        function main() {
            const numbers: i32[] = [1, 2, 3];
            console.log(numbers.count(3));
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-count-value-{}", std::process::id()));
    compile(&program, "count_value", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("call i64 @tyrus_array_count_equal("),
        "expected a call to tyrus_array_count_equal:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn array_count_with_an_implicit_condition_emits_a_loop_that_never_exits_early() {
    let source = r#"
        function main() {
            const numbers: i32[] = [1, 2, 3, 4, 5, 6];
            console.log(numbers.count(number % 2 === 0));
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-count-condition-{}", std::process::id()));
    compile(&program, "count_condition", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    assert!(
        ir.contains("array.count.condition") || ir.contains("array.count"),
        "expected the dedicated `array.count` loop:\n{ir}"
    );
    // Unlike `.some()`/`.every()`, `.count()` never leaves the loop once a
    // match is found, every element must still be visited to tally the
    // rest, so there is no dedicated "terminal" early-exit block.
    assert!(
        !ir.contains("predicate.terminal"),
        "count must not short-circuit like some()/every() do:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn string_count_reads_the_length_field_or_calls_count_occurrences() {
    let source = r#"
        function main() {
            const text: string = "banana";
            console.log(text.count());
            console.log(text.count("an"));
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-string-count-{}", std::process::id()));
    compile(&program, "string_count_ir", output.to_str().unwrap(), false).unwrap();
    let ir_path = output.with_extension("ll");
    let ir = std::fs::read_to_string(&ir_path).unwrap();
    // Argument-less `count()` counts code points, like `length`, and reads
    // the count off the value instead of calling anything, which is why the
    // runtime helper no longer appears.
    assert!(
        !ir.contains("@tyrus_string_len("),
        "`count()` should read the character count from the value:\n{ir}"
    );
    assert!(
        ir.contains("call i64 @tyrus_string_count_occurrences("),
        "expected a call to tyrus_string_count_occurrences:\n{ir}"
    );
    std::fs::remove_file(ir_path).unwrap();
}

#[test]
fn string_count_with_an_explicit_type_annotation_does_not_take_the_array_only_path() {
    // Regression test: `emit_expr_as`'s functional-array-method fast path
    // matched on method name alone (`is_functional_array_method("count")`),
    // with no check that the receiver was actually an array, so
    // `const len: usize = text.count();` (an explicit-type binding, which is
    // exactly what routes through `emit_expr_as`) forced the array-only
    // `functional_array_view` onto a `string` receiver and failed with
    // "functional method requires an array, found `string`".
    let source = r#"
        function main() {
            const text: string = "banana";
            const len: usize = text.count();
            console.log(len);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-string-count-annotated-{}",
        std::process::id()
    ));
    compile(
        &program,
        "string_count_annotated",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    std::fs::remove_file(output.with_extension("ll")).unwrap();
}

#[test]
fn string_char_at_registers_its_result_as_owned() {
    // `charAt` builds a fresh single-character string but was missing from
    // `string_method_allocates`, so nothing ever claimed it, confirmed via
    // valgrind to leak 2 bytes per call. This asserts the fix reaches
    // codegen: the bound result must be released at scope exit.
    let source = r#"
        function main() {
            const ch: string = "hello".charAt(1);
            console.log(ch);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-string-char-at-owned-{}", std::process::id()));
    compile(
        &program,
        "string_char_at_owned",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call void @tyrus_string_release_buffer("),
        "expected charAt's result to be released at scope exit:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn string_concat_with_three_arguments_frees_every_intermediate_result() {
    // With N variadic arguments, `concat` built N-1 intermediate buffers
    // before the final result, only the last was ever claimed. Confirmed
    // via valgrind to leak exactly N-1 blocks, scaling with argument count.
    // This asserts the loop frees a superseded intermediate before
    // overwriting it: three `free` calls total (two intermediates plus the
    // final result at scope exit).
    let source = r#"
        function main() {
            const name: string = "TYRUS";
            const s: string = name.concat(" a", " b", " c");
            console.log(s);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-string-concat-three-args-{}",
        std::process::id()
    ));
    compile(
        &program,
        "string_concat_three_args",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let free_calls = ir
        .matches("call void @tyrus_string_release_buffer(")
        .count();
    assert!(
        free_calls >= 3,
        "expected at least 3 frees (2 intermediates + final result), found {free_calls}:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn array_join_keys_and_entries_register_their_result_as_owned() {
    // `join` builds a fresh `string` (excluded by the registration call
    // site's `Type::Array`-only filter until widened) and `keys`/`entries`
    // build fresh arrays, all three were missing from
    // `array_method_allocates` and leaked unconditionally.
    let source = r#"
        function main() {
            const words: string[] = ["a", "b"];
            const joined: string = words.join(",");
            const idx: usize[] = words.keys();
            const pairs: [usize, string][] = words.entries();
            console.log(joined);
            console.log(idx.length);
            console.log(pairs.length);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-array-join-keys-entries-owned-{}",
        std::process::id()
    ));
    compile(
        &program,
        "array_join_keys_entries_owned",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let free_calls = ir.matches("call void @free(").count()
        + ir.matches("call void @tyrus_string_release_buffer(")
            .count();
    assert!(
        free_calls >= 3,
        "expected join/keys/entries results to each be released at scope exit, found {free_calls} frees:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn partition_sorted_by_and_avg_by_results_are_released_at_scope_exit() {
    let ir = compile_to_ir(
        r#"
            interface Point { x: i32; y: i32; }
            function main() {
                const values: i32[] = [1, 2, 3, 4];
                const halves: [i32[], i32[]] = values.partition(value % 2 === 0);
                const points: Point[] = [{ x: 2, y: 4 }, { x: 1, y: 3 }];
                const sorted: Point[] = points.sortedBy("x");
                const average: f64? = points.avgBy("y");
                console.log(halves[0].length, sorted[0].x, average ?? 0.0);
            }
        "#,
        "functional-array-owned-results",
    );
    let free_calls = ir.matches("call void @free(").count();
    assert!(
        free_calls >= 6,
        "expected input arrays, both partition arrays, sortedBy, and avgBy to be released, found {free_calls} frees:\n{ir}"
    );
}

#[test]
fn printing_an_async_owned_handle_keeps_its_frame_drop_armed() {
    let ir = compile_to_ir(
        r#"
            import { SemaphorePermit } from "tyrus:task";

            async function show(permit: SemaphorePermit): Promise<void> {
                const local: SemaphorePermit = permit;
                print(local);
            }
        "#,
        "async-print-owned-handle",
    );
    let after_print_load = ir
        .split("%local = load")
        .nth(1)
        .expect("local permit must be loaded for printing");
    let before_fulfill = after_print_load
        .split("async.fulfill.void")
        .next()
        .unwrap_or(after_print_load);
    assert!(
        !before_fulfill.contains("store i1 false, ptr %async.frame.local.local.initialized"),
        "printing must borrow the permit without disarming its frame cleanup:\n{ir}"
    );
    assert!(
        ir.contains("call void @tyrus_semaphore_permit_release("),
        "async frame drop must release the printed permit:\n{ir}"
    );
}

#[test]
fn array_entries_never_recurses_into_its_tuples_own_string_element() {
    // `entries()` copies each element's *value* into a fresh `[usize, T]`
    // tuple, for a non-`Copy` `T` that value is a pointer, so the copy is
    // an alias of the receiver's own element, never a clone. Registering
    // the result as `Deep` (the default every other method here uses)
    // recurses into that alias and frees it: a segfault freeing a
    // `.rodata` address for a static-string receiver (`["a", "b"]`), and a
    // double free for a receiver that already owns its own elements
    // (`["a".toUpperCase(), "b".toUpperCase()]`) once the receiver's own
    // cleanup runs, confirmed with both under valgrind before this test
    // existed. Closed with a plain `Buffer` release for `entries()`
    // specifically, regardless of the receiver's own plan, since `entries()`
    // never clones an element either way. This asserts the fix at the IR
    // level: the tuple-element drop helper must never be called for either
    // receiver shape.
    let source = r#"
        function main() {
            const words: string[] = ["a", "b", "c"];
            const pairs: [usize, string][] = words.entries();
            console.log(pairs.length);

            const computed: string[] = ["a".toUpperCase(), "b".toUpperCase()];
            const pairs2: [usize, string][] = computed.entries();
            console.log(pairs2.length);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-array-entries-no-element-recursion-{}",
        std::process::id()
    ));
    compile(
        &program,
        "array_entries_no_element_recursion",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        !ir.contains("drop_owned_contents") && !ir.contains("drop_async_element_tuple"),
        "expected entries() to never recurse into its tuples' string element:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn array_pop_on_a_static_string_literal_frees_only_the_box_not_the_element() {
    // `pop`/`shift` box a fresh `T?`. A first attempt always freed the boxed
    // element too (`ReleasePlan::Deep`), reasoning that removal transfers
    // ownership, correct for a dynamically-built array, but a pure
    // `string[]` literal never `strdup`s its elements at all, so this froze
    // a `.rodata` address: "Invalid free()" under valgrind, a genuine
    // double free rather than a leak. Closed by looking up the receiver's
    // own registered plan and only using `Deep` when it proves the elements
    // were themselves allocations. This asserts the box alone is freed here
    // (`ReleasePlan::Value`'s single unconditional `free`, not the branching
    // `Deep` release a heap string would need).
    let source = r#"
        function main() {
            const words: string[] = ["alpha", "beta", "gamma"];
            const popped: string? = words.pop();
            console.log(popped ?? "none");
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-array-pop-static-literal-{}",
        std::process::id()
    ));
    compile(
        &program,
        "array_pop_static_literal",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("call void @free("),
        "expected the popped box to be freed:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn array_pop_on_a_dynamically_built_array_still_frees_the_element_deeply() {
    // The dynamically-owned sibling of the test above: every element here
    // is a fresh `toUpperCase()` allocation, so the receiver's own plan is
    // `Deep`, and popping must still fully free the removed element, not
    // just the box, this is the case the first, unconditional-`Deep`
    // attempt got right, and the fix must not regress.
    let source = r#"
        function main() {
            const words: string[] = ["alpha".toUpperCase(), "beta".toUpperCase()];
            const popped: string? = words.pop();
            console.log(popped ?? "none");
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-array-pop-dynamic-{}", std::process::id()));
    compile(
        &program,
        "array_pop_dynamic",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let free_calls = ir.matches("call void @free(").count()
        + ir.matches("call void @tyrus_string_release_buffer(")
            .count();
    assert!(
        free_calls >= 2,
        "expected both the box and the popped element to be freed, found {free_calls}:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn mixed_array_literal_releases_the_buffer_and_only_the_owned_elements() {
    // A `string[]` literal mixing static and freshly-allocated elements
    // (`["alpha", "beta".toUpperCase(), "gamma"]`) could previously only be
    // claimed all-or-nothing: every element owned (`Deep`) or none (`Buffer`).
    // A mix was left entirely unclaimed, both the buffer and the owned
    // element leaked, confirmed via valgrind even with zero method calls on
    // the array. Closed by `ReleasePlan::ArrayElements`, naming the buffer
    // offsets that are individually owned, mirroring what `Fields` already
    // does for a mixed object.
    let source = r#"
        function main() {
            const words: string[] = ["alpha", "beta".toUpperCase(), "gamma"];
            console.log(words.length);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output =
        std::env::temp_dir().join(format!("tyrus-mixed-array-literal-{}", std::process::id()));
    compile(
        &program,
        "mixed_array_literal",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // What this asserts moved when a `string[]` began recording `Deep`
    // whatever its elements looked like at construction. The per-element
    // release the `ArrayElements` plan emitted inline now happens inside
    // `tyrus_array_drop_string_contents`, which releases every element, each
    // deciding by its own ownership bit, so the two static ones stay untouched,
    // and frees the buffer. Counting inline `free` calls therefore
    // undercounts by exactly the element this case is named after.
    //
    // The two calls below are the branches of the array's runtime ownership
    // mode, not a sequence: deep when the array holds allocations, a plain
    // buffer free when it does not. Both must exist; a literal left unclaimed
    // has neither, which is the regression this still catches.
    assert!(
        ir.contains("call void @tyrus_array_drop_string_contents("),
        "expected the owned element to be released with the array:\n{ir}"
    );
    assert!(
        ir.contains("call void @free("),
        "expected the buffer to be freed:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn reduce_with_a_string_accumulator_frees_every_superseded_intermediate() {
    // `words.reduce((acc, w) => acc.concat(w), "")` built a fresh string on
    // every call, even a bare `(acc, w) => acc` clones on return, since
    // every synchronous closure return already clones whenever the return
    // type is owned-value-supported, but the loop discarded every
    // intermediate accumulator except by coincidence, and never claimed the
    // final result at all. Confirmed via valgrind to leak N allocations for
    // N array elements. Closed with a runtime ownership bit (the loop body
    // compiles once but runs N times, so a compile-time bool cannot track
    // this) freed before each overwrite, and the final value handed to the
    // caller through the same conditionally-owned mechanism a per-path-owned
    // user function return already uses.
    let source = r#"
        function main() {
            const words: string[] = ["a", "b", "c"];
            const joined: string = words.reduce((acc: string, w: string): string => acc.concat(w), "");
            console.log(joined);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-reduce-string-accumulator-{}",
        std::process::id()
    ));
    compile(
        &program,
        "reduce_string_accumulator",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(
        ir.contains("reduce.accumulator.free"),
        "expected a conditional free block inside the reduce loop body:\n{ir}"
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn a_mutable_string_reassigned_from_a_closure_compiling_call_does_not_desync_scope_stacks() {
    // Regression test for a compiler panic (`index out of bounds`), not a
    // leak: `emit_arrow_fn`/`emit_async_arrow_fn` save and restore several
    // parallel scope-stack fields while compiling a closure's body in
    // isolation (`vars`, `owned_native_vars`, `pending_owned_native_results`,
    // ...) but were missing three, `conditionally_owned_vars`,
    // `pending_conditionally_owned_results`, `mutable_string_ownership`.
    // Compiling a second closure in the same outer scope left those three
    // permanently one scope deeper than `vars`, and the next scope-exit
    // cleanup indexed into `vars` with that stale, too-large scope index.
    // Reproduced with no `reduce` involved at all, any two calls compiling
    // a closure, assigned to a mutable `string` binding and reassigned,
    // triggered it.
    let source = r#"
        function main() {
            let acc: string = "x".toUpperCase().concat("y".toUpperCase());
            console.log(acc);
            const words: string[] = ["a", "b", "c"];
            acc = words.map((w: string): string => w.toUpperCase()).join(",");
            console.log(acc);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-mutable-string-closure-scope-{}",
        std::process::id()
    ));
    compile(
        &program,
        "mutable_string_closure_scope",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn returning_an_object_literal_with_an_owned_optional_field_from_one_if_arm_compiles() {
    // Regression test for a compiler panic, not a leak: `return { id: 1,
    // nickname: "ada" };` inside one arm of an `if` whose other arm is a
    // bare `return;` (function returns `Account?`) failed with "invalid
    // LLVM IR: Instruction does not dominate all uses", the object
    // literal's own `Fields`-plan pending registration stayed on the
    // *pre-box* struct value, a different SSA register than the box pointer
    // everything downstream (including the *other* `if` arm's own
    // end-of-function sweep) actually held, so it was never forgotten by
    // identity and was eventually swept from a sibling branch that does not
    // dominate where it was defined.
    //
    // Closed with `ReleasePlan::Box`: the generic `(_, Optional(inner))`
    // boxing arm now takes the raw value's own pending plan (if any) and
    // re-registers it against the box itself, so the existing identity-based
    // forget/transfer machinery can always find it afterward, regardless of
    // which branch's cleanup eventually runs.
    let source = r#"
        interface Account {
            id: i32;
            nickname?: string;
        }

        function findAccount(found: boolean): Account? {
            if (found) {
                return { id: 1, nickname: "ada" };
            }

            return;
        }

        function main() {
            const present: Account? = findAccount(true);
            console.log(present?.id ?? -1);
            const absent: Account? = findAccount(false);
            console.log(absent?.id ?? -1);
        }
    "#;
    let tokens = Token::lexer(source).filter_map(Result::ok).collect();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-optional-object-literal-if-return-{}",
        std::process::id()
    ));
    compile(
        &program,
        "optional_object_literal_if_return",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

#[test]
fn optional_chaining_into_an_already_optional_field_does_not_double_box() {
    // `account?.nickname` where `nickname` is itself declared `string?`:
    // `expr_type_hint` already flattens this to `Optional<Str>` (a `T??`
    // does not exist), but `emit_optional_field_access`'s codegen did not,
    // it unconditionally malloc'd a *second* box and stored the field's own
    // (already-a-pointer) value inside it, so every read through the
    // flattened `Optional<Str>` type the caller expects saw one level of
    // indirection too many. This produced no error and no crash, just
    // garbage output where the field's string should have been, found
    // stress-testing the fix above with a present nickname read through
    // `?.` rather than narrowing, which happened to avoid this path
    // entirely. Closed by returning the field's own value directly when its
    // declared type is already `Optional<_>`, skipping the extra box.
    let source = r#"
        interface Account {
            id: i32;
            nickname?: string;
        }

        function main() {
            const account: Account? = { id: 1, nickname: "ada" };
            console.log(account?.nickname ?? "none");
            console.log("assert:", "ada");
            const noNickname: Account? = { id: 2 };
            console.log(noNickname?.nickname ?? "none");
            console.log("assert:", "none");
        }
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-optional-field-no-double-box-{}",
        std::process::id()
    ));
    compile(
        &program,
        "optional_field_no_double_box",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

/// The body of the first function named `name` in the given IR text: the
/// slice from its `define` header to the start of the next definition.
fn ir_fn_body<'a>(ir: &'a str, name: &str) -> &'a str {
    let start = ir
        .find(&format!("define i32 @{name}("))
        .unwrap_or_else(|| panic!("function `{name}` not found in IR"));
    let body_start = ir[start..].find('{').map(|i| start + i).unwrap();
    let next_define = ir[body_start + 1..].find("define ");
    let end = next_define.map_or(ir.len(), |i| body_start + 1 + i);
    &ir[body_start..end]
}

#[test]
fn helper_functions_do_not_free_module_globals() {
    let ir = compile_with_env_to_ir(
        "repl_global_owned_helpers",
        "",
        r#"
            let name = "Thomas";
            let completeName = `${name}`;

            function helper(): i32 {
                console.log(name);
                return 0;
            }
        "#,
    );
    let helper = ir_fn_body(&ir, "helper");
    assert!(
        !helper.contains("@tyrus_string_release_buffer"),
        "helper must not release module globals it does not own:\n{helper}"
    );
    assert!(
        helper.contains("console.log") || helper.contains("printf"),
        "helper should still print"
    );
    let main = ir_fn_body(&ir, "main");
    assert!(
        main.contains("@tyrus_string_release_buffer"),
        "main still owns module globals"
    );
}

#[test]
fn module_global_string_survives_other_functions() {
    // Regression for the REPL double-free: a template string assigned to a
    // module global used to be freed at the end of *every* function that
    // merely ran after it, leaving the global dangling for the next step.
    let ir = compile_with_env_to_ir(
        "repl_global_owned_survival",
        "",
        r#"
            let name = "Thomas";
            let completeName = `${name}`;

            function unrelated(): i32 {
                console.log("hi");
                return 0;
            }

            function reader(): i32 {
                console.log(completeName);
                return 0;
            }
        "#,
    );
    for fn_name in ["unrelated", "reader"] {
        let body = ir_fn_body(&ir, fn_name);
        assert!(
            !body.contains("@free"),
            "`{fn_name}` must not free the module global:\n{body}"
        );
    }
}

// An `f128` literal must be rounded from its decimal text straight to the
// target format. Parsing into `f64` first and widening filled the extra ~60
// mantissa bits with zeros, so `f128` silently delivered `f64` precision.
#[test]
fn materializes_f128_literals_from_their_source_text() {
    let source = r#"
        const main = (): void => {
            const tenth: f128 = 0.1;
            console.log(tenth);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-f128-literal-{}", std::process::id()));
    compile(&program, "f128_literal", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    // The f64-widened constant ends in zeros (`0xLA000000000000000...`); the
    // correctly rounded f128 carries the repeating mantissa through.
    assert!(
        ir.contains("0xL999999999999999A3FFB999999999999"),
        "f128 literal was not rounded from its text; IR: {}",
        ir.lines()
            .filter(|line| line.contains("fp128"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

// ── The string representation ─────────────────────────────────────────────────

/// A literal's lengths are computed at compile time and land in the constant, so
/// `"héllo".length` has nothing left to count at run time. Both are checked on
/// text where they differ: five characters in six bytes.
///
/// The constant is one word holding both, the byte length low, the character
/// count high, because that is the form the C ABI passes a sixteen-byte struct
/// in. `(5 << 32) | 6` is `21474836486`.
#[test]
fn a_string_literal_carries_both_lengths_as_a_constant() {
    let context = Context::create();
    let codegen = Codegen::new(&context, "string_literal", false, CompileTarget::Native);

    let value = codegen.const_string("héllo");

    assert_eq!(value.get_type(), codegen.string_type());
    let text = value.to_string();
    assert!(
        text.contains("21474836486"),
        "the literal's lengths were not folded into the constant: {text}"
    );
}

/// The ownership bit is clear on a literal. A `.rodata` buffer that reported
/// itself as freeable would be freed, and freeing a literal is a crash rather
/// than a leak, which is the whole reason the bit exists.
#[test]
fn a_string_literal_is_never_owned() {
    let context = Context::create();
    let codegen = Codegen::new(
        &context,
        "string_literal_ownership",
        false,
        CompileTarget::Native,
    );

    for text in ["", "hello", "a\u{0}b", "🚀"] {
        let value = codegen.const_string(text);
        let packed = value
            .get_field_at_index(1)
            .unwrap()
            .into_int_value()
            .get_zero_extended_constant()
            .unwrap();
        assert_eq!(packed & (1 << 31), 0, "`{text}` claimed to own .rodata");
        assert_eq!(packed & 0xffff_ffff, text.len() as u64);
        assert_eq!(packed >> 32, text.chars().count() as u64);
    }
}

/// The value the generated code describes has to be the one the runtime reads:
/// two fields, a pointer and a single word. Written as three fields it still
/// verifies and still links, and silently drops the character count on every
/// call, so the shape is pinned here rather than trusted.
#[test]
fn a_string_is_two_fields_wide_as_the_c_abi_requires() {
    let context = Context::create();
    let codegen = Codegen::new(&context, "string_shape", false, CompileTarget::Native);

    let string_type = codegen.string_type();
    assert_eq!(string_type.count_fields(), 2);
    assert!(string_type
        .get_field_type_at_index(0)
        .unwrap()
        .is_pointer_type());
    assert_eq!(
        string_type
            .get_field_type_at_index(1)
            .unwrap()
            .into_int_type(),
        context.i64_type()
    );
}

/// A chain of concatenations is one allocation, not one per operator.
///
/// `a + b + c + d` parses left-nested, so the natural emission allocates an
/// intermediate for every `+` and copies the whole growing prefix into each.
/// Counting the allocations is what pins the flattening: the shape is invisible
/// in the program's output, which is identical either way, and only the IR says
/// whether the work was done once or four times.
#[test]
fn a_concatenation_chain_allocates_once() {
    let source = r#"
        const main = (): void => {
            const a: string = "alpha".toUpperCase();
            const joined: string = a + "-" + a + "-" + a + "-" + a;
            console.log(joined);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-concat-chain-{}", std::process::id()));
    compile(&program, "concat_chain", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();

    let main = ir
        .split("define i32 @main(")
        .nth(1)
        .expect("the entry function");
    let main = main.split("\n}\n").next().expect("the function body");
    let allocations = main.matches("@tyrus_string_alloc").count();
    assert_eq!(
        allocations, 1,
        "a six-operator chain must allocate once, found {allocations} allocations:\n{main}"
    );
    // One copy per operand, and none for an intermediate that no longer exists.
    let copies = main.matches("@llvm.memcpy").count();
    assert!(
        copies <= 7,
        "each operand is copied once into the single buffer, found {copies} copies"
    );

    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

/// Two operands keep the pairwise path, which already allocates once.
#[test]
fn a_two_operand_concatenation_is_unchanged() {
    let source = r#"
        const main = (): void => {
            const a: string = "alpha".toUpperCase();
            const joined: string = a + "-";
            console.log(joined);
        };
    "#;
    let tokens = tyrus_core::lexer::lex(source).unwrap();
    let program = Parser::new(tokens).parse_program().unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-concat-pair-{}", std::process::id()));
    compile(&program, "concat_pair", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();

    let main = ir
        .split("define i32 @main(")
        .nth(1)
        .expect("the entry function");
    let main = main.split("\n}\n").next().expect("the function body");
    assert_eq!(main.matches("@tyrus_string_alloc").count(), 1);

    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
}

/// No `alloca` is emitted inside a loop body.
///
/// An `alloca` is a stack allocation *when it runs*, and the stack it takes is
/// not given back until the function returns, so one inside a loop allocates
/// on every iteration. Two million iterations of a shape that spent thirty-two
/// bytes each overflowed the eight megabytes a thread gets, and crashed inside
/// the allocator with a backtrace that named neither the loop nor the cause.
///
/// The check is on the emitted IR rather than on a program that runs, because
/// a program only fails at a scale no test suite wants to run: the shapes that
/// crashed needed hundreds of thousands of iterations to do it.
#[test]
fn no_stack_slot_is_allocated_inside_a_loop() {
    let source = r#"
        interface Point { x: i32; y: i32; }

        const main = (): void => {
            let total: i64 = 0;
            for (let i: i32 = 0; i < 10; i += 1) {
                let numbers: i32[] = [i, i + 1];
                numbers.push(i);
                const joined: string = "a" + i.toString();
                const shouted: string = i.toString().toUpperCase();
                const pair: [i32, i32] = [i, i + 1];
                const point: Point = { x: i, y: i };
                let names: string[] = ["x"];
                const maybe: i32? = i;
                total += numbers[0] as i64;
                total += joined.length as i64;
                total += shouted.length as i64;
                total += pair[0] as i64;
                total += point.x as i64;
                total += names.join(",").length as i64;
                total += (maybe ?? 0) as i64;
            }
            console.log(total);
        };
    "#;
    let root = std::env::temp_dir().join(format!("tyrus-loop-alloca-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!("tyrus-loop-alloca-out-{}", std::process::id()));
    compile(&program, "loop_alloca", output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();

    let main = ir
        .split("define i32 @main(")
        .nth(1)
        .expect("the entry function");
    let main = main.split("\n}\n").next().expect("the function body");
    // The entry block is everything before the first label; every stack slot
    // belongs there.
    let mut offenders = Vec::new();
    let mut label = "entry";
    for line in main.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_suffix(':') {
            label = name;
        } else if let Some(name) = trimmed.split_once(':').map(|(name, _)| name) {
            if trimmed.contains("; preds =") {
                label = name;
            }
        }
        if trimmed.contains(" = alloca ") && label != "entry" {
            offenders.push(format!("{label}: {trimmed}"));
        }
    }
    assert!(
        offenders.is_empty(),
        "every stack slot must be allocated in the entry block, found:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn concurrent_stdout_captures_do_not_steal_each_others_output() {
    // File descriptor 1 belongs to the process, not to the caller. Without
    // serialization inside `capture_stdout`, one thread's `dup2` restores the
    // descriptor while another is still capturing, and that other thread reads
    // a pipe nothing ever wrote to, the REPL and JIT tests saw this as a step
    // that produced no output at all.
    let threads = (0..8)
        .map(|id| {
            std::thread::spawn(move || {
                let marker = format!("capture-{id}\n");
                let captured = crate::core::capture_stdout(|| {
                    // Hold the redirection long enough for the other threads to
                    // reach their own `dup2`. Without the sleep the window is
                    // too narrow to collide reliably, and the test would pass
                    // against the very bug it exists to catch.
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    unsafe {
                        libc::write(1, marker.as_ptr().cast(), marker.len());
                    }
                })
                .expect("capture must succeed");
                // What must never happen is a marker crossing over: each
                // capture keeps its own write and sees no other thread's.
                assert!(
                    captured.contains(&marker),
                    "thread {id} lost its own output, got {captured:?}"
                );
                for other in 0..8 {
                    if other == id {
                        continue;
                    }
                    let stolen = format!("capture-{other}\n");
                    assert!(
                        !captured.contains(&stolen),
                        "thread {id} captured thread {other}'s output"
                    );
                }
            })
        })
        .collect::<Vec<_>>();
    for thread in threads {
        thread.join().expect("capture thread must not panic");
    }
}

#[test]
fn capture_excludes_what_another_thread_prints_through_rust_stdout() {
    // Serializing captures against each other is not enough: a thread that is
    // only *printing* also writes to file descriptor 1, and lands inside
    // whichever capture owns it at that instant. The concrete offender is the
    // test harness, which writes `test <name> ... ok` from its own thread as
    // each test finishes, `jit_basic_expression` failed under `cargo test`
    // with `test repl::tests::completer_skips_internal_symbols ... ok` glued to
    // the front of the `42` it expected, and passed when run alone.
    //
    // The harness prints through Rust's `io::stdout()` handle, so the defence
    // is to hold that handle for the redirected region. This reproduces the
    // offender exactly: a thread writing through the same handle, not through
    // `print!` (which the harness would capture into its own buffer and never
    // send to the descriptor at all).
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    let stop = Arc::new(AtomicBool::new(false));
    let started = Arc::new(AtomicBool::new(false));
    let printer = {
        let stop = Arc::clone(&stop);
        let started = Arc::clone(&started);
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let handle = std::io::stdout();
                let mut locked = handle.lock();
                let _ = locked.write_all(b"intruder\n");
                let _ = locked.flush();
                drop(locked);
                started.store(true, Ordering::Relaxed);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        })
    };
    while !started.load(Ordering::Relaxed) {
        std::hint::spin_loop();
    }

    let captured = crate::core::capture_stdout(|| {
        // Written past Rust's handle, the way generated code writes: this is
        // the output the capture exists to collect, and the only one it may
        // return. The pause gives the printing thread many chances to cut in.
        unsafe {
            libc::write(1, c"payload\n".as_ptr().cast(), 8);
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    })
    .expect("capture must succeed");

    stop.store(true, Ordering::Relaxed);
    printer.join().expect("printing thread must not panic");

    assert_eq!(
        captured, "payload\n",
        "the capture picked up another thread's stdout"
    );
}

#[test]
fn fuses_a_run_of_pushes_and_emits_no_array_growth() {
    // `tyrus_array_push` is a runtime call the optimizer cannot see through, so
    // it survives every optimization level. Fusing the run into the literal is
    // what removes it, and removing it is what lets the escape analysis put the
    // array on the stack: measured at 12.7x on a loop building four `i32`.
    let ir = compile_to_ir(
        r#"
            const build = (seed: i32): i32 => {
                let values: i32[] = [];
                values.push(seed);
                values.push(seed + 1);
                values.push(seed + 2);
                values.push(seed + 3);

                return ((values[0] + values[1]) + values[2]) + values[3];
            };

            const main = (): void => {
                console.log(build(1));
            };
        "#,
        "fused-array-pushes",
    );
    assert!(
        !ir.contains("tyrus_array_push"),
        "expected the pushes to be fused into the literal, got:\n{ir}"
    );
}

#[test]
fn keeps_array_growth_when_an_element_reads_the_array() {
    // The falsifying half: the same shape with one element reading the array it
    // is being pushed into must keep going through `tyrus_array_push`, because
    // the literal would evaluate that read before the array exists.
    let ir = compile_to_ir(
        r#"
            const build = (seed: i32): i32 => {
                let values: i32[] = [];
                values.push(seed);
                values.push(values[0] + 1);

                return values[0] + values[1];
            };

            const main = (): void => {
                console.log(build(1));
            };
        "#,
        "unfused-array-pushes",
    );
    assert!(
        ir.contains("tyrus_array_push"),
        "expected the self-reading push to survive, got:\n{ir}"
    );
}

#[test]
fn emits_boyer_moore_study_result_with_owned_arrays() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-boyer-moore-info-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { BoyerMooreInfo, StringSearchInfo, boyerMooreInfo } from "tyrus:algorithm";

            function main(): void {
                const info: BoyerMooreInfo = boyerMooreInfo("ababa", "aba");
                console.log(info.matches, info.badCharacterTable, info.appliedShifts);
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-boyer-moore-info-{}",
        std::process::id()
    ));
    compile(
        &program,
        "boyer_moore_info",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_algorithm_boyer_moore_info"), "{ir}");
    assert!(ir.contains("boyer.info.output"), "{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_aho_corasick_study_result_with_owned_string_arrays() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-aho-corasick-info-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { AhoCorasickInfo, ahoCorasickInfo } from "tyrus:algorithm";

            function main(): void {
                const info: AhoCorasickInfo = ahoCorasickInfo("ababa", ["aba", "ba"]);
                console.log(info.patterns, info.matches, info.visitedStates);
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-aho-corasick-info-{}",
        std::process::id()
    ));
    compile(
        &program,
        "aho_corasick_info",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_algorithm_aho_corasick_info"), "{ir}");
    assert!(ir.contains("aho.info.output"), "{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn emits_suffix_array_study_result_with_owned_snapshot() {
    let root = std::env::temp_dir().join(format!(
        "tyrus-codegen-suffix-array-info-source-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("main.tyr"),
        r#"
            import { SuffixArrayInfo, suffixArrayInfo } from "tyrus:algorithm";

            function main(): void {
                const info: SuffixArrayInfo = suffixArrayInfo("banana");
                console.log(info.suffixArray, info.comparisonCount, info.comparedByteCount);
            }
        "#,
    )
    .unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = std::env::temp_dir().join(format!(
        "tyrus-codegen-suffix-array-info-{}",
        std::process::id()
    ));
    compile(
        &program,
        "suffix_array_info",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    assert!(ir.contains("@tyrus_suffix_array_info"), "{ir}");
    assert!(ir.contains("suffix_array.info.output"), "{ir}");
    let _ = std::fs::remove_file(output.with_extension("ll"));
    let _ = std::fs::remove_file(output);
    let _ = std::fs::remove_dir_all(root);
}

/// Compiles `source` and returns the LLVM IR, cleaning the artifact up.
fn emitted_ir(name: &str, source: &str) -> String {
    let output = std::env::temp_dir().join(format!("tyrus-codegen-{name}-{}", std::process::id()));
    let program = Parser::from_source(source)
        .unwrap()
        .parse_program()
        .unwrap();
    compile(&program, name, output.to_str().unwrap(), false).unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let _ = std::fs::remove_file(output.with_extension("ll"));
    ir
}

/// The counting loop is the shape `tyrus_core::bounds_check` exists for: the
/// body is only reached when `i < values.length`, so the identical comparison
/// the element access would emit cannot fail.
#[test]
fn a_counting_loop_emits_no_bounds_check_for_its_own_indexing() {
    let ir = emitted_ir(
        "bce_counting_loop",
        r#"
        function sweep(values: i32[]): i32 {
            let sum = 0;
            for (let i: usize = 0; i < values.length; i += 1) {
                sum += values[i];
            }
            return sum;
        }

        function main(): void {
            const values: i32[] = [1, 2, 3];
            console.log(sweep(values));
        }
        "#,
    );
    assert!(
        !ir.contains("array.bounds.error"),
        "the proved access kept its bounds check:\n{ir}"
    );
}

/// A `readonly const` table has its element count written in the source, so a
/// literal index below that count is settled before code generation starts,
/// the type checker already rejects the ones above it with `E0606`.
#[test]
fn a_constant_index_into_a_readonly_const_table_emits_no_bounds_check() {
    let ir = emitted_ir(
        "bce_constant_index",
        r#"
        readonly const TABLE: i32[] = [10, 20, 30, 40];

        function main(): void {
            console.log(TABLE[2]);
        }
        "#,
    );
    assert!(
        !ir.contains("array.bounds.error"),
        "a literal index into a fixed table kept its check:\n{ir}"
    );
}

/// A `const` global nobody can grow is fixed-length for the whole run, which is
/// what the loop rule needed. A loop over one qualifies even though the array
/// is not a binding of the function around the loop.
#[test]
fn a_counting_loop_over_a_const_global_emits_no_bounds_check() {
    let ir = emitted_ir(
        "bce_const_global_loop",
        r#"
        const TABLE: i32[] = [10, 20, 30, 40];

        function main(): void {
            let sum = 0;
            for (let i: usize = 0; i < TABLE.length; i += 1) {
                sum += TABLE[i];
            }
            console.log(sum);
        }
        "#,
    );
    assert!(
        !ir.contains("array.bounds.error"),
        "a loop over a fixed global kept its check:\n{ir}"
    );
}

/// The proof is about the binding, not about arrays in general: an index into
/// something whose length nothing settled keeps its check in the same program.
#[test]
fn an_index_into_a_mutable_array_keeps_its_bounds_check() {
    let ir = emitted_ir(
        "bce_constant_index_unproved",
        r#"
        readonly const TABLE: i32[] = [10, 20, 30, 40];

        function main(): void {
            let values: i32[] = [1, 2];
            values.push(3);
            console.log(TABLE[2] + values[1]);
        }
        "#,
    );
    assert_eq!(
        ir.matches("array.bounds.valid:").count(),
        1,
        "expected exactly the mutable array to keep a check:\n{ir}"
    );
}

/// Only the proved access loses its check. An index the loop says nothing about
/// keeps one, in the same program.
#[test]
fn an_unproved_index_keeps_its_bounds_check() {
    let ir = emitted_ir(
        "bce_unproved_index",
        r#"
        function pick(values: i32[], slot: usize): i32 {
            return values[slot];
        }

        function sweep(values: i32[]): i32 {
            let sum = 0;
            for (let i: usize = 0; i < values.length; i += 1) {
                sum += values[i];
            }
            return sum;
        }

        function main(): void {
            const values: i32[] = [1, 2, 3];
            console.log(sweep(values) + pick(values, 0));
        }
        "#,
    );
    assert!(
        ir.contains("array.bounds.error"),
        "an index nothing proves must keep its check:\n{ir}"
    );
    // The proved one is still gone: one check remains, not two.
    assert_eq!(
        ir.matches("array.bounds.valid:").count(),
        1,
        "expected exactly the unproved access to keep a check:\n{ir}"
    );
}

/// Growing the array inside the loop invalidates the length the condition
/// tested, so the check has to stay.
#[test]
fn growing_the_array_inside_the_loop_keeps_the_bounds_check() {
    let ir = emitted_ir(
        "bce_growing_array",
        r#"
        function sweep(): i32 {
            let values: i32[] = [1, 2, 3];
            let sum = 0;
            for (let i: usize = 0; i < values.length; i += 1) {
                values.push(1);
                sum += values[i];
            }
            return sum;
        }

        function main(): void {
            console.log(sweep());
        }
        "#,
    );
    assert!(
        ir.contains("array.bounds.error"),
        "a loop that grows its own array must keep the check:\n{ir}"
    );
}

/// Writing an element goes through a different emission path than reading one,
/// and both consult the same proof.
#[test]
fn a_counting_loop_emits_no_bounds_check_when_it_writes_elements() {
    let ir = emitted_ir(
        "bce_element_write",
        r#"
        function double(): i32 {
            let values: i32[] = [1, 2, 3];
            for (let i: usize = 0; i < values.length; i += 1) {
                values[i] = values[i] * 2;
            }
            return values[0];
        }

        function main(): void {
            console.log(double());
        }
        "#,
    );
    assert!(
        ir.contains("array.bounds.error"),
        "the `values[0]` after the loop is not proved and must keep its check:\n{ir}"
    );
    assert_eq!(
        ir.matches("array.bounds.valid:").count(),
        1,
        "both accesses inside the loop must lose their check:\n{ir}"
    );
}

#[test]
fn a_string_array_held_by_an_object_is_released_deeply() {
    // An array literal records its release plan at construction: `Deep` when
    // its elements are allocations, `Buffer` when they are `.rodata` pointers.
    // `[]` has no elements, so it recorded `Buffer`, and a later `push` of a
    // computed string made that answer wrong, leaving the element to leak. A
    // plain local escapes this because mutating one promotes its own runtime
    // ownership mode; an array inside an object has no such slot, so the plan
    // is the only answer it gets.
    //
    // A `string[]` now records `Deep` regardless, which is safe for static
    // elements because `TyrusString::release` returns immediately for a value
    // that does not own its buffer. The deep release is what this asserts;
    // `tests/leaks/clean/push-computed-string-into-an-object-field-array.tyr`
    // asserts that it actually reaches zero bytes.
    let ir = compile_to_ir(
        r#"
        interface Bucket {
            labels: string[];
        }

        const main = (): void => {
            let bucket: Bucket = { labels: [] };
            bucket.labels.push("key".toUpperCase());
            console.log(bucket.labels[0]);
        };
        "#,
        "object-field-string-array-deep-release",
    );
    assert!(
        ir.contains("@tyrus_array_drop_string_contents"),
        "expected the object's string array to be released deeply:\n{ir}"
    );
}

#[test]
fn a_literal_of_static_strings_in_an_object_still_frees_only_once() {
    // The other half of the same change, and the one that would be corruption
    // rather than a leak if the reasoning were wrong: releasing a literal of
    // `.rodata` strings deeply must free the buffer and leave the elements
    // alone. That is the runtime's job, each element reports that it owns
    // nothing, so the IR is the same single deep release either way.
    let ir = compile_to_ir(
        r#"
        interface Bucket {
            labels: string[];
        }

        const main = (): void => {
            let bucket: Bucket = { labels: ["alpha", "beta"] };
            console.log(bucket.labels[1]);
        };
        "#,
        "object-field-static-string-array",
    );
    assert_eq!(
        ir.matches("call void @tyrus_array_drop_string_contents")
            .count(),
        1,
        "expected exactly one deep release of the static literal:\n{ir}"
    );
}

#[test]
fn an_owned_temporary_in_an_await_free_async_statement_is_released() {
    // Inside an `async` function `record_owned_native_result` used to be a
    // no-op for every statement, so a temporary consumed by a borrowing
    // operation had nobody to release it: the frame never took it, and the
    // statement-end sweep that releases exactly this synchronously was off.
    //
    // The blanket rule only ever protected a value moved into the heap frame
    // across a suspension. This statement contains no `await`, so it is emitted
    // as straight-line code in a single state-machine block and the sweep
    // dominates the concatenation it allocated.
    //
    // `tests/leaks/clean/async-owned-temporary-never-bound.tyr` asserts that
    // this and its four sibling shapes actually reach zero bytes.
    let ir = compile_to_ir(
        r#"
        export async function main(): Promise<void> {
            const base: string = "payload";
            const total: usize = (base + "!").length;
            console.log(total);
        }
        "#,
        "async-owned-temporary-never-bound",
    );
    assert!(
        ir.contains("@tyrus_string_release_buffer"),
        "expected the discarded concatenation to be released:\n{ir}"
    );
}

#[test]
fn a_move_hands_the_release_to_the_destination_binding() {
    // `let xs = src;` copies the array header and shares the buffer, so exactly
    // one of the two names may release it. The release used to stay with the
    // source, which is invisible until one of them reallocates: `push` frees the
    // old buffer, `xs` gets a new one, and scope exit then frees `src`'s stale
    // pointer. ASan reported that as a double free, and the checker's `E0382`
    // guarantees `src` is never read again, so the destination is the only
    // sound survivor.
    //
    // `tests/leaks/clean/array-moved-into-a-mutable-binding.tyr` asserts the
    // same thing by measurement, across `i32[]`, `string[]` and a global source.
    let ir = compile_to_ir(
        r#"
        const main = (): void => {
            const src: i32[] = [2, 3, 5];
            let xs: i32[] = src;
            xs.push(9);
            console.log(xs.length);
        };
        "#,
        "array-move-release-transfer",
    );
    assert!(
        ir.contains("drop.copy.array = load { ptr, i64, i64 }, ptr %xs"),
        "expected the destination binding to own the release:\n{ir}"
    );
    assert!(
        !ir.contains("drop.copy.array = load { ptr, i64, i64 }, ptr %src"),
        "expected the moved-from source to release nothing:\n{ir}"
    );
}

#[test]
fn a_global_const_table_needs_no_run_time_construction() {
    // A global `const` array used to be built by the top of `main`: a `malloc`,
    // one store per element, and a `free` at the end. None of it is necessary
    // for a value that is constant, deeply immutable and known now, the buffer
    // becomes a constant global the loader maps read-only, and the header a
    // constant pointing at it.
    //
    // The gate is `escape_analysis::analyze_constant_global_arrays`, which
    // reuses the containment question: what survives it is indexing and reading
    // `.length`, neither of which can move or grow the buffer. A `.rodata`
    // pointer reaching `free` or `realloc` is a fault, not a leak, so the
    // analysis errs toward refusing.
    let ir = compile_to_ir(
        r#"
        const PRIMES: i32[] = [2, 3, 5, 7];

        const main = (): void => {
            console.log(PRIMES[2]);
            console.log(PRIMES.length);
        };
        "#,
        "constant-global-array-promotion",
    );
    assert!(
        ir.contains("private unnamed_addr constant [4 x i32] [i32 2, i32 3, i32 5, i32 7]"),
        "expected the table itself to be a constant global:\n{ir}"
    );
    assert!(
        ir.contains(".data, i64 4, i64 4 }"),
        "expected a constant header pointing at the table:\n{ir}"
    );
    let main_body = ir
        .split("define i32 @main()")
        .nth(1)
        .expect("a main definition");
    let main_body = main_body.split("\n}").next().expect("a closing brace");
    assert!(
        !main_body.contains("@malloc"),
        "expected no run-time construction of the table:\n{main_body}"
    );
    assert!(
        !main_body.contains("@free"),
        "expected nothing to release a table that was never allocated:\n{main_body}"
    );
}

#[test]
fn no_scratch_slot_is_reserved_inside_a_loop() {
    // LLVM only reuses a stack slot when its `alloca` is in the entry block. An
    // `alloca` emitted where the caller happens to stand reserves fresh space on
    // every pass, so a long-running loop walks off the end of the stack: a loop
    // calling `split` crashed at 400,000 iterations and survived 200,000, with a
    // flat heap the whole way, and AddressSanitizer named it `stack-overflow`.
    //
    // The fix is `entry_alloca`, which already existed for exactly this; the
    // sites had drifted back to `build_alloca`. Only the reservation moves, a
    // store that resets the slot stays where it was, so each iteration still
    // starts from a cleared value.
    //
    // This asserts the property rather than the sites, because there are still
    // hundreds of `build_alloca` calls across code generation and any of them
    // can reintroduce it. Every construct below was one that failed.
    let ir = compile_to_ir(
        r#"
        interface Point { x: i32; y: i32; }

        const main = (): void => {
            let acc: usize = 0;
            for (let round: i32 = 0; round < 4; round += 1) {
                const label: string = `item-${round}`;
                acc += label.split("-").length + label.chars().length;
                acc += label.toUpperCase().length + label.trim().length;
                acc += label.replace("i", "y").length;
                const numbers: i32[] = [5, 3, 1, 4];
                acc += numbers.map((x: i32): i32 => x + 1).length;
                acc += numbers.filter((x: i32): boolean => x > 1).length;
                acc += numbers.reduce((a: i32, b: i32): i32 => a + b, 0) as usize;
                acc += numbers.toSorted().length;
                acc += numbers.toReversed().length;
                acc += numbers.slice(1).length;
                acc += numbers.concat([9]).length;
                acc += label.split("-").join(",").length;
                acc += numbers.indexOf(3) as usize;
                const point: Point = { x: round, y: round };
                acc += (point.x + point.y) as usize;
                const maybe: string? = "x";
                acc += (maybe ?? "").length;
                acc += numbers.some((x: i32): boolean => x > 3) ? 1 : 0;
                acc += numbers.findIndex((x: i32): boolean => x > 3) as usize;
            }
            console.log(acc);
        };
        "#,
        "no-scratch-slot-inside-a-loop",
    );
    let mut offenders = Vec::new();
    for definition in ir.split("\ndefine ").skip(1) {
        let name = definition
            .split('(')
            .next()
            .unwrap_or("")
            .split_whitespace()
            .last()
            .unwrap_or("<unnamed>")
            .to_string();
        let body = definition.split("\n}").next().unwrap_or("");
        let mut block = "entry".to_string();
        for line in body.lines() {
            let trimmed = line.trim_end();
            if let Some(label) = trimmed.strip_suffix(':') {
                if !label.contains(char::is_whitespace) {
                    block = label.to_string();
                }
            } else if let Some(label) = trimmed.split_once(":").map(|(head, _)| head) {
                if !label.is_empty()
                    && !label.starts_with(' ')
                    && trimmed.contains("; preds =")
                    && !label.contains(char::is_whitespace)
                {
                    block = label.to_string();
                }
            }
            if line.contains(" = alloca ") && block != "entry" {
                offenders.push(format!("{name} [{block}] {}", line.trim()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "these stack slots are reserved outside the entry block, so a loop \
         around them grows the stack every iteration:\n{}",
        offenders.join("\n")
    );
}

/// A runtime helper cannot be both pure-and-total and pure-but-aborting, and a
/// name in neither table silently gets no attributes at all, so the tables
/// overlapping would mean one of the two claims is wrong about the same body.
#[test]
fn the_described_runtime_tables_do_not_overlap() {
    let tables: [(&str, &[&str]); 3] = [
        ("pure-total", crate::core::PURE_TOTAL_RUNTIME_FNS),
        ("reading-total", crate::core::READING_TOTAL_RUNTIME_FNS),
        ("pure-aborting", crate::core::PURE_ABORTING_RUNTIME_FNS),
    ];
    for (index, (left_name, left)) in tables.iter().enumerate() {
        for (right_name, right) in tables.iter().skip(index + 1) {
            let overlap: Vec<_> = left.iter().filter(|name| right.contains(name)).collect();
            assert!(
                overlap.is_empty(),
                "described by both {left_name} and {right_name}: {overlap:?}"
            );
        }
    }
}

/// Every name in the two tables is a claim about a body in `tyrus-runtime`. A
/// renamed or deleted helper would leave the claim behind, pointing at nothing:
/// harmless for the rename (the attribute is simply never emitted) but a lie
/// waiting to be re-attached if the name is ever reused for something impure.
///
/// This reads the runtime sources rather than linking against them, because the
/// question is about the *name* the code generator writes into the IR, which is
/// exactly what a `#[no_mangle] extern "C"` definition publishes.
#[test]
fn every_described_runtime_helper_is_defined_in_the_runtime_crate() {
    let runtime_src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tyrus-runtime/src")
        .canonicalize()
        .expect("runtime sources");
    let mut sources = String::new();
    for entry in std::fs::read_dir(&runtime_src).expect("read runtime src") {
        let path = entry.expect("dir entry").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            sources.push_str(&std::fs::read_to_string(&path).expect("read source"));
        }
    }
    let missing: Vec<_> = crate::core::PURE_TOTAL_RUNTIME_FNS
        .iter()
        .chain(crate::core::READING_TOTAL_RUNTIME_FNS)
        .chain(crate::core::PURE_ABORTING_RUNTIME_FNS)
        .filter(|name| !sources.contains(&format!("fn {name}(")))
        .collect();
    assert!(
        missing.is_empty(),
        "described but not defined in tyrus-runtime: {missing:?}"
    );
}

/// `splice` with an insertion argument builds a temporary array for the inserted
/// elements, and the runtime clones what it inserts, so that temporary is still
/// owned by the caller afterwards.
///
/// Inside an async function the same literal is also registered as a pending
/// owned native result, and that cleanup releases every element and frees the
/// buffer. Both used to run: the generic one then walked a buffer the splice
/// branch had already freed and called `release` on whatever the allocator had
/// left there. The corpus reported it as corruption rather than a leak, so the
/// fast backend never saw it; valgrind and AddressSanitizer both landed on
/// `TyrusString::release`.
#[test]
fn an_async_splice_cleans_its_inserted_temporary_exactly_once() {
    let ir = emitted_ir(
        "async_splice_single_cleanup",
        r#"
        async function exercise(): Promise<usize> {
            let mutated: string[] = ["charlie", "bravo", "alpha"];
            const removed: string[] = mutated.splice(1, 1, "delta");
            return removed[0].length;
        }

        const main = async (): Promise<void> => {
            const n: usize = await exercise();
            console.log(n);
        };
        "#,
    );
    let block = ir
        .split("array.splice.ok:")
        .nth(1)
        .unwrap_or_else(|| panic!("no `array.splice.ok` block in:\n{ir}"))
        .split("\n\n")
        .next()
        .unwrap()
        .to_string();
    assert!(
        !block.contains("@free(ptr %array_splice_inserted_data)"),
        "the splice branch must not free the inserted buffer itself; the generic \
         cleanup owns it: {block}"
    );
    assert_eq!(
        block.matches("@tyrus_array_drop_string_contents").count(),
        1,
        "the inserted temporary must be dropped exactly once, by the generic \
         pending-owned-native-result cleanup: {block}"
    );
}

/// An array literal element named by a binding is not a temporary the literal
/// can claim: the binding's own cleanup still releases it. Storing the value
/// as-is gave one allocation two owners, and they disagreed the moment the
/// array outlived the binding, `return [v]` had the callee release `v` at
/// scope end and the caller release the same element when it dropped the array
/// it received, which valgrind reported as an invalid read inside
/// `TyrusString::release`.
///
/// Taking a reference of its own is what the counted buffer is for.
#[test]
fn an_array_literal_takes_its_own_reference_to_a_named_string_element() {
    let ir = emitted_ir(
        "array_literal_shares_named_element",
        r#"
        function makeArr(): string[] {
            const v: string = "b".toUpperCase();
            return [v];
        }

        function main(): void {
            const arr: string[] = makeArr();
            console.log(arr.length);
        }
        "#,
    );
    let body = ir
        .split("\ndefine ")
        .find(|body| {
            body.lines()
                .next()
                .is_some_and(|line| line.contains("makeArr"))
        })
        .unwrap_or_else(|| panic!("no `makeArr` in:\n{ir}"));
    assert!(
        body.contains("@tyrus_string_share"),
        "the literal must take its own reference to `v`: {body}"
    );
}

/// A union whose every variant is a literal type needs no payload: the tag does
/// not merely say which variant is live, it says what the value is. Sized by
/// the largest variant, the payload of a string-literal union was 16 bytes,
/// which the tag rounded up to 24; the union is now one byte.
#[test]
fn a_union_of_literal_types_carries_no_payload() {
    let ir = emitted_ir(
        "union_literal_payload_free",
        r#"
        type Status = "active" | "inactive" | "pending";

        interface Row {
            id: i32;
            status: Status;
        }

        function main(): void {
            const row: Row = { id: 1, status: "pending" };
            console.log(row.status);
        }
        "#,
    );
    assert!(
        ir.contains("{ i8, [0 x i64] }"),
        "expected a payload-free union:\n{ir}"
    );
    assert!(
        !ir.contains("{ i8, [2 x i64] }"),
        "the string payload should be gone:\n{ir}"
    );
}

/// One non-literal variant puts the payload back: the tag no longer says what
/// the value is, only where to read it from.
#[test]
fn a_union_with_a_non_literal_variant_keeps_its_payload() {
    let ir = emitted_ir(
        "union_mixed_payload",
        r#"
        type Mixed = i32 | "none";

        function main(): void {
            const value: Mixed = 42;
            console.log(value);
        }
        "#,
    );
    assert!(
        ir.contains("{ i8, [1 x i64] }") || ir.contains("{ i8, [2 x i64] }"),
        "a union with a real variant must keep a payload:\n{ir}"
    );
}

/// Matching a literal against a union subject compares the tag. It used to
/// reach for `into_int_value()` on the union struct and panic the compiler,
/// which is what `match` and `switch` over any union did.
#[test]
fn matching_a_union_compares_its_tag() {
    let ir = emitted_ir(
        "union_match_tag",
        r#"
        type Status = "active" | "inactive" | "pending";

        function code(status: Status): i32 {
            match (status) {
                "active" => {
                    return 1;
                }
                "inactive" => {
                    return 2;
                }
                _ => {
                    return 3;
                }
            }
        }

        function main(): void {
            console.log(code("inactive"));
        }
        "#,
    );
    assert!(
        ir.contains("match.union.tag"),
        "expected a tag comparison for the union subject:\n{ir}"
    );
    assert!(
        !ir.contains("call i32 @memcmp"),
        "matching a literal union must not compare text:\n{ir}"
    );
}
/// A capture must not deadlock on the size of what it captures.
///
/// A pipe holds about 64 KB. Draining it only after the program returned meant
/// a program printing more than that filled the buffer and blocked forever on
/// its next write, with nobody left to read: the REPL hung permanently on any
/// evaluation with enough output, and no amount of waiting recovered it. The
/// fix reads the pipe on a thread of its own while the program runs.
///
/// The size is deliberately twice the buffer, so the test fails by hanging
/// rather than by an assertion if the reader ever goes away again.
#[test]
fn a_capture_larger_than_the_pipe_buffer_completes() {
    let chunk = "x".repeat(1024) + "\n";
    let captured = crate::core::capture_stdout(|| unsafe {
        for _ in 0..128 {
            libc::write(1, chunk.as_ptr().cast(), chunk.len());
        }
    })
    .expect("capture must succeed");
    assert!(
        captured.len() >= 128 * 1025,
        "expected the whole write back, got {} bytes",
        captured.len()
    );
}

/// A panic inside the captured program must not leave stdout redirected.
///
/// Without the restore guard, descriptor 1 kept pointing at a pipe nobody was
/// reading for the rest of the process, every later `println!` vanished, and
/// the cause was nowhere near where the output stopped appearing.
#[test]
fn a_panic_inside_a_capture_still_restores_stdout() {
    let panicked = std::panic::catch_unwind(|| {
        let _ = crate::core::capture_stdout(|| panic!("inside the capture"));
    });
    assert!(panicked.is_err(), "the panic must propagate");

    let after = crate::core::capture_stdout(|| unsafe {
        let text = "still here\n";
        libc::write(1, text.as_ptr().cast(), text.len());
    })
    .expect("capture must succeed");
    assert!(
        after.contains("still here"),
        "stdout was not restored, got {after:?}"
    );
}

#[test]
fn a_declared_interface_is_stored_widest_field_first() {
    let source = r#"
        interface Padded {
            flag: boolean;
            id: i64;
            small: u8;
            amount: f64;
            ok: boolean;
            count: i32;
        }

        function main(): void {
            const row: Padded = {
                flag: true,
                id: 1,
                small: 2,
                amount: 0.5,
                ok: false,
                count: 3,
            };
            console.log(row.id, row.count, row.small);
        }
    "#;
    let ir = compile_to_ir(source, "struct-storage-order");
    // Written flag/id/small/amount/ok/count, which pads out to forty bytes.
    // Stored widest-alignment-first it is twenty-four, and the fields that
    // share an alignment keep the order they were written in.
    assert!(
        ir.contains("{ i64, double, i32, i1, i8, i1 }"),
        "expected the packed storage order, got:\n{ir}"
    );
    assert!(
        !ir.contains("{ i1, i64, i8, double, i1, i32 }"),
        "the declared order is still being used as the layout:\n{ir}"
    );
}

#[test]
fn mapped_readonly_objects_keep_their_source_interface_storage_layout() {
    let source = r#"
        interface Address {
            city: string;
        }

        interface User {
            name: string;
            tags: string[];
            address: Address;
        }

        const makeUser = (): User => ({
            name: "Ada",
            tags: ["admin", "dev"],
            address: { city: "Rio" },
        });

        function main(): void {
            const frozen: Readonly<User> = makeUser();
            console.log(frozen.tags.length, frozen.name);
        }
    "#;
    let ir = compile_to_ir(source, "readonly-object-storage-order");
    let storage = "{ { ptr, i64, i64 }, { ptr, i64 }, { { ptr, i64 } } }";
    assert!(
        ir.contains(storage),
        "mapped readonly objects must use the interface storage order, got:\n{ir}"
    );
    assert!(
        !ir.contains("{ { ptr, i64 }, { ptr, i64, i64 }, { { ptr, i64 } } }"),
        "mapped readonly objects used their declared order instead of the ABI layout:\n{ir}"
    );
}

#[test]
fn a_native_interface_keeps_the_field_order_the_runtime_agrees_on() {
    let context = Context::create();
    let mut codegen = Codegen::new(&context, "native-layout", false, CompileTarget::Native);

    // `BatteryInfo` is `{ level: f32, charging: boolean, timeToFull: u32?,
    // timeToEmpty: u32? }`, and sorting it would put the two pointers first.
    // The `#[repr(C)]` struct the runtime writes through this pointer would
    // then be read one field out of step, silently, because a struct read at
    // the wrong offset does not fail, it just answers with the neighbour.
    let native: Vec<String> = codegen.interfaces["BatteryInfo"]
        .iter()
        .map(|field| field.name.clone())
        .collect();
    assert_eq!(native, ["level", "charging", "timeToFull", "timeToEmpty"]);

    // The same fields under a name the runtime does not know are permuted, so
    // this is the gate doing the work rather than the sort finding nothing.
    let fields = codegen.interfaces["BatteryInfo"].clone();
    codegen.register_interface("UserBattery".to_string(), fields);
    let permuted: Vec<String> = codegen.interfaces["UserBattery"]
        .iter()
        .map(|field| field.name.clone())
        .collect();
    assert_eq!(permuted, ["timeToFull", "timeToEmpty", "level", "charging"]);

    // And the declared order is still recoverable, for the paths that show the
    // fields to a reader.
    let declared: Vec<String> = codegen
        .declared_fields(&Type::Named("UserBattery".to_string()))
        .unwrap()
        .iter()
        .map(|field| field.name.clone())
        .collect();
    assert_eq!(declared, ["level", "charging", "timeToFull", "timeToEmpty"]);
}

#[test]
fn emits_contained_array_repeat_in_stack_storage() {
    let ir = compile_to_ir(
        r#"
        function main(): void {
            const xs: i32[] = [0; 5];
            console.log(xs.length);
        }
        "#,
        "array_repeat_loop",
    );
    assert!(
        ir.contains("array_repeat_data_stack"),
        "contained array repeat should use stack storage:\n{ir}"
    );
    assert!(
        !ir.contains("array_allocation_size"),
        "contained array repeat must not emit a heap allocation:\n{ir}"
    );
    assert!(
        ir.contains("store i32 0"),
        "array repeat should store each element:\n{ir}"
    );
    assert!(
        ir.contains("i64 5"),
        "array repeat should set length and capacity to 5:\n{ir}"
    );
}

#[test]
fn emits_array_repeat_with_constant_count_expression() {
    let ir = compile_to_ir(
        r#"
        function main(): void {
            const xs: i32[] = [0; 1 + 2];
            console.log(xs.length);
        }
        "#,
        "array_repeat_constant_count",
    );
    assert!(
        ir.contains("i64 3"),
        "array repeat should evaluate its constant count before codegen:\n{ir}"
    );
}

#[test]
fn emits_array_repeat_string_value_with_clone() {
    let ir = compile_to_ir(
        r#"
        function main(): void {
            const xs: string[] = ["a"; 3];
            console.log(xs.length);
        }
        "#,
        "array_repeat_string",
    );
    // String literals are static references (mode bit set), no deep clone needed.
    // The IR stores the same literal pointer into all slots.
    assert!(
        ir.contains("getelementptr") && ir.contains("store { ptr, i64 }"),
        "array repeat of string literals should store the same literal pointer:\n{ir}"
    );
}

#[test]
fn emits_array_repeat_nested_with_deep_clone() {
    let ir = compile_to_ir(
        r#"
        function main(): void {
            const inner: i32[] = [0; 3];
            const matrix: i32[][] = [inner; 2];
            console.log(matrix.length);
        }
        "#,
        "array_repeat_nested",
    );
    assert!(
        ir.contains("tyrus_array_clone_owned"),
        "array repeat of arrays should use deep clone:\n{ir}"
    );
}

#[test]
fn emits_toggle_native_call() {
    let ir = compile_to_ir(
        r#"
            function main(): void {
                let values: i32[] = [1, 2, 3];
                const result: i32[] = values.toggle(4);
                console.log(result.length);
            }
        "#,
        "toggle_basic",
    );
    assert!(
        ir.contains("tyrus_array_toggle"),
        "toggle must call tyrus_array_toggle:\n{ir}"
    );
}

#[test]
fn emits_toggle_with_key_native_call() {
    let ir = compile_to_ir(
        r#"
            interface Item {
                id: i32;
                name: string;
            }
            function main(): void {
                let items: Item[] = [];
                const result: Item[] = items.toggle({ id: 1, name: "a" }, "id");
                console.log(result.length);
            }
        "#,
        "toggle_key",
    );
    assert!(
        ir.contains("tyrus_array_toggle"),
        "toggle with key must call tyrus_array_toggle:\n{ir}"
    );
}

#[test]
fn emits_toggle_all_native_call() {
    let ir = compile_to_ir(
        r#"
            function main(): void {
                let values: i32[] = [1, 2, 3];
                const result: i32[] = values.toggleAll([2, 4]);
                console.log(result.length);
            }
        "#,
        "toggle_all",
    );
    assert!(
        ir.contains("tyrus_array_toggle_all"),
        "toggleAll must call tyrus_array_toggle_all:\n{ir}"
    );
}

#[test]
fn emits_toggle_on_string_array() {
    let ir = compile_to_ir(
        r#"
            function main(): void {
                let names: string[] = ["alice", "bob"];
                const result: string[] = names.toggle("charlie");
                console.log(result.length);
            }
        "#,
        "toggle_string",
    );
    assert!(
        ir.contains("tyrus_array_toggle"),
        "toggle on string array must call tyrus_array_toggle:\n{ir}"
    );
}

#[test]
fn toggle_does_not_mutate_receiver() {
    let ir = compile_to_ir(
        r#"
            function main(): void {
                let values: i32[] = [1, 2, 3];
                const result: i32[] = values.toggle(2);
                console.log(values.length);
                console.log(result.length);
            }
        "#,
        "toggle_no_mutate",
    );
    assert!(
        ir.contains("tyrus_array_toggle"),
        "toggle must call tyrus_array_toggle:\n{ir}"
    );
    assert!(
        !ir.contains("tyrus_array_push"),
        "toggle must not use push (non-mutating):\n{ir}"
    );
    assert!(
        !ir.contains("tyrus_array_pop"),
        "toggle must not use pop (non-mutating):\n{ir}"
    );
}

#[test]
fn emits_toggle_on_object_array() {
    let ir = compile_to_ir(
        r#"
            interface Item {
                id: i32;
                name: string;
            }
            function main(): void {
                let items: Item[] = [
                    { id: 1, name: "a" },
                    { id: 2, name: "b" },
                ];
                const result: Item[] = items.toggle({ id: 3, name: "c" });
                console.log(result.length);
            }
        "#,
        "toggle_object",
    );
    assert!(
        ir.contains("tyrus_array_toggle"),
        "toggle on object array must call tyrus_array_toggle:\n{ir}"
    );
    assert!(
        ir.contains("tyrus_array_toggle(ptr"),
        "object toggle must be emitted with the 7-argument signature:\n{ir}"
    );
}

#[test]
fn encoding_guards_only_throwing_targets_and_bounds_uncaught_messages() {
    let encoders = compile_to_ir(
        r#"
        import { base64, hex, radix, utf8 } from "tyrus:encoding";
        function main(): void {
            const bytes: u8[] = utf8.encode("abc");
            console.log(hex.encode(bytes));
            console.log(base64.encode(bytes));
            console.log(utf8.decodeLossy(bytes));
            console.log(radix.format(255, 16));
        }
    "#,
        "encoding-non-throwing",
    );
    assert!(encoders.contains("tyrus_encoding_hex_encode"), "{encoders}");
    assert!(
        !encoders.contains("tyrus_encoding_take_error")
            && !encoders.contains("tyrus_encoding_clear_error"),
        "encoders, lossy decoders, and radix.format never throw, so they must not read the error slot:\n{encoders}"
    );

    let strict = compile_to_ir(
        r#"
        import { EncodingError, utf8 } from "tyrus:encoding";
        function decode(bytes: u8[]): string throws EncodingError {
            return utf8.decode(bytes);
        }
        function main(): void {
            try {
                console.log(decode([255]));
            } catch (error: EncodingError) {
                console.log(error.code);
            }
        }
    "#,
        "encoding-strict-throw",
    );
    assert!(strict.contains("tyrus_encoding_take_error"), "{strict}");
    assert!(
        strict.contains("uncaught exception: EncodingError (%.*s): %.*s"),
        "an uncaught EncodingError must print its code and message:\n{strict}"
    );
    assert!(
        !strict.contains("uncaught exception: %s"),
        "a string has no terminator, so the abort line must bound every read:\n{strict}"
    );
}

#[test]
fn uncaught_native_errors_print_their_code_or_message() {
    // Native functions such as `trash` resolve through the module loader, so
    // this goes through `load_program` rather than parsing the file alone.
    let source = r#"
        import { OsError, trash } from "tyrus:os";
        import { rand } from "tyrus:crypto";
        import { FsError, readFileSync } from "tyrus:fs";
        function main(): void {
            try {
                trash("/tmp/tyrus-missing-trash-target");
            } catch (error: OsError) {
                console.log(error.code);
            }
            try {
                const bytes: u8[] = rand.randomBytes(4);
                console.log(bytes.length);
            } catch (error: Error) {
                console.log(error.message);
            }
            try {
                const text: string = readFileSync("missing.txt");
                console.log(text);
            } catch (error: FsError) {
                console.log(error.code);
            }
        }
    "#;
    let root = std::env::temp_dir().join(format!(
        "tyrus-uncaught-native-errors-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("main.tyr"), source).unwrap();
    let program = tyrus_core::module_loader::load_program(&root.join("main.tyr"), None).unwrap();
    let output = root.join("uncaught_native_errors");
    compile(
        &program,
        "uncaught_native_errors",
        output.to_str().unwrap(),
        false,
    )
    .unwrap();
    let ir = std::fs::read_to_string(output.with_extension("ll")).unwrap();
    let _ = std::fs::remove_dir_all(&root);
    for line in [
        "uncaught exception: OsError (%.*s): %.*s",
        "uncaught exception: FsError (%.*s): %.*s",
        "uncaught exception: Error: %.*s",
    ] {
        assert!(ir.contains(line), "missing abort line `{line}`:\n{ir}");
    }
    assert!(
        !ir.contains("throw.generic"),
        "native errors must never fall back to `<error>`:\n{ir}"
    );
}

#[test]
fn emits_stream_capability_methods_through_the_native_abi() {
    let ir = compile_to_ir(
        r#"
        import { DuplexStream, ReadableStream, TransformStream, WritableStream } from "tyrus:stream";

        function read(source: ReadableStream<u8[]>): Promise<u8[]?> {
            return source.read();
        }

        function write(destination: WritableStream<u8[]>, chunk: u8[]): Promise<void> {
            return destination.write(chunk);
        }

        function pipe(source: ReadableStream<u8[]>, destination: WritableStream<u8[]>): Promise<void> {
            return source.pipeTo(destination);
        }

        function closeRead(source: ReadableStream<u8[]>): Promise<void> {
            return source.close();
        }

        function closeWrite(destination: WritableStream<u8[]>): Promise<void> {
            return destination.close();
        }

        function inspectDuplex(stream: DuplexStream<u8[], string>): Promise<void> {
            const readable: ReadableStream<u8[]> = stream.readable;
            const writable: WritableStream<string> = stream.writable;
            return stream.close();
        }

        function inspectTransform(stream: TransformStream<string, u8[]>): Promise<void> {
            const readable: ReadableStream<u8[]> = stream.readable;
            const writable: WritableStream<string> = stream.writable;
            return stream.close();
        }


        function main(): void {}
        "#,
        "stream_capability_methods",
    );
    for symbol in [
        "tyrus_readable_stream_read",
        "tyrus_writable_stream_write",
        "tyrus_readable_stream_pipe_to",
        "tyrus_readable_stream_close",
        "tyrus_writable_stream_close",
        "tyrus_duplex_stream_readable",
        "tyrus_duplex_stream_writable",
        "tyrus_duplex_stream_close",
        "tyrus_transform_stream_readable",
        "tyrus_transform_stream_writable",
        "tyrus_transform_stream_close",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` dispatch:\n{ir}");
    }
    assert!(
        ir.contains("stream.write.bytes"),
        "byte-array writes must account capacity from the array length:\n{ir}"
    );
}

#[test]
fn emits_a_writable_http_reply_stream_through_the_native_abi() {
    let ir = compile_module_to_ir(
        r#"
        import { createRouter, HttpReply, HttpRouter, HttpStatus, StreamBody } from "tyrus:http";
        import { WritableStream } from "tyrus:stream";

        const app: HttpRouter = createRouter();

        app.get("/bytes", {
            response: { 200: StreamBody },
            handler: async (request, reply): Promise<void> => {
                const body: WritableStream<u8[]> = reply.status(HttpStatus.Ok).stream();
                await body.write([0, 255]);
                await body.close();
            },
        });

        function main(): void {}
        "#,
        "http_reply_writable_stream",
    );
    assert!(
        ir.contains("tyrus_http_reply_writable_stream"),
        "reply.stream must open its writable HTTP body through the native ABI:\n{ir}"
    );
}

#[test]
fn emits_stream_adapters_and_methods_through_import_aliases() {
    let ir = compile_module_to_ir(
        r#"
        import { FsError, readFileStream as openInput, writeFileStream as openOutput } from "tyrus:fs";
        import { ReadableStream as InputStream, WritableStream as OutputStream } from "tyrus:stream";

        async function copy(sourcePath: string, destinationPath: string): Promise<void> throws FsError {
            const source: InputStream<u8[]> = openInput(sourcePath);
            const destination: OutputStream<u8[]> = openOutput(destinationPath);
            await source.pipeTo(destination);
        }

        function main(): void {}
        "#,
        "stream_import_aliases",
    );
    for symbol in [
        "tyrus_fs_read_file_stream",
        "tyrus_fs_write_file_stream",
        "tyrus_readable_stream_pipe_to",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` dispatch:\n{ir}");
    }
}

#[test]
fn emits_child_process_streams_and_lifecycle_through_the_native_abi() {
    let ir = compile_module_to_ir(
        r#"
        import { ChildProcess, exec, ProcessError } from "tyrus:process";
        import { ReadableStream, WritableStream } from "tyrus:stream";

        async function run(): Promise<i32> throws ProcessError {
            const child: ChildProcess = exec("tool", ["--version"]);
            const input: WritableStream<u8[]> = child.stdin;
            const output: ReadableStream<u8[]> = child.stdout;
            const errors: ReadableStream<u8[]> = child.stderr;
            await input.close();
            const code: i32 = await child.wait();
            return code;
        }

        function main(): void {}
        "#,
        "process_exec_streams",
    );
    for symbol in [
        "tyrus_process_exec",
        "tyrus_process_take_error",
        "tyrus_child_process_stdin",
        "tyrus_child_process_stdout",
        "tyrus_child_process_stderr",
        "tyrus_child_process_wait",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` dispatch:\n{ir}");
    }
    assert!(
        ir.contains("declare ptr @tyrus_process_exec({ ptr, i64 }, ptr)"),
        "process arguments must cross the native ABI by pointer:\n{ir}"
    );
}

#[test]
fn emits_an_empty_argument_array_for_an_absent_process_argument_list() {
    let ir = compile_module_to_ir(
        r#"
        import { ChildProcess, exec, ProcessError } from "tyrus:process";

        async function run(args?: string[]): Promise<i32> throws ProcessError {
            const child: ChildProcess = exec("tool", args);
            return await child.wait();
        }

        function main(): void {}
        "#,
        "process_exec_optional_args",
    );
    for block in [
        "process.args.absent",
        "process.args.present",
        "process.args.merge",
    ] {
        assert!(
            ir.contains(block),
            "missing `{block}` optional-argument branch:\n{ir}"
        );
    }
    assert!(
        ir.contains("tyrus_process_exec"),
        "missing process ABI dispatch:\n{ir}"
    );
}

#[test]
fn emits_stream_adapters_through_a_native_module_namespace() {
    let ir = compile_module_to_ir(
        r#"
        import { FsError } from "tyrus:fs";
        import * as fs from "tyrus:fs";
        import { ReadableStream, WritableStream } from "tyrus:stream";

        async function copy(sourcePath: string, destinationPath: string): Promise<void> throws FsError {
            const source: ReadableStream<u8[]> = fs.readFileStream(sourcePath);
            const destination: WritableStream<u8[]> = fs.writeFileStream(destinationPath);
            await source.pipeTo(destination);
        }

        function main(): void {}
        "#,
        "stream_module_namespace",
    );
    for symbol in [
        "tyrus_fs_read_file_stream",
        "tyrus_fs_write_file_stream",
        "tyrus_readable_stream_pipe_to",
    ] {
        assert!(ir.contains(symbol), "missing `{symbol}` dispatch:\n{ir}");
    }
}

#[test]
fn thrown_type_tags_that_collide_are_reported_by_name() {
    let by_length = |spelling: &str| spelling.len() as u64;
    assert_eq!(
        crate::statements::first_thrown_tag_collision(
            ["ReadError", "string", "FsError", "OsError"],
            by_length
        ),
        Some(("FsError".to_string(), "OsError".to_string()))
    );
    assert_eq!(
        crate::statements::first_thrown_tag_collision(
            ["ReadError", "WriteError", "string", "FsError"],
            crate::statements::thrown_type_tag_of
        ),
        None
    );
}
