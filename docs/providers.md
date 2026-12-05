# Download providers and coverage

WallDrop currently integrates Steam Direct and GGNetwork. They run concurrently after Workshop metadata validation; GGNetwork's two CDN candidates also race. A candidate must download, extract within limits, contain a single identifiable project and pass project validation before winning. The other candidates receive cancellation and are awaited before staging cleanup. If no candidate succeeds, the job fails with the collected source reasons.

This does not guarantee universal Workshop access. Steam Direct only works when Steam metadata includes a public file URL. GGNetwork can require sign-in, link verification or lack the requested item. No borrowed accounts, credential bundles or authentication bypasses are included.

## Investigation: 2026-12-05

| Candidate | Observed result | Integration decision |
| --- | --- | --- |
| Steam public metadata / direct file URL | Metadata works; requested item has an empty file URL | Integrated, reports missing public URL |
| GGNetwork | Previously delivered valid Video, Scene and Web packages; requested item currently requires sign-in; another test item returned an ouo.io verification link | Integrated; explicit access/verification errors; no automatic bypass |
| GGNetwork CDN / Hong Kong CDN | Two servers for the same provider | Race independently; counted as one provider |
| steamworkshop.download | POST resolver reports Steam has disabled downloads; detail pages contain metadata and call that resolver | Not enabled as a working provider |
| steamworkshopdownloader.cc | Returns a steamworkshop.download detail-page URL, not a ZIP | Not an independent working file source |
| steamworkshopdownloader.net | API returns metadata but empty downloadUrl for both investigated Wallpaper Engine items | Not enabled as a working provider |
| steamworkshopdownloader.ru | References GGNetwork infrastructure | Not counted as an independent source |
| steamworkshopdownloader.io | Legacy metadata interface; no verified working project download found | Not enabled |
| steam-workshop-downloader.com | Redirects to an unrelated advertising domain | Rejected |
| wallpaperengine.space | Security checkpoint; no verified complete Web project archive | Not enabled; no challenge bypass |
| steamworkshopdownloader.app | Connection failed during investigation | Not enabled |
| DepotDownloader / SteamCMD | Official Steam access depends on account entitlement; anonymous access to Wallpaper Engine was denied in earlier testing | Not bundled as a login-free source |

Repository research included SteamAutoCracks/WallpaperEngineWorkshopDownloader, efelleto/wpget, ArtyomArtamonov/wallpaper-engine-downloader and related tools. An app wrapping the same backend or embedded account pool is not a new independent public file source.

## Requested item

Item 3683176053 is **Aemeath - Wuthering Waves Player**, a Web project of 920,250,091 bytes according to Steam metadata. Current live backend verification finishes with an error containing both Steam Direct's missing-file-URL reason and GGNetwork's sign-in requirement. No final project directory is installed on failure. A working public mirror has not been verified.

## Tests

Nine offline Rust tests pass, including barrier-based concurrent-start coverage, a fast failure followed by a valid candidate, cancellation/draining of a losing task, aggregated all-source failure, archive checks and no-overwrite behavior. The opt-in requested-item test checks the actual failure report and absence of a published project directory. These tests do not claim that the requested wallpaper was downloaded.

Primary references:
- https://github.com/SteamRE/DepotDownloader
- https://github.com/efelleto/wpget/blob/HEAD/core/downloader.py
- https://github.com/ArtyomArtamonov/wallpaper-engine-downloader/blob/HEAD/internal/downloader/steamworkshop_downloader.go
- https://steamcommunity.com/sharedfiles/filedetails/?id=3683176053