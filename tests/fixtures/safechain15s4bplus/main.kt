package p

fun useChains(s: String?): Int {
    val b = s?.trim()?.length
    val d = s?.trim()?.plus("a")
    return (b ?: 0) + (d?.length ?: 0)
}

fun main() {
    println(useChains("  x "))
}
