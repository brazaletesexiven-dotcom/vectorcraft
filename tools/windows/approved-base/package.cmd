@echo off
if "%~1"=="" (
 echo Usage: package.cmd C:\proyectos\VectorCraft-candidate-UNIQUE
 exit /b 2
)
node "%~dp0package.cjs" "%~f1"
exit /b %errorlevel%
