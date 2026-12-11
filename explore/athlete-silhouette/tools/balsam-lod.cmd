@echo off
rem SPDX-License-Identifier: GPL-3.0-or-later
rem Stand-in for balsam (build.rs honours ROWPLAY_BALSAM): converts the athlete
rem with automatic mesh levels of detail and, when BALSAM_LOD_BIAS is set,
rem writes that levelOfDetailBias on its Model. Every other pack converts as
rem on main. REAL_BALSAM is Qt 6.12.1's balsam.exe. Arguments from build.rs:
rem --removeComponentAnimations -o OUT SOURCE.
echo %* | findstr /i "rowplay-athlete.glb" >nul
if errorlevel 1 goto plain
"%REAL_BALSAM%" --generateMeshLevelsOfDetail %*
if errorlevel 1 exit /b 1
if "%BALSAM_LOD_BIAS%"=="" exit /b 0
python "%~dp0lod_bias.py" "%3" %BALSAM_LOD_BIAS%
exit /b %errorlevel%
:plain
"%REAL_BALSAM%" %*
exit /b %errorlevel%
