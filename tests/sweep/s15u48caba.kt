fun f(rows: Array<IntArray>) = rows.isArrayOf<IntArray>()

fun g(rows: Array<Array<String>>) = rows.isArrayOf<Array<String>>()

fun main() {
    println(f(arrayOf(intArrayOf(1, 2))))
    println(f(arrayOf()))
    println(g(arrayOf(arrayOf("a"))))
    println(g(arrayOf()))
}
