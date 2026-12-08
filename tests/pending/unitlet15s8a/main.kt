class Store {
    fun remove(s: String) {
        println(s)
    }
}

fun e1(st: Store, h: String?) {
    h?.takeIf { it.isNotBlank() }?.let { st.remove(it) }
}

fun e2(st: Store, h: String?) {
    h?.let { it.trim() }?.let { st.remove(it) }
}

fun e3(st: Store, xs: List<String>) {
    xs.map { it.trim() }.firstOrNull()?.let { st.remove(it) }
}

fun e4(st: Store, xs: List<String>) {
    xs.joinToString()?.let { st.remove(it) }
}

fun e5(st: Store, xs: List<String>) {
    xs.fold("") { a, b -> a + b }.let { st.remove(it) }
}

fun e6(st: Store, h: String?) {
    h?.takeIf { it.isNotBlank() }?.let { st.remove(it + "x") }
}
