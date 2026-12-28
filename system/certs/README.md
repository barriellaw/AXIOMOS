# Whom AXIOM trusts on the Internet

Each file in `mozilla/` is a root: a certificate whose owner may vouch for any website. They are the ones that Mozilla trusts for
websites, from its published report. Spec 49, "Certificates", says who gets which:

- **Linux programs** get all of them, in `/etc/ssl/certs`.
- **AXIOM's own programs** get `/axiom/roots.pem`, without those named in `limited`. Mozilla trusts these only for some names or up to some
  date, and a plain list can't say that.

The data comes from the Common CA Database (CCADB), ccadb.org, under the Community Data License Agreement - Permissive, version 2.0
(`LICENSE`). The CCADB doesn't endorse AXIOM.

**To renew it:** `python3 -I system/certs/renew.py`, then read `git diff` and what it printed, name by name. It checks each certificate against the
sum in Mozilla's report. Do it at least every three months, and before each build that others get: a list that isn't renewed goes on trusting whoever lost Mozilla's
trust since.

**Compared on 2026-12-28** with the list that curl makes from Firefox's source code, https://curl.se/ca/cacert.pem (113 roots). One is only there:
DigiCert Trusted Root G4. Firefox's code still trusts it for websites; the report says for e-mail only. We follow the report, which is the stricter one. The few
sites that can only show this root are refused.

<!-- renew.py writes what follows -->

- Taken on: 2026-12-28
- From: https://ccadb.my.salesforce-sites.com/mozilla/IncludedCACertificateReportPEMCSV
- Roots: 112
- Limited, so not for AXIOM's own programs: 4
- SHA-256 of all files, in the order of their names: d2a16c72d01c5751ee927a9d2406045b6e88c69b15e371ff5611d02f58d72e20

