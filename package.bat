@echo off 
set "TARGET=x86_64-win7-windows-msvc"
set "DIST_DIR=dist\Player"

if exist dist rmdir /s /q dist
mkdir "dist"
mkdir "%DIST_DIR%"
mkdir "%DIST_DIR%\assets"
mkdir "%DIST_DIR%\lib\gstreamer-1.0"

copy "target\%TARGET%\release\Player.exe" "%DIST_DIR%\"
xcopy /s /y /e /q "assets" "%DIST_DIR%\assets\"

echo Copying ONLY essential GStreamer Core DLLs...
for %%d in (
    gstreamer-1.0-0.dll
    glib-2.0-0.dll
    gobject-2.0-0.dll
    gmodule-2.0-0.dll
    gio-2.0-0.dll
    gstapp-1.0-0.dll
    gstaudio-1.0-0.dll
    gstbase-1.0-0.dll
    gsttag-1.0-0.dll
    gstpbutils-1.0-0.dll
    gstvideo-1.0-0.dll
    ffi-8.dll
    intl-8.dll
    libiconv-2.dll
    zlib1.dll
    libpcre2-8-0.dll
    gstd3d11-1.0-0.dll
) do (
    if exist "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\%%d" (
        copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\%%d" "%DIST_DIR%\" >nul
    )
)

echo Copying FFMPEG and other support DLLs...
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\avcodec-*.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\avformat-*.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\avutil-*.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\avfilter-*.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\swresample-*.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\swscale-*.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\libbz2.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\liblzma.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\libxml2-*.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\libffi*.dll" "%DIST_DIR%\" >nul
copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\bin\libintl*.dll" "%DIST_DIR%\" >nul

echo Copying GStreamer plugins (Ultra Minimal Edition)...
for %%p in (
    gstcoreelements.dll
    gstplayback.dll
    gstapp.dll
    gsttypefindfunctions.dll
    gstaudioconvert.dll
    gstaudioresample.dll
    gstvideoconvertscale.dll
    gstvolume.dll
    gstdeinterlace.dll
    gstvideofilter.dll
    gstisomp4.dll
    gstmatroska.dll
    gstmediafoundation.dll
    gstwasapi.dll
    gstdirectsound.dll
    gstautodetect.dll
    gstd3d11.dll
    gstvideoparsersbad.dll
    gstaudioparsers.dll
    gstlibav.dll
) do (
    if exist "C:\Program Files\gstreamer\1.0\msvc_x86_64\lib\gstreamer-1.0\%%p" (
        copy "C:\Program Files\gstreamer\1.0\msvc_x86_64\lib\gstreamer-1.0\%%p" "%DIST_DIR%\lib\gstreamer-1.0\" >nul
    )
)

echo Adding Visual C++ Redist DLLs...
copy "C:\Windows\System32\vcruntime140.dll" "%DIST_DIR%\" >nul
copy "C:\Windows\System32\msvcp140.dll" "%DIST_DIR%\" >nul

echo Done!
