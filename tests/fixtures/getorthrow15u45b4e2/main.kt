fun f(src: String): Int {
    val r = Result.success(src.length)
    return r.getOrThrow()
}

fun g(src: String): String {
    val r = Result.success(src.trim())
    return r.getOrThrow()
}

fun h(src: String): Long {
    val r = Result.success(src.length.toLong())
    return r.getOrThrow()
}

fun main() {
    println(f("abc"))
    println(g("  x "))
    println(h("abcd"))
}
