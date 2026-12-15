// `return r.getOrThrow()` of a `Result` local: the erased value is unboxed at the return (row 15u45b4e2).
fun count(src: String): Int {
    val r = Result.success(src.length)
    return r.getOrThrow()
}

fun label(src: String): String {
    val r = Result.success(src.trim())
    return r.getOrThrow()
}

fun wide(src: String): Long {
    val r = Result.success(src.length.toLong())
    return r.getOrThrow()
}

fun main() {
    println(count("abc"))
    println(label("  x "))
    println(wide("abcd"))
}
