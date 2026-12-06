package p

fun g(d: String): Boolean = d.none { it == 'x' }

fun h(d: String) {
    require(d.none { it == 'x' })
}

fun i(d: String) {
    require(d.isEmpty()) { "m" }
}
