data class C(val a: String, val b: String)

fun f(xs: List<String>): C = xs.let { C(it.elementAt(0), it.elementAt(1)) }

fun g(xs: List<String>): C = C(xs.elementAt(0), xs.elementAtOrElse(1) { "" })

fun h(xs: List<List<String>>): List<C> = xs.map { it.let { C(it.elementAt(0), it.elementAtOrElse(1) { "" }) } }
