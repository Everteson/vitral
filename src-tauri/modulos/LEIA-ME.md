# Módulos de sensores

`AMDFamily17.bin` e `IntelMSR.bin` são do [PawnIO.Modules](https://github.com/namazso/PawnIO.Modules) 0.2.12, sem nenhuma mudança e com a assinatura do autor, que o driver confere antes de usar.

- Copyright (C) 2025-2026 namazso. Licença LGPL-2.1-or-later, em `COPYING`.
- Código: https://github.com/namazso/PawnIO.Modules/archive/refs/tags/0.2.12.tar.gz
- SHA-256 do da AMD: `dae74615761b78bdf064dfb3e136252ddcc6fc727d88f14738d0e5800d427a91`
- SHA-256 do da Intel: `30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12`

O Vitral só chama as leituras deles, `ioctl_read_smn` e `ioctl_read_msr`. Nunca as de escrita.
