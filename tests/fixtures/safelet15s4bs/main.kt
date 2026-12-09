package p

fun useLets(s: String?): Int {
    val a = s?.trim()?.let { it.length }
    val e = s?.trim()?.let { it.length + 1 }
    return (a ?: 0) + (e ?: 0)
}

fun main() {
    println(useLets("  x "))
}
