// SPDX-License-Identifier: MIT OR Apache-2.0
//! One standalone application endpoint. There is no path to physical hardware.
mod cavity;
use rand::rngs::StdRng;
use rs_matter::{
    clusters,
    crypto::{default_crypto, Crypto},
    devices,
    dm::{
        clusters::{
            decl::{oven_cavity_operational_state as op, temperature_control as temp},
            desc::{self, ClusterHandler as _},
            identify,
            mode::{
                oven_mode::{self, ModeTag as Tag},
                Mode, ModeChangeError, ModeHandler, ModeHooks, ModeId, ModeTag,
            },
        },
        devices::{
            test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_DEV_DET},
            DEV_TYPE_OVEN, DEV_TYPE_TEMPERATURE_CONTROLLED_CABINET,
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
const MODES: &[Mode<Tag>] = &[
    Mode::new(0, "ML Standard", &[ModeTag::Standard(Tag::Bake)]),
    Mode::new(1, "BOLD", &[ModeTag::Standard(Tag::Convection)]),
    Mode::new(2, "Peach", &[ModeTag::Standard(Tag::Grill)]),
];
impl ModeHooks for Recipes {
    type ModeTag = Tag;
    const CLUSTER: Cluster<'static> = oven_mode::CLUSTER;
    fn supported_modes(&self) -> &[Mode<'_, Tag>] {
        MODES
    }
    fn change_to_mode(&self, id: ModeId) -> Result<(), ModeChangeError> {
        let recipe = MODES
            .iter()
            .find(|m| m.id == id)
            .ok_or(ModeChangeError::generic("Unknown recipe"))?;
        println!("Virtual recipe: {} (mode {})", recipe.label, id);
        Ok(())
    }
}
const OVEN: u16 = 1;
const CAVITY: u16 = 2;
const NODE: Node<'static> = Node {
    endpoints: &[
        root_endpoint!(eth),
        Endpoint::new(
            OVEN,
            devices!(DEV_TYPE_OVEN),
            clusters!(desc::DescHandler::CLUSTER, identify::CLUSTER),
        ),
        Endpoint::new(
            CAVITY,
            devices!(DEV_TYPE_TEMPERATURE_CONTROLLED_CABINET),
            clusters!(
                desc::DescHandler::CLUSTER,
                Recipes::CLUSTER,
                cavity::TEMP,
                cavity::STATUS
            ),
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
        .join("Library/Application Support/xbloom-home/oven-v1");
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&path)
        .expect("Cannot create private Matter storage");
    let mut store = DirKvBlobStore::new(path);
    let mut info = TEST_DEV_DET;
    info.vendor_name = "Virtual Lab";
    info.device_name = "xBloom Oven";
    info.product_name = "xBloom Oven";
    info.device_type = Some(DEV_TYPE_OVEN.dtype as u16);
    info.serial_no = "XB-OVEN-03";
    let stack = STACK.uninit().init_with(Stack::init_with_port(
        Box::leak(Box::new(info)),
        commissioning(),
        &TEST_DEV_ATT,
        5542,
    ));
    let crypto = default_crypto(rand::make_rng::<StdRng>(), DAC_PRIVKEY);
    let mut rng = crypto.rand()?;
    let modes = ModeHandler::new(Dataver::new_rand(&mut rng), VENDOR_KEYS_START + 1, Recipes);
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
            |ep, c| ep == OVEN && c == desc::DescHandler::CLUSTER.id,
            Async(desc::DescHandler::new_aggregator(Dataver::new_rand(&mut rng)).adapt()),
        )
        .chain(
            |ep, c| ep == CAVITY && c == desc::DescHandler::CLUSTER.id,
            Async(desc::DescHandler::new(Dataver::new_rand(&mut rng)).adapt()),
        )
        .chain(
            |ep, c| ep == OVEN && c == identify::CLUSTER.id,
            Async(identify::IdentifyHandler::new(Dataver::new_rand(&mut rng)).adapt()),
        )
        .chain(
            |ep, c| ep == CAVITY && c == Recipes::CLUSTER.id,
            Async(oven_mode::adapt(modes)),
        )
        .chain(
            |ep, c| ep == CAVITY && c == cavity::TEMP.id,
            Async(temp::HandlerAdaptor(cavity::Temperature(
                Dataver::new_rand(&mut rng),
                9300.into(),
            ))),
        )
        .chain(
            |ep, c| ep == CAVITY && c == cavity::STATUS.id,
            Async(op::HandlerAdaptor(cavity::Operation(
                Dataver::new_rand(&mut rng),
                false.into(),
            ))),
        );
    println!("xBloom Oven | Virtual Oven Mode | No hardware | Keep pairing information private");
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
    fn oven_and_cavity() {
        assert_eq!(NODE.endpoints.len(), 3);
        assert_eq!(NODE.endpoints[1].device_types[0].dtype, 0x7b);
        let cavity = &NODE.endpoints[2];
        assert_eq!(cavity.device_types[0].dtype, 0x71);
        assert_eq!(
            cavity.clusters.iter().map(|c| c.id).collect::<Vec<_>>(),
            [0x1d, 0x49, 0x56, 0x48]
        );
    }
    #[test]
    fn distinguish_labels_from_tags() {
        let h = ModeHandler::new(Dataver::new(0), VENDOR_KEYS_START + 1, Recipes);
        for (id, tag) in [(0, Tag::Bake), (1, Tag::Convection), (2, Tag::Grill)] {
            assert_eq!(h.mode_by_tag(ModeTag::Standard(tag)), Some(id));
        }
    }
    #[test]
    fn select_and_read_back() {
        let h = ModeHandler::new(Dataver::new(0), VENDOR_KEYS_START + 1, Recipes);
        assert_eq!(h.current_mode(), 0);
        for (id, name) in [(1, "BOLD"), (1, "BOLD"), (2, "Peach"), (0, "ML Standard")] {
            h.apply_mode(id, CAVITY, ()).unwrap();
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
        assert!(h.apply_mode(99, CAVITY, ()).is_err());
        assert_eq!(h.current_mode(), 0);
    }
}