| File | Name | Its SHA-256 begins with |
|---|---|---|
| `002c0b4f.0` | GlobalSign Root R46 | `4fa3126d8d3a11d1` |
| `0179095f.0` | BJCA Global Root CA1 | `f3896f88fe7c0a88` |
| `062cdee6.0` | GlobalSign | `cbb522d7b7f127ad` |
| `064e0aa9.0` | QuoVadis Root CA 2 G3 | `8fe4fb0af93a4d0d` |
| `06dc52d5.0` | SSL.com EV Root Certification Authority RSA R2 | `2e7bf16cc22485a7` |
| `09789157.0` | Starfield Services Root Certificate Authority - G2 | `568d6905a2c88708` |
| `0a775a30.0` | GTS Root R3 | `34d8a73ee208d9bc` |
| `0b1b94ef.0` | CFCA EV ROOT | `5cc3d78e4e1d5e45` |
| `0b9bc432.0` | ISRG Root X2 | `69729b8e15a86efc` |
| `0bf05006.0` | SSL.com Root Certification Authority ECC | `3417bb06cc6007da` |
| `0f5dc4f3.0` | UCA Extended Validation Root | `d43af9b35473755c` |
| `0f6fa695.0` | GDCA TrustAUTH R5 ROOT | `bfff8fd04433487d` |
| `1001acf7.0` | GTS Root R1 | `d947432abde7b7fa` |
| `1cef98f5.0` | TrustAsia Global Root CA G4 | `be4b56cb5056c013` |
| `1d3472b9.0` | GlobalSign | `179fbc148a3dd00f` |
| `1e08bfd1.0` | IdenTrust Public Sector Root CA 1 | `30d0895a9a448a26` |
| `1e09d511.0` | T-TeleSec GlobalRoot Class 2 | `91e2f5788d5810eb` |
| `2923b3f9.0` | emSign Root CA - G1 | `40f6af0346a99aa1` |
| `2ae6433e.0` | CA Disig Root R2 | `e23d4a036d7b70e9` |
| `2ccbdda3.0` | TrustAsia TLS ECC Root CA | `c0076b9ef0531fb1` |
| `30e1580d.0` | OISTE Server Root RSA G1 | `9ae36232a5189ffd` |
| `32888f65.0` | Hellenic Academic and Research Institutions RootCA 2015 | `a040929a02ce53b4` |
| `36c6b318.0` | SECOM TLS RSA Root CA 2024 | `1435f225c5d252d7` |
| `3bde41ac.0` | Autoridad de Certificacion Firmaprofesional CIF A62634068 | `57de0583efd2b26e` |
| `3e359ba6.0` | BJCA Global Root CA2 | `574df6931e278039` |
| `3fb36b73.0` | NAVER Global Root Certification Authority | `88f438dcf8ffd1fa` |
| `40193066.0` | Certum Trusted Network CA 2 | `b676f2eddae8775c` |
| `4042bcee.0` | ISRG Root X1 | `96bcec06264976f3` |
| `422cf4bf.0` | SECOM TLS ECC Root CA 2024 | `6ab2ab75f51cb4f4` |
| `48bec511.0` | Certum Trusted Network CA | `5c58468d55f58e49` |
| `4bfab552.0` | Starfield Root Certificate Authority - G2 | `2ce1cb0bf9d2f9e1` |
| `5443e9e3.0` | T-TeleSec GlobalRoot Class 3 | `fd73dad31c644ff1` |
| `5860aaa6.0` | Security Communication ECC RootCA1 | `e74fbda55bd564c4` |
| `5931b5bc.0` | D-TRUST EV Root CA 1 2020 | `08170d1aa3645390` |
| `5f15c80c.0` | TWCA Global Root CA | `59769007f7685d0f` |
| `5f618aec.0` | certSIGN ROOT CA G2 | `657cfe2fa73faa38` |
| `607986c7.0` | DigiCert Global Root G2 | `cb3ccbb76031e5e0` |
| `6805c744.0` | OISTE Server Root ECC G1 | `eec997c0c30f216f` |
| `68dd7389.0` | Hongkong Post Root CA 3 | `5a2fc03f0c83b090` |
| `6a9bdba3.0` | SecureSign Root CA15 | `e778f0f095fe8437` |
| `6d41d539.0` | Amazon Root CA 2 | `1ba5b2aa8c65401a` |
| `6fa5da56.0` | SSL.com Root Certification Authority RSA | `85666a562ee0be5c` |
| `7719f463.0` | Hellenic Academic and Research Institutions ECC RootCA 2015 | `44b545aa8a25e65a` |
| `773e07ad.0` | OISTE WISeKey Global Root GC CA | `8560f91c3624daba` |
| `7a3adc42.0` | vTrus Root CA | `8a71de6559336f42` |
| `7a780d93.0` | Certainly Root R1 | `77b82cd8644c4305` |
| `7f3d5d1d.0` | DigiCert Assured ID Root G3 | `7e37cb8b4c47090c` |
| `7fa05551.0` | Telekom Security TLS RSA Root 2023 | `efc65cadbb59adb6` |
| `8160b96c.0` | Microsec e-Szigno Root CA 2009 | `3c5f81fea5fab82c` |
| `8508e720.0` | Certainly Root E1 | `b4585f22e4ac756a` |
| `865fbdf9.0` | SSL.com TLS ECC Root CA 2022 | `c32ffd9f46f936d1` |
| `878d9bca.0` | SecureSign Root CA14 | `4b009c1034494f9a` |
| `8cb5ee0f.0` | Amazon Root CA 3 | `18ce6cfe7bf14e60` |
| `8d89cda1.0` | Microsoft ECC Root Certificate Authority 2017 | `358df39d764af9e1` |
| `8f103249.0` | Telia Root CA v2 | `242b69742fcb1e5b` |
| `9046744a.0` | Sectigo Public Server Authentication Root R46 | `7bb647a62aeeac88` |
| `90c5a3c8.0` | HiPKI Root CA - G1 | `f015ce3cc239bfef` |
| `930ac5d2.0` | Actalis Authentication Root CA | `55926084ec963a64` |
| `9482e63a.0` | Certum EC-384 CA | `6b328085625318aa` |
| `9846683b.0` | DigiCert TLS ECC P384 Root G5 | `018e13f0772532cf` |
| `988a38cb.0` | NetLock Arany (Class Gold) Főtanúsítvány | `6c61dac3a2def031` |
| `9b46e03d.0` | Atos TrustedRoot Root CA RSA TLS 2021 | `81a9088ea59fb364` |
| `9bf03295.0` | TrustAsia Global Root CA G3 | `e0d3226aeb1163c2` |
| `9cd9d94b.0` | Telia RSA TLS Root CA v3 | `d13db1294c45ebc6` |
| `9d04f354.0` | DigiCert Assured ID Root G2 | `7d05ebb682339f8c` |
| `9e654b62.0` | SwissSign RSA TLS Root CA 2022 - 1 | `193144f431e0fddb` |
| `9ef4a08a.0` | D-TRUST BR Root CA 1 2020 | `e59aaa816009c22b` |
| `9f727ac7.0` | HARICA TLS RSA Root CA 2021 | `d95d0e8eda79525b` |
| `a09a51ae.0` | D-TRUST EV Root CA 2 2023 | `8e8221b2e7d40078` |
| `a3418fda.0` | GTS Root R4 | `349dfa4058c5e263` |
| `a89d74c2.0` | SSL.com TLS RSA Root CA 2022 | `8faf7d2e2cb4709b` |
| `a94d09e5.0` | ACCVRAIZ1 | `9a6ec012e1a7da9d` |
| `b0d5255e.0` | TrustAsia TLS RSA Root CA | `06c08d7dafd87697` |
| `b0e59380.0` | GlobalSign | `b085d70b964f191a` |
| `b433981b.0` | ANF Secure Server Root CA | `fb8fec759169b910` |
| `b7a5b843.0` | TWCA Root Certification Authority | `bfd88fe1101c41ae` |
| `b81b93f0.0` | AC RAIZ FNMT-RCM SERVIDORES SEGUROS | `554153b13d2cf9dd` |
| `b8d25de6.0` | TWCA CYBER Root CA | `3f63bb2814be174e` |
| `bf53fb88.0` | Microsoft RSA Root Certificate Authority 2017 | `c741f70f4b2a8d88` |
| `c01eb047.0` | UCA Global G2 Root | `9bea11c976fe0147` |
| `c28a8a30.0` | D-TRUST Root Class 3 CA 2 2009 | `49e7a442acf0ea62` |
| `cbf06781.0` | Go Daddy Root Certificate Authority - G2 | `45140b3247eb9cc8` |
| `cc450945.0` | Izenpe.com | `2530cc8e98321502` |
| `cd58d51e.0` | Security Communication RootCA2 | `513b2cecb810d4cd` |
| `cd8c0d63.0` | AC RAIZ FNMT-RCM | `ebc5570c29018c4d` |
| `ce5e74ef.0` | Amazon Root CA 1 | `8ecde6884f3d87b1` |
| `d4dae3dd.0` | D-TRUST Root Class 3 CA 2 EV 2009 | `eec5496b988ce986` |
| `d52c538d.0` | DigiCert TLS RSA4096 Root G5 | `371a00dc0533b372` |
| `d6325660.0` | COMODO RSA Certification Authority | `52f0e1c4e58ec629` |
| `da0cfd1d.0` | Sectigo Public Server Authentication Root E46 | `c90f26f0fb1b4018` |
| `dc4d6a89.0` | GlobalSign | `2cabeafe37d06ca2` |
| `dd8e9d41.0` | DigiCert Global Root G3 | `31ad6648f8104138` |
| `ddcda989.0` | Telekom Security TLS ECC Root 2020 | `578af4ded0853f4e` |
| `de6d66f3.0` | Amazon Root CA 4 | `e35d28419ed02025` |
| `e35234b1.0` | Certum Trusted Root CA | `fe7696573855773e` |
| `e73d606e.0` | OISTE WISeKey Global Root GB CA | `6b9c08e86eb0f767` |
| `e868b802.0` | e-Szigno Root CA 2017 | `beb00b30839b9bc3` |
| `ecccd8db.0` | HARICA TLS ECC Root CA 2021 | `3f99cc474acfce4d` |
| `ed858448.0` | vTrus ECC Root CA | `30fbba2c32238e2a` |
| `eed8c118.0` | COMODO ECC Certification Authority | `1793927a06145497` |
| `ef954a4e.0` | IdenTrust Commercial Root CA 1 | `5d56499be4d2e08b` |
| `f0c70a8d.0` | SSL.com EV Root Certification Authority ECC | `22a2c1f7bded704c` |
| `f30dd6ad.0` | USERTrust ECC Certification Authority | `4ff460d54b9c86da` |
| `f44703f1.0` | e-Szigno TLS Root CA 2023 | `b49141502d00663d` |
| `faf4fe6b.0` | Telia EC TLS Root CA v3 | `098e08a91dbbf774` |
| `fb717492.0` | Atos TrustedRoot Root CA ECC TLS 2021 | `b2fae53e14ccd7ab` |
| `fc5a8f99.0` | USERTrust RSA Certification Authority | `e793c9b02fd8aa13` |
| `fd64f3fc.0` | TunTrust Root CA | `2e44102ab58cb854` |
| `fe8a2cd8.0` | SZAFIR ROOT CA2 | `a1339d33281a0b56` |
| `feffd413.0` | GlobalSign Root E46 | `cbb9c44d84b8043e` |
| `ff34af3f.0` | TUBITAK Kamu SM SSL Kok Sertifikasi - Surum 1 | `46edc3689046d53a` |
| `ffdd40f9.0` | D-TRUST BR Root CA 2 2023 | `0552e6f83fdf65e8` |
