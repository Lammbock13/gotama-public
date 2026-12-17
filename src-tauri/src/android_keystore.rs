//! Android-Schlüsselspeicher für Refresh-Tokens.
//!
//! Der Schlüssel liegt im Android Keystore und verlässt ihn nie. Ver- und
//! Entschlüsselung laufen über `javax.crypto.Cipher` mit AES-GCM; nur der
//! Chiffretext wird von `EncryptedFileStore` in der privaten App-Ablage
//! abgelegt. Fehlt der Schlüssel oder ist er ungültig, schlägt das Entschlüsseln
//! fehl und die App verlangt eine neue Anmeldung.

use crate::error::{storage_unavailable, AppResult, ErrorDto};
use crate::secrets::TokenCipher;
use jni::objects::{JByteArray, JObject, JValue};
use jni::JavaVM;

const KEY_ALIAS: &str = "gotama-refresh-tokens-v1";
const KEYSTORE: &str = "AndroidKeyStore";
const PROVIDER: &str = "AndroidKeyStore";
const TRANSFORMATION: &str = "AES/GCM/NoPadding";
const BLOB_VERSION: u8 = 1;
const PURPOSE_ENCRYPT_DECRYPT: i32 = 3;

/// Verschlüsselt über den Android Keystore. Jeder Aufruf hängt den aktuellen
/// Thread an die JVM an; der Keystore-Schlüssel wird bei Bedarf einmal angelegt.
pub struct AndroidKeystoreCipher;

impl AndroidKeystoreCipher {
    fn with_env<T>(
        f: impl FnOnce(&mut jni::JNIEnv<'_>) -> jni::errors::Result<T>,
    ) -> AppResult<T> {
        let context = ndk_context::android_context();
        let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }
            .map_err(|_| storage_unavailable())?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|_| storage_unavailable())?;

        match env.with_local_frame(64, |env| f(env)) {
            Ok(value) => Ok(value),
            Err(_) => {
                let _ = env.exception_clear();
                Err(storage_unavailable())
            }
        }
    }

    fn encrypt_bytes(plaintext: &[u8]) -> AppResult<Vec<u8>> {
        let ciphertext = Self::with_env(|env| {
            let alias = env.new_string(KEY_ALIAS)?;
            let key = load_or_create_key(env, &alias)?;

            let transformation = env.new_string(TRANSFORMATION)?;
            let cipher = env
                .call_static_method(
                    "javax/crypto/Cipher",
                    "getInstance",
                    "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
                    &[JValue::from(&transformation)],
                )?
                .l()?;

            env.call_method(
                &cipher,
                "init",
                "(ILjava/security/Key;)V",
                &[JValue::Int(1), JValue::from(&key)],
            )?;

            let iv = env.call_method(&cipher, "getIV", "()[B", &[])?.l()?;
            let iv = env.convert_byte_array(JByteArray::from(iv))?;

            let input = env.byte_array_from_slice(plaintext)?;
            let output = env
                .call_method(
                    &cipher,
                    "doFinal",
                    "([B)[B",
                    &[JValue::from(&input)],
                )?
                .l()?;
            let output = env.convert_byte_array(JByteArray::from(output))?;

            let mut blob = Vec::with_capacity(2 + iv.len() + output.len());
            blob.push(BLOB_VERSION);
            blob.push(iv.len() as u8);
            blob.extend_from_slice(&iv);
            blob.extend_from_slice(&output);
            Ok(blob)
        })?;

        Ok(ciphertext)
    }

    fn decrypt_bytes(iv: &[u8], ciphertext: &[u8]) -> AppResult<Vec<u8>> {
        let plaintext = Self::with_env(|env| {
            let alias = env.new_string(KEY_ALIAS)?;
            let Some(key) = load_key(env, &alias)? else {
                return Ok(None);
            };

            let transformation = env.new_string(TRANSFORMATION)?;
            let cipher = env
                .call_static_method(
                    "javax/crypto/Cipher",
                    "getInstance",
                    "(Ljava/lang/String;)Ljavax/crypto/Cipher;",
                    &[JValue::from(&transformation)],
                )?
                .l()?;

            let iv_array = env.byte_array_from_slice(iv)?;
            let spec = env.new_object(
                "javax/crypto/spec/GCMParameterSpec",
                "(I[B)V",
                &[JValue::Int(128), JValue::from(&iv_array)],
            )?;

            env.call_method(
                &cipher,
                "init",
                "(ILjava/security/Key;Ljava/security/spec/AlgorithmParameterSpec;)V",
                &[JValue::Int(2), JValue::from(&key), JValue::from(&spec)],
            )?;

            let input = env.byte_array_from_slice(ciphertext)?;
            let output = env
                .call_method(
                    &cipher,
                    "doFinal",
                    "([B)[B",
                    &[JValue::from(&input)],
                )?
                .l()?;
            let output = env.convert_byte_array(JByteArray::from(output))?;
            Ok(Some(output))
        })?;

        plaintext.ok_or_else(|| ErrorDto::new("secure_storage_rejected"))
    }

    fn keystore<'a>(
        env: &mut jni::JNIEnv<'a>,
        provider_class: &jni::objects::JString<'a>,
    ) -> jni::errors::Result<JObject<'a>> {
        let keystore = env
            .call_static_method(
                "java/security/KeyStore",
                "getInstance",
                "(Ljava/lang/String;)Ljava/security/KeyStore;",
                &[JValue::from(provider_class)],
            )?
            .l()?;

        let null = JObject::null();
        env.call_method(
            &keystore,
            "load",
            "(Ljava/security/KeyStore$LoadStoreParameter;)V",
            &[JValue::from(&null)],
        )?;
        Ok(keystore)
    }
}

