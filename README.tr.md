# Taskbar Watts

Windows bilgisayarının o an kaç watt harcadığını görev çubuğunda gösterir.

![Ağ, ses ve pil simgelerinin yanında 30 W, CPU+GPU](docs/preview.png)

Rust ile yazılmış, başka kütüphane istemeyen 270 KB'lık tek program. İnternete hiç bağlanmaz. Windows'un Türkçeyse yazılar da Türkçe çıkar. [English](README.md)

## Sayı neyi gösteriyor?

| Renk | Ne zaman | Neler sayılıyor |
| --- | --- | --- |
| Yeşil, `toplam` | Pildeyken | Her şey. Pilden çekilen güç |
| Turuncu, `CPU+GPU` | Prizdeyken | Yalnızca işlemci ve NVIDIA ekran kartı, **bütün bilgisayar değil** |
| Gri, `sensör yok` | | Hiçbir değer okunamadı |

Windows, prize takılı bilgisayarın toplam tüketimini programlara söylemiyor. Bunun için prize takılan bir watt ölçer gerekir.

Sayı 2 saniyede bir yenilenir, tam ekran uygulamalarda gizlenir. Kapatmak için sağ tıkla.

## Günlük ve maliyet

- Fareyle sayının üstünde durunca bugünün ve bu ayın tüketimi ile TL tutarı görünür. Sağ tık menüsündeki **Tüketim özeti** pil ve priz değerlerini ayrı gösterir.
- Her gün ve her ay, `C:\Program Files\Taskbar Watts` klasöründeki `daily.csv` ve `monthly.csv` dosyalarına 5 dakikada bir yazılır.
- Yalnızca program açıkken geçen süre sayılır. Prizdeyken yalnızca işlemci ve ekran kartı ölçüldüğü için tutar "en az" diye yazar.
- Birim fiyat Windows'ta seçili ülkeye göre gelir: Avrupa'nın çoğu (Eurostat, 2026 ilk yarı), Türkiye (mesken alt kademe, Nisan 2026), Birleşik Krallık (Ofgem tavanı, Ocak-Mart 2027) ve ABD (EIA ortalaması, Eylül 2026). Bunlar ortalamadır ve eskir.
- Başka ülke ya da kendi fiyatın için aynı klasördeki `price.txt` dosyasına `3,24 TL` gibi bir satır yaz (yönetici izni gerekir) ve programı yeniden başlat. Listede olmayan ülkede yalnızca kWh görünür.
- Her günün tutarı, o anki fiyatla kayda yazılır.
- Kaldırınca bu dosyalar silinmez.

## Kurulum

1. [Son sürümdeki](https://github.com/NeGitNeGel/taskbar-watts/releases/latest) zip dosyasını indir ve aç.
2. `INSTALL.cmd` dosyasına çift tıkla, yönetici iznini onayla.

Program `C:\Program Files\Taskbar Watts` klasörüne kopyalanır ve her oturum açılışında başlar. Kod imzası olmadığı için Windows ilk seferde uyarabilir.

Kaldırmak için o klasördeki `UNINSTALL.cmd` dosyasını çalıştır.

## Gerekenler

- 64 bit Windows 11. Windows 10'da denemedim.
- İşlemci için: Intel ya da AMD Ryzen işlemci ve ücretsiz [PawnIO](https://pawnio.eu) sürücüsü. Kurulum, yüklemeden önce sorar. İşlemci okuması hem Intel hem AMD bilgisayarda denendi ve çalışıyor.
- Ekran kartı için: NVIDIA ve normal sürücüsü. Yalnızca ilk kart okunur.

Yönetici olarak çalışır, çünkü işlemcinin enerji sayacı başka türlü okunamıyor. Bunun için kullandığı modül yalnızca okuyabilir, bir şeyi değiştiremez.

## Bilmende fayda var

- Yeşil pil değeri doğrudan Windows'tan geliyor, ama bir ölçüm cihazıyla karşılaştırmadım.
- Yaklaşık 28 MB bellek kullanıyor, büyük kısmı muhtemelen NVIDIA'nın kütüphanesi.
- Ana ekranın altındaki koyu görev çubuğuna göre çizildi. Açık renkli çubukta koyu bir kutu olarak görünür.

Sende yanlış gösteriyorsa ya da hiç görünmüyorsa işlemcini, ekran kartını ve Windows sürümünü yazıp [issue aç](https://github.com/NeGitNeGel/taskbar-watts/issues).

## Lisans

[MIT](LICENSE). İçindeki `IntelMSR.bin` ve `AMDFamily17.bin`, [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) projesine ait ve LGPL-2.1 lisanslı. Ayrıntısı [THIRD-PARTY.txt](THIRD-PARTY.txt) dosyasında.
