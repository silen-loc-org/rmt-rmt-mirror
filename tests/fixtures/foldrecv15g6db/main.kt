package p

class C(val name: String)

fun String.add(n: String): String = this + n

fun String.f(xs: List<C>) = xs
    .map { it.name }
    .fold(this) { r, n -> r.add(n) }

fun g(xs: List<C>, init: String) = xs.map { it.name }.fold(init) { r, n -> r.add(n) }
