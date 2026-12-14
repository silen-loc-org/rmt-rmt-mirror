fun listing(program: List<String>): List<String> =
    program.mapIndexed { i, ins -> "%02d %s".format(i, ins) }

fun bars(hist: IntArray): List<String> = hist.mapIndexed { i, n ->
    "%2d | %s (%d)".format(i, "*".repeat(n), n)
}

fun sums(xs: List<Int>): List<Int> = xs.mapIndexed { i, x -> i + x }

fun shout(xs: List<Int>) {
    xs.forEachIndexed { i, x -> println("$i $x") }
}

fun main() {
    println(listing(listOf("a", "b")))
    println(bars(intArrayOf(1, 2)))
    println(sums(listOf(1, 2)))
    shout(listOf(3, 4))
}
