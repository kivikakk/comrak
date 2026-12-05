---
title: Leave link reference definitions
draft: true
---

```````````````````````````````` example
[comrak]: https://comrak.ee "Comrak"

See [comrak].
.
<p>See <a href="https://comrak.ee" title="Comrak">comrak</a>.</p>
````````````````````````````````

```````````````````````````````` example --leave-link-reference-definitions
[comrak]: https://comrak.ee "Comrak"

See [comrak].
.
<p>See <a href="https://comrak.ee" title="Comrak">comrak</a>.</p>
````````````````````````````````
