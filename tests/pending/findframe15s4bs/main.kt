package p

class Entry(val first: Int, val second: String?)

fun useFind(list: List<Entry>): Int {
    val c = list.find { it.first == 1 }?.second?.trim()?.let { it.length }
    return c ?: 0
}

fun main() {
    println(useFind(listOf(Entry(1, " y "))))
}
