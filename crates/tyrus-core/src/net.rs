//! Shared definitions for the `tyrus:net` built-in module.

use crate::ast::{Type, Type::*};
use crate::builtin_interfaces;
use crate::module_loader::ExportInfo;
use std::collections::HashMap;

pub(crate) fn net_builtins() -> HashMap<String, ExportInfo> {
    HashMap::from([
        (
            "udpBind".to_string(),
            ExportInfo {
                target: "__tyrus_net_udpBind".to_string(),
                ty: Function {
                    params: vec![Str],
                    ret: Box::new(Apply {
                        name: "Promise".to_string(),
                        args: vec![Named("UdpSocket".to_string())],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Named("NetError".to_string())],
            },
        ),
        (
            "UdpSocket".to_string(),
            ExportInfo {
                target: "UdpSocket".to_string(),
                ty: Named("UdpSocket".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "UdpPacket".to_string(),
            ExportInfo {
                target: "UdpPacket".to_string(),
                ty: Named("UdpPacket".to_string()),
                interface_fields: Some(builtin_interfaces::udp_packet_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "ping".to_string(),
            ExportInfo {
                target: "__tyrus_net_ping".to_string(),
                ty: Function {
                    params: vec![Str, Optional(Box::new(U64))],
                    ret: Box::new(Apply {
                        name: "Promise".to_string(),
                        args: vec![U64],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Named("NetError".to_string())],
            },
        ),
        (
            "traceroute".to_string(),
            ExportInfo {
                target: "__tyrus_net_traceroute".to_string(),
                ty: Function {
                    params: vec![Str, Optional(Box::new(U64))],
                    ret: Box::new(Apply {
                        name: "Promise".to_string(),
                        args: vec![Array(Box::new(Str))],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Named("NetError".to_string())],
            },
        ),
        (
            "supportsIcmp".to_string(),
            ExportInfo {
                target: "__tyrus_net_supportsIcmp".to_string(),
                ty: Function {
                    params: Vec::new(),
                    ret: Box::new(Bool),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "tcpListen".to_string(),
            ExportInfo {
                target: "__tyrus_net_tcpListen".to_string(),
                ty: Function {
                    params: vec![Str, Optional(Box::new(U64))],
                    ret: Box::new(Apply {
                        name: "Promise".to_string(),
                        args: vec![Named("TcpListener".to_string())],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Named("NetError".to_string())],
            },
        ),
        (
            "TcpListener".to_string(),
            ExportInfo {
                target: "TcpListener".to_string(),
                ty: Named("TcpListener".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "tcpConnect".to_string(),
            ExportInfo {
                target: "__tyrus_net_tcpConnect".to_string(),
                ty: Function {
                    params: vec![Str, Optional(Box::new(U64))],
                    ret: Box::new(Apply {
                        name: "Promise".to_string(),
                        args: vec![Named("TcpStream".to_string())],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Named("NetError".to_string())],
            },
        ),
        (
            "TcpStream".to_string(),
            ExportInfo {
                target: "TcpStream".to_string(),
                ty: Named("TcpStream".to_string()),
                interface_fields: Some(Vec::new()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "resolve".to_string(),
            ExportInfo {
                target: "__tyrus_net_resolve".to_string(),
                ty: Function {
                    params: vec![Str, Optional(Box::new(U64))],
                    ret: Box::new(Apply {
                        name: "Promise".to_string(),
                        args: vec![Array(Box::new(Str))],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Named("NetError".to_string())],
            },
        ),
        (
            "reverseLookup".to_string(),
            ExportInfo {
                target: "__tyrus_net_reverseLookup".to_string(),
                ty: Function {
                    params: vec![Str, Optional(Box::new(U64))],
                    ret: Box::new(Apply {
                        name: "Promise".to_string(),
                        args: vec![Str],
                    }),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: vec![Named("NetError".to_string())],
            },
        ),
        (
            "parseIpAddress".to_string(),
            ExportInfo {
                target: "__tyrus_net_parseIpAddress".to_string(),
                ty: Function {
                    params: vec![Str],
                    ret: Box::new(Optional(Box::new(Named("IpAddress".to_string())))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "parseSocketAddress".to_string(),
            ExportInfo {
                target: "__tyrus_net_parseSocketAddress".to_string(),
                ty: Function {
                    params: vec![Str],
                    ret: Box::new(Optional(Box::new(Named("SocketAddress".to_string())))),
                },
                interface_fields: None,
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "NetError".to_string(),
            ExportInfo {
                target: "NetError".to_string(),
                ty: Type::Named("NetError".to_string()),
                interface_fields: Some(builtin_interfaces::net_error_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "IpAddress".to_string(),
            ExportInfo {
                target: "IpAddress".to_string(),
                ty: Type::Named("IpAddress".to_string()),
                interface_fields: Some(builtin_interfaces::ip_address_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
        (
            "SocketAddress".to_string(),
            ExportInfo {
                target: "SocketAddress".to_string(),
                ty: Type::Named("SocketAddress".to_string()),
                interface_fields: Some(builtin_interfaces::socket_address_fields()),
                behavior_info: None,
                type_alias_ty: None,
                enum_info: None,
                throws: Vec::new(),
            },
        ),
    ])
}
