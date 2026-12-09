package p

class Entry(val first: Int, val second: String?)

fun useChains(s: String?, list: List<Entry>): Int {
    val a = s?.trim()?.let { it.length }
    val b = s?.trim()?.length
    val c = list.find { it.first == 1 }?.second?.trim()?.let { it.length }
    val d = s?.trim()?.plus("a")
    return (a ?: 0) + (b ?: 0) + (c ?: 0) + (d?.length ?: 0)
}

fun main() {
    println(useChains("  x ", listOf(Entry(1, " y "))))
}