fn load_key<'local>(
    env: &mut jni::JNIEnv<'local>,
    alias: &jni::objects::JString<'_>,
) -> jni::errors::Result<Option<JObject<'local>>> {
    let store_name = env.new_string(KEYSTORE)?;
    let keystore = AndroidKeystoreCipher::keystore(env, &store_name)?;
    let exists = env
        .call_method(
            &keystore,
            "containsAlias",
            "(Ljava/lang/String;)Z",
            &[JValue::from(alias)],
        )?
        .z()?;
    if !exists {
        return Ok(None);
    }

    let null = JObject::null();
    let key = env
        .call_method(
            &keystore,
            "getKey",
            "(Ljava/lang/String;[C)Ljava/security/Key;",
            &[JValue::from(alias), JValue::from(&null)],
        )?
        .l()?;
    if key.is_null() {
        return Ok(None);
    }
    Ok(Some(key))
}

fn load_or_create_key<'local>(
    env: &mut jni::JNIEnv<'local>,
    alias: &jni::objects::JString<'_>,
) -> jni::errors::Result<JObject<'local>> {
    if let Some(key) = load_key(env, alias)? {
        return Ok(key);
    }

    let builder = env.new_object(
        "android/security/keystore/KeyGenParameterSpec$Builder",
        "(Ljava/lang/String;I)V",
        &[JValue::from(alias), JValue::Int(PURPOSE_ENCRYPT_DECRYPT)],
    )?;

    let null = JObject::null();
    let modes = env.new_object_array(1, "java/lang/String", &null)?;
    let gcm = env.new_string("GCM")?;
    env.set_object_array_element(&modes, 0, &gcm)?;
    let builder = env
        .call_method(
            &builder,
            "setBlockModes",
            "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            &[JValue::from(&modes)],
        )?
        .l()?;

    let paddings = env.new_object_array(1, "java/lang/String", &null)?;
    let no_padding = env.new_string("NoPadding")?;
    env.set_object_array_element(&paddings, 0, &no_padding)?;
    let builder = env
        .call_method(
            &builder,
            "setEncryptionPaddings",
            "([Ljava/lang/String;)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            &[JValue::from(&paddings)],
        )?
        .l()?;

    let builder = env
        .call_method(
            &builder,
            "setKeySize",
            "(I)Landroid/security/keystore/KeyGenParameterSpec$Builder;",
            &[JValue::Int(256)],
        )?
        .l()?;

    let spec = env
        .call_method(
            &builder,
            "build",
            "()Landroid/security/keystore/KeyGenParameterSpec;",
            &[],
        )?
        .l()?;

    let algorithm = env.new_string("AES")?;
    let provider = env.new_string(PROVIDER)?;
    let generator = env
        .call_static_method(
            "javax/crypto/KeyGenerator",
            "getInstance",
            "(Ljava/lang/String;Ljava/lang/String;)Ljavax/crypto/KeyGenerator;",
            &[JValue::from(&algorithm), JValue::from(&provider)],
        )?
        .l()?;
    env.call_method(
        &generator,
        "init",
        "(Ljava/security/spec/AlgorithmParameterSpec;)V",
        &[JValue::from(&spec)],
    )?;
    env.call_method(&generator, "generateKey", "()Ljavax/crypto/SecretKey;", &[])?;

    load_key(env, alias)?.ok_or(jni::errors::Error::JniCall(
        jni::errors::JniError::Unknown,
    ))
}

impl TokenCipher for AndroidKeystoreCipher {
    fn is_available(&self) -> bool {
        Self::with_env(|env| {
            let alias = env.new_string(KEY_ALIAS)?;
            let key = load_or_create_key(env, &alias)?;
            Ok(!key.is_null())
        })
        .unwrap_or(false)
    }

    fn encrypt(&self, plaintext: &[u8]) -> AppResult<Vec<u8>> {
        Self::encrypt_bytes(plaintext)
    }

    fn decrypt(&self, blob: &[u8]) -> AppResult<Vec<u8>> {
        if blob.len() < 3 || blob[0] != BLOB_VERSION {
            return Err(ErrorDto::new("secure_storage_rejected"));
        }
        let iv_len = blob[1] as usize;
        if iv_len < 12 || blob.len() <= 2 + iv_len {
            return Err(ErrorDto::new("secure_storage_rejected"));
        }
        Self::decrypt_bytes(&blob[2..2 + iv_len], &blob[2 + iv_len..])
    }
}
