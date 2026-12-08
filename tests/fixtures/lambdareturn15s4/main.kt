fun f(xs: List<String>): List<String> = xs.filter { x ->
    if (x.length > 3) return@filter false
    true
}

fun g(xs: List<String>) {
    xs.forEach {
        if (it.isEmpty()) return@forEach
        println(it)
    }
}

fun h(xs: List<String>): List<String> = xs.map {
    if (it.isEmpty()) return@map "empty"
    it + "!"
}

fun k(xs: List<String>): List<Int> = xs.map { s ->
    if (s.isEmpty()) return@map 0
    s.length
}

fun a(xs: List<String>, ys: List<String>): List<String> = xs.filter { x ->
    val key = ys.firstOrNull { it == x }
    key != null
}

fun b(xs: List<String>, ys: List<String>): List<String> = xs.filter { x ->
    val key = ys.first { it == x }
    key.length > 1
}

fun c(xs: List<String>): List<String> = xs.filter { x ->
    val key = x.let { it.length }
    key > 1
}

fun d(xs: List<String>, ys: List<String>) {
    xs.forEach { x ->
        val key = ys.firstOrNull { it == x }
        println(key)
    }
}

fun e(xs: List<String>, ys: List<String>) {
    for (x in xs) {
        val key = ys.firstOrNull { it == x }
        println(key)
    }
}

fun main() {
    println(f(listOf("a", "abcde")))
    g(listOf("a", ""))
    println(h(listOf("a", "")))
    println(k(listOf("a", "")))
    println(a(listOf("a"), listOf("a")))
    println(b(listOf("a"), listOf("a")))
    println(c(listOf("a")))
    d(listOf("a"), listOf("a"))
    e(listOf("a"), listOf("a"))
}
