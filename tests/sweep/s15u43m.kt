// Indexed inline calls: `mapIndexed` over a `List` and an `IntArray`, `forEachIndexed` over a `List` and an
// `IntArray`, `filterIndexed`, and the index used as an `Any` (row 15u43m).
fun labels(xs: List<String>): List<String> = xs.mapIndexed { i, s -> "%02d %s".format(i, s) }

fun weighted(hist: IntArray): List<String> = hist.mapIndexed { i, n -> "$i:${n * 2}" }

fun pairs(xs: List<Int>): List<Any> = xs.mapIndexed { i, x -> if (x > 1) i else -i }

fun report(xs: List<Int>) {
    xs.forEachIndexed { i, x -> println("$i=$x") }
}

fun arrayReport(xs: IntArray) {
    xs.forEachIndexed { i, n -> println(i + n) }
}

fun keep(xs: List<Int>): List<Int> = xs.filterIndexed { i, x -> i % 2 == 0 && x > 0 }

fun main() {
    println(labels(listOf("a", "bb")))
    println(weighted(intArrayOf(3, 4)))
    println(pairs(listOf(1, 2, 3)))
    report(listOf(8, 9))
    arrayReport(intArrayOf(10, 20))
    println(keep(listOf(1, -2, 3, 4)))
}
