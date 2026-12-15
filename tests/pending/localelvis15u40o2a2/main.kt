fun lC(c: Boolean): Int? {
    val x: Int? = if (c) 1 else 2
    return x ?: 0
}

fun main() {
    println(lC(true))
    println(lC(false))
}
