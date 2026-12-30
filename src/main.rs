// SPDX-License-Identifier: MIT OR Apache-2.0
//! One standalone application endpoint. There is no path to physical hardware.
use rand::rngs::StdRng;
use rs_matter::{
    clusters,
    crypto::{default_crypto, Crypto},
    devices,
    dm::{
        clusters::{
            desc::{self, ClusterHandler as _},
            mode_select::{self, Mode, ModeId, ModeSelectHandler, ModeSelectHooks},
        },
        devices::{
            test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_DET},
            DEV_TYPE_MODE_SELECT,
        },
        endpoints::ROOT_ENDPOINT_ID,
        networks::{eth::EthNetwork, SysNetifs},
        Async, Cluster, Dataver, EmptyHandler, Endpoint, Node,
    },
    error::Error,
    pairing::{BasicCommData, DevCommData, Spake2pVerifierPassword, Spake2pVerifierPasswordRef},
    persist::{DirKvBlobStore, VENDOR_KEYS_START},
    root_endpoint,
    stack::{eth::PreexistingEthernet, net::std::StdNetStack, MatterStack},
    transport::network::mdns::astro::AstroMdns,
    utils::init::InitMaybeUninit,
};
use static_cell::StaticCell;
use std::os::unix::fs::DirBuilderExt;

struct Recipes;
const MODES: &[Mode] = &[
    Mode::new(0, "ML Standard", &[]),
    Mode::new(1, "BOLD", &[]),
    Mode::new(2, "Peach", &[]),
];

impl ModeSelectHooks for Recipes {
    const CLUSTER: Cluster<'static> = mode_select::CLUSTER;
    fn description(&self) -> &str {
        "Coffee recipe"
    }
    fn supported_modes(&self) -> &[Mode<'_>] {
        MODES
    }
    fn change_to_mode(&self, id: ModeId) -> Result<(), Error> {
        let recipe = MODES
            .iter()
            .find(|m| m.id == id)
            .ok_or(rs_matter::error::ErrorCode::ConstraintError)?;
        println!("Virtual recipe: {} (mode {})", recipe.label, id);
        Ok(())
    }
}

const NODE: Node<'static> = Node {
    endpoints: &[
        root_endpoint!(eth),
        Endpoint::new(
            1,
            devices!(DEV_TYPE_MODE_SELECT),
            clusters!(desc::DescHandler::CLUSTER, Recipes::CLUSTER),
        ),
    ],
};

// A fresh Matter setup code for each uncommissioned session.
fn commissioning() -> DevCommData<'static> {
    let pin = loop {
        let n: u32 = rand::random_range(1..=99_999_998);
        if n % 11_111_111 != 0 && !matches!(n, 12345678 | 87654321) {
            break n;
        }
    };
    DevCommData::Passcode(BasicCommData {
        password: Spake2pVerifierPassword::new_from_ref(Spake2pVerifierPasswordRef::new(
            &pin.to_le_bytes(),
        )),
        discriminator: rand::random_range(0..4096),
    })
}

type Stack = MatterStack<'static, { 256 * 1024 }, EthNetwork<'static>>;
static STACK: StaticCell<Stack> = StaticCell::new();

fn main() -> Result<(), Error> {
    use std::io::Write;
    env_logger::Builder::new()
        .parse_filters("warn,rs_matter_node=info")
        .format(|buf, record| {
            let msg = record.args().to_string();
            if record.level().as_str() != "INFO"
                || msg.starts_with("PairingCode:")
                || msg.chars().any(|c| ('\u{2580}'..='\u{259f}').contains(&c))
            {
                writeln!(buf, "{msg}")?;
            }
            Ok(())
        })
        .init();
    let path = std::env::home_dir()
        .expect("Home directory required")
        .join("Library/Application Support/xbloom-home/matter");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)
        .expect("Cannot create private Matter storage");
    let mut store = DirKvBlobStore::new(path);
    let mut info = TEST_DEV_DET;
    info.vendor_name = "Virtual Lab";
    info.device_name = "xBloom Home";
    info.product_name = "xBloom Home";
    info.device_type = Some(0x0027);
    info.serial_no = "XB-VIRTUAL-01";
    let stack = STACK.uninit().init_with(Stack::init(
        Box::leak(Box::new(info)),
        commissioning(),
        &TEST_DEV_ATT,
    ));
    let crypto = default_crypto(rand::make_rng::<StdRng>(), DAC_PRIVKEY);
    let mut rng = crypto.rand()?;
    let modes = ModeSelectHandler::new(Dataver::new_rand(&mut rng), VENDOR_KEYS_START + 1, Recipes);
    let handlers = EmptyHandler
        .chain(
            |ep, _| ep == ROOT_ENDPOINT_ID,
            Async(MatterStack::<0, EthNetwork>::root_handler(
                stack.matter(),
                &(),
                rng,
            )),
        )
        .chain(
            |ep, c| ep == 1 && c == desc::DescHandler::CLUSTER.id,
            Async(desc::DescHandler::new(Dataver::new_rand(&mut rng)).adapt()),
        )
        .chain(
            |ep, c| ep == 1 && c == Recipes::CLUSTER.id,
            Async(mode_select::HandlerAdaptor(&modes)),
        );
    println!("xBloom Home | Virtual Mode Select | No hardware | Keep pairing information private");
    futures_lite::future::block_on(async {
        stack.startup(&crypto, &mut store).await?;
        let network =
            PreexistingEthernet::new(StdNetStack::new(), SysNetifs, &(), AstroMdns::new());
        stack
            .run_eth(network, &crypto, (NODE, handlers), stack.kv(store), ())
            .await
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_mode_device() {
        assert_eq!(DEV_TYPE_MODE_SELECT.dtype, 0x27);
        assert_eq!(Recipes::CLUSTER.id, 0x50);
        assert_eq!(NODE.endpoints.len(), 2);
        let ep = &NODE.endpoints[1];
        assert_eq!(ep.device_types.len(), 1);
        assert_eq!(ep.device_types[0].dtype, 0x27);
        assert_eq!(
            ep.clusters.iter().map(|c| c.id).collect::<Vec<_>>(),
            [0x1d, 0x50]
        );
    }
    #[test]
    fn select_and_read_back() {
        let h = ModeSelectHandler::new(Dataver::new(0), VENDOR_KEYS_START + 1, Recipes);
        assert_eq!(h.current_mode(), 0);
        for (id, name) in [(1, "BOLD"), (1, "BOLD"), (2, "Peach"), (0, "ML Standard")] {
            h.apply_mode(id, 1, ()).unwrap();
            assert_eq!(h.current_mode(), id);
            assert_eq!(
                h.hooks()
                    .supported_modes()
                    .iter()
                    .find(|m| m.id == id)
                    .unwrap()
                    .label,
                name
            );
        }
        assert!(h.apply_mode(99, 1, ()).is_err());
        assert_eq!(h.current_mode(), 0);
    }
}
