use crate::{
    core::{
        binrw_utils::{read_biguint, write_biguint},
        write::WriteExtTrait,
    },
    errors::AffError,
};
use binrw::{BinRead, BinWrite, Endian, NullString, binrw};
use std::{
    fs::File,
    io::{BufReader, Cursor, Read, Seek},
    path::Path,
};

use getrandom::SysRng;
use num_bigint::BigUint;
use rsa::{
    BoxedUint, PrivateKey as RsaPrivateKey,
    traits::{PrivateKeyParts, PublicKeyParts},
};

pub const KEY_LENGTH: u32 = 1024;
const EXPONENT: u32 = 65537;

const EXTENSION: &str = "biprivatekey";

#[derive(Debug, PartialEq, Eq, Clone)]
#[binrw]
#[brw(little)]
pub struct PrivateKey {
    pub authority: NullString,

    #[br(assert(unk1 == 596))]
    #[bw(assert(unk1 == &596))]
    unk1: u32,
    #[br(assert(unk2 == 519))]
    #[bw(assert(unk2 == &519))]
    unk2: u32,
    #[br(assert(unk3 == 9216))]
    #[bw(assert(unk3 == &9216))]
    unk3: u32,
    #[br(assert(unk4 == 843_141_970))]
    #[bw(assert(unk4 == &843_141_970))]
    unk4: u32,

    n_length: u32,
    pub exponent: u32,

    #[br(args((n_length as usize / 8)))]
    #[br(parse_with = read_biguint)]
    #[bw(write_with = write_biguint)]
    pub n: BigUint,

    #[br(args((n_length as usize / 16)))]
    #[br(parse_with = read_biguint)]
    #[bw(write_with = write_biguint)]
    pub p: BigUint,

    #[br(args((n_length as usize / 16)))]
    #[br(parse_with = read_biguint)]
    #[bw(write_with = write_biguint)]
    pub q: BigUint,

    #[br(args((n_length as usize / 16)))]
    #[br(parse_with = read_biguint)]
    #[bw(write_with = write_biguint)]
    pub dmp1: BigUint,

    #[br(args((n_length as usize / 16)))]
    #[br(parse_with = read_biguint)]
    #[bw(write_with = write_biguint)]
    pub dmq1: BigUint,

    #[br(args((n_length as usize / 16)))]
    #[br(parse_with = read_biguint)]
    #[bw(write_with = write_biguint)]
    pub iqmp: BigUint,

    #[br(args((n_length as usize / 8)))]
    #[br(parse_with = read_biguint)]
    #[bw(write_with = write_biguint)]
    pub d: BigUint,
}

impl PrivateKey {
    fn new() -> Self {
        Self {
            authority: String::default().into(),
            unk1: 596,
            unk2: 519,
            unk3: 9216,
            unk4: 843_141_970,
            n_length: 0,
            exponent: 0,
            n: BigUint::default(),
            p: BigUint::default(),
            q: BigUint::default(),
            dmp1: BigUint::default(),
            dmq1: BigUint::default(),
            iqmp: BigUint::default(),
            d: BigUint::default(),
        }
    }

    pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self, AffError> {
        let file = File::open(path)?;
        let mut buf_reader = BufReader::new(file);
        Self::from_stream(&mut buf_reader)
    }

    pub fn from_stream<R>(reader: &mut R) -> Result<Self, AffError>
    where
        R: Read + Seek,
    {
        let prv_key = Self::read_options(reader, Endian::Little, ())?;
        Ok(prv_key)
    }

    pub fn write_file<P: AsRef<Path>>(&mut self, path: P) -> Result<(), AffError> {
        let path: &Path = &path.as_ref().with_extension(EXTENSION);

        let mut file = File::create(path)?;
        file.write_bytes(&self.write_data()?)?;
        Ok(())
    }

    pub fn write_data(&mut self) -> Result<Vec<u8>, AffError> {
        let mut buf = Vec::new();
        let mut cursor = Cursor::new(&mut buf);

        self.n_length = (self.n.to_bytes_le().len() * 8) as u32;

        Self::write(self, &mut cursor)?;

        Ok(buf)
    }

    pub fn generate<S: Into<String>>(authority: S) -> Self {
        let mut priv_key = Self::new();

        let rsa_priv_key =
            RsaPrivateKey::new_with_exp(&mut SysRng, KEY_LENGTH as usize, EXPONENT.into())
                .expect("the system has no random numbers");

        priv_key.authority = Into::<String>::into(authority).into();
        priv_key.n_length = KEY_LENGTH;
        priv_key.exponent = EXPONENT;
        priv_key.n = to_biguint(rsa_priv_key.n());
        priv_key.p = to_biguint(&rsa_priv_key.primes()[0]);
        priv_key.q = to_biguint(&rsa_priv_key.primes()[1]);
        priv_key.dmp1 = rsa_priv_key.dp().map(to_biguint).unwrap_or_default();
        priv_key.dmq1 = rsa_priv_key.dq().map(to_biguint).unwrap_or_default();
        priv_key.iqmp = rsa_priv_key
            .qinv()
            .map(|qinv| to_biguint(&qinv.retrieve()))
            .unwrap_or_default();
        priv_key.d = to_biguint(rsa_priv_key.d());

        priv_key
    }

    /// Raw RSA with the private exponent, `message ^ d mod n`, in constant time and blinded.
    pub(crate) fn private_op(&self, message: &BigUint) -> Result<BigUint, AffError> {
        let error = |e: rsa::Error| AffError::SignError(e.to_string());
        let key = RsaPrivateKey::from_components(
            to_boxed(&self.n),
            self.exponent.into(),
            to_boxed(&self.d),
            vec![to_boxed(&self.p), to_boxed(&self.q)],
        )
        .map_err(error)?;
        let message =
            BoxedUint::from_be_slice(&message.to_bytes_be(), key.n().as_ref().bits_precision())
                .map_err(|e| AffError::SignError(e.to_string()))?;
        let signature =
            rsa::hazmat::rsa_decrypt_and_check(&key, Some(&mut SysRng), &message).map_err(error)?;
        Ok(to_biguint(&signature))
    }
}

impl Default for PrivateKey {
    fn default() -> Self {
        Self::new()
    }
}

fn to_biguint(value: &BoxedUint) -> BigUint {
    BigUint::from_bytes_be(&value.to_be_bytes())
}

fn to_boxed(value: &BigUint) -> BoxedUint {
    BoxedUint::from_be_slice_vartime(&value.to_bytes_be())
}
